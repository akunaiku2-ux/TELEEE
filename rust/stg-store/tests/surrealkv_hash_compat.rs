use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::hash::Hasher as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use surrealkv::{FilterPolicy, HistoryOptions, LSMIterator, RibbonFilter, Tree, TreeBuilder};
use surrealkv_compat_rocksdb::{Payload, RocksDb, VersionKind};
use tempfile::TempDir;
use twox_hash::{XxHash3_64, XxHash32, XxHash64};

mod legacy;

type Digest = (usize, String);

#[derive(Debug, Eq, PartialEq)]
struct ExpectedVersion {
    key: Vec<u8>,
    timestamp: u64,
    delete: bool,
    value: Option<Digest>,
}

#[derive(Default)]
struct Dump {
    versions: Vec<ExpectedVersion>,
    latest: BTreeMap<Vec<u8>, Digest>,
    truncated: Option<String>,
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/rocksdb")
        .join(name)
}

fn unhex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&value[index..index + 2], 16).unwrap())
        .collect()
}

fn digest_field(length: &str, hash: &str) -> Option<Digest> {
    (length != "-").then(|| (length.parse().unwrap(), hash.to_string()))
}

fn digest(value: &[u8]) -> Digest {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in value {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    (value.len(), format!("{hash:016x}"))
}

fn load_dump(name: &str) -> Dump {
    let text = fs::read_to_string(fixture(name).join("dump.tsv")).unwrap();
    let mut dump = Dump::default();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let row = fields[0];
        let expected_fields = match row {
            "V" => 9,
            "S" => 4,
            "L" | "E" => 2,
            other => panic!("unknown RocksDB oracle row {other:?} in {name}"),
        };
        assert_eq!(
            fields.len(),
            expected_fields,
            "malformed {row} row in {name}: {line:?}"
        );
        match row {
            "V" => {
                let key = unhex(fields[1]);
                let timestamp = fields[2].parse().unwrap();
                if dump
                    .versions
                    .last()
                    .is_some_and(|version| version.key == key && version.timestamp == timestamp)
                {
                    continue;
                }
                let kind: u8 = fields[4].parse().unwrap();
                let delete = kind == 0 || kind == 0x14;
                // V key ts seq type vlen vfnv rlen rfnv. The migration
                // oracle records the payload as stored in the table/blob;
                // resolved fields are not a substitute for that payload.
                let value = if delete {
                    None
                } else {
                    digest_field(fields[5], fields[6])
                };
                dump.versions.push(ExpectedVersion {
                    key,
                    timestamp,
                    delete,
                    value,
                });
            }
            "S" => {
                dump.latest.insert(
                    unhex(fields[1]),
                    digest_field(fields[2], fields[3]).unwrap(),
                );
            }
            "E" => dump.truncated = Some(fields[1].to_string()),
            "L" => {}
            _ => unreachable!(),
        }
    }
    dump
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn rocksdb_versions(path: &Path) -> Vec<ExpectedVersion> {
    let database = RocksDb::open(path).unwrap();
    let mut blobs = database.blob_files();
    let mut versions = Vec::new();
    for version in database.versions().unwrap() {
        let version = version.unwrap();
        let value = match &version.payload {
            Payload::Inline(value) => Some(value.clone()),
            Payload::Blob(reference) => Some(blobs.read(reference, &version.user_key).unwrap()),
            Payload::None => None,
        };
        versions.push(ExpectedVersion {
            key: version.user_key,
            timestamp: version.timestamp.unwrap_or(0),
            delete: version.kind == VersionKind::Delete,
            value: value.as_deref().map(digest),
        });
    }
    versions
}

fn latest_versions(versions: &[ExpectedVersion]) -> BTreeMap<Vec<u8>, Digest> {
    let mut seen = BTreeSet::new();
    let mut latest = BTreeMap::new();
    for version in versions {
        if seen.insert(version.key.clone()) && !version.delete {
            latest.insert(version.key.clone(), version.value.clone().unwrap());
        }
    }
    latest
}

fn hlc_to_nanos(hlc: u64) -> u64 {
    if hlc == 0 {
        return 0;
    }
    (hlc >> 16)
        .saturating_mul(1_000_000)
        .saturating_add(hlc & 0xffff)
}

fn assert_tree_oracle(tree: &Tree, dump: &Dump) {
    let transaction = tree.begin().unwrap();
    for (key, expected) in &dump.latest {
        let actual = transaction.get(key.clone()).unwrap();
        assert_eq!(
            actual.as_deref().map(digest),
            Some(expected.clone()),
            "latest value for {key:02x?}"
        );
    }

    let options = HistoryOptions::new().with_tombstones(true);
    let lower = [0_u8];
    let upper = [0xff_u8; 64];
    let mut iterator = transaction
        .history_with_options(lower.as_slice(), upper.as_slice(), &options)
        .unwrap();
    let mut actual = Vec::new();
    let mut valid = iterator.seek_first().unwrap();
    while valid {
        let key = iterator.key();
        let user_key = key.user_key().to_vec();
        let timestamp = key.timestamp();
        let delete = key.is_tombstone();
        let value = if delete {
            None
        } else {
            Some(digest(&iterator.value().unwrap()))
        };
        actual.push((user_key, timestamp, delete, value));
        valid = iterator.next().unwrap();
    }
    drop(iterator);

    let expected: Vec<(Vec<u8>, u64, bool, Option<Digest>)> = dump
        .versions
        .iter()
        .map(|version| {
            (
                version.key.clone(),
                hlc_to_nanos(version.timestamp),
                version.delete,
                version.value.clone(),
            )
        })
        .collect();
    assert_eq!(actual, expected, "version history after migration/reopen");
}

fn sequence(length: usize) -> Vec<u8> {
    (0..length).map(|index| index as u8).collect()
}

fn assert_xxh32(input: &[u8], expected: u32) {
    assert_eq!(XxHash32::oneshot(0, input), expected);
    let mut whole = XxHash32::with_seed(0);
    whole.write(input);
    assert_eq!(whole.finish_32(), expected);
    let mut streaming = XxHash32::with_seed(0);
    for chunk in input.chunks(1) {
        streaming.write(chunk);
    }
    assert_eq!(streaming.finish_32(), expected);
}

fn assert_xxh64(input: &[u8], expected: u64) {
    assert_eq!(XxHash64::oneshot(0, input), expected);
    let mut whole = XxHash64::with_seed(0);
    whole.write(input);
    assert_eq!(whole.finish(), expected);
    let mut streaming = XxHash64::with_seed(0);
    for chunk in input.chunks(1) {
        streaming.write(chunk);
    }
    assert_eq!(streaming.finish(), expected);
}

fn assert_xxh3(input: &[u8], expected: u64) {
    assert_eq!(XxHash3_64::oneshot(input), expected);
    let mut whole = XxHash3_64::new();
    whole.write(input);
    assert_eq!(whole.finish(), expected);
    let mut streaming = XxHash3_64::new();
    for chunk in input.chunks(1) {
        streaming.write(chunk);
    }
    assert_eq!(streaming.finish(), expected);
}

#[test]
fn xxhash_outputs_match_reference_c_vectors_and_streaming() {
    // twox-hash v2.1.5 (0222275b9e2faaa0a09eead8057753609ff891d1)
    // tests these values against the reference C xxHash implementation.
    let hundred = sequence(100);
    for (input, expected32, expected64) in [
        (b"".as_slice(), 0x02cc_5d05, 0xef46_db37_51d8_e999),
        (b"*".as_slice(), 0xe0fe_705f, 0x0a9e_dece_beb0_3ae4),
        (
            b"Hello, world!\0".as_slice(),
            0x9e5e_7e93,
            0x7b06_c531_ea43_e89f,
        ),
        (hundred.as_slice(), 0x7f89_ba44, 0x6ac1_e580_3216_6597),
    ] {
        assert_xxh32(input, expected32);
        assert_xxh64(input, expected64);
    }

    for (length, expected) in [
        (0, 0x2d06_8005_38d3_94c2),
        (1, 0xc44b_dff4_074e_ecdb),
        (2, 0xd664_5fc3_051a_9457),
        (3, 0x5f42_99fc_161c_9cbb),
        (4, 0x60da_b036_a582_11f2),
        (8, 0x3a1c_2d7c_85af_88f8),
        (16, 0x8355_e3a6_f617_70db),
        (17, 0x9ef3_41a9_9de3_7328),
        (128, 0x85c6_174c_7ff4_c46b),
        (129, 0xec76_42b4_31ba_3e5a),
        (240, 0x375a_384d_957f_e865),
        (241, 0x02e8_cd95_421c_6d02),
    ] {
        assert_xxh3(&sequence(length), expected);
    }
}

#[test]
fn ribbon_filter_uses_the_same_xxh3_output() {
    let filter = RibbonFilter::new(10);
    let long = sequence(128);
    for input in [b"".as_slice(), b"transfer:part".as_slice(), long.as_slice()] {
        assert_eq!(filter.key_hash(input), XxHash3_64::oneshot(input));
    }
}

#[test]
fn rocksdb_fixture_matches_the_rocksdb_oracle() {
    let dump = load_dump("tiny-versioned");
    let versions = rocksdb_versions(&fixture("tiny-versioned").join("db"));
    assert_eq!(&versions, &dump.versions);
    assert_eq!(latest_versions(&versions), dump.latest);
}

#[tokio::test]
async fn rocksdb_fixture_migrates_and_reopens_without_data_loss() {
    let source = fixture("tiny-versioned");
    let dump = load_dump("tiny-versioned");
    let directory = TempDir::new().unwrap();
    copy_dir(&source.join("db"), directory.path());

    let open = || {
        TreeBuilder::new()
            .with_path(directory.path().to_path_buf())
            .with_versioning(true, 0)
            .with_enable_vlog(true)
            .with_filter_policy(Some(Arc::new(RibbonFilter::new(10))))
            .build()
            .unwrap()
    };

    let tree = open();
    assert_tree_oracle(&tree, &dump);
    tree.close().await.unwrap();

    let tree = open();
    assert_tree_oracle(&tree, &dump);
    tree.close().await.unwrap();
}

#[tokio::test]
async fn legacy_fixtures_migrate_and_reopen_without_data_loss() {
    legacy::run_all().await;
}
