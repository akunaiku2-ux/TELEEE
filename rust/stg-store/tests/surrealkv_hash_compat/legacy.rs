use std::fs;
use std::path::{Path, PathBuf};

use surrealkv::{HistoryOptions, LSMIterator, Tree, TreeBuilder};
use tempfile::TempDir;

use super::{copy_dir, digest, digest_field, unhex, Digest};

#[derive(Debug, Eq, PartialEq)]
struct HistoryRow {
    key: Vec<u8>,
    timestamp: u64,
    sequence: u64,
    kind: String,
    value: Option<Digest>,
}

#[derive(Default)]
struct LegacyOracle {
    gets: Vec<(Vec<u8>, Option<Digest>)>,
    scan: Vec<(Vec<u8>, Option<Digest>)>,
    history: Vec<HistoryRow>,
    probes: Vec<(Vec<u8>, u64, Option<Digest>)>,
}

#[derive(Debug)]
struct Scenario {
    versioned: bool,
    vlog: bool,
}

fn fixture(version: &str, name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/legacy")
        .join(version)
        .join(name)
}

fn json_value<'a>(text: &'a str, key: &str) -> &'a str {
    let needle = format!("\"{key}\"");
    let start = text
        .find(&needle)
        .unwrap_or_else(|| panic!("missing {key}"));
    let tail = &text[start + needle.len()..];
    let colon = tail
        .find(':')
        .unwrap_or_else(|| panic!("missing value for {key}"));
    tail[colon + 1..]
        .trim_start()
        .split(|character| character == ',' || character == '}')
        .next()
        .unwrap()
        .trim()
}

fn scenario(directory: &Path) -> Scenario {
    let text = fs::read_to_string(directory.join("scenario.json")).unwrap();
    let boolean = |key| match json_value(&text, key) {
        "true" => true,
        "false" => false,
        other => panic!("invalid boolean for {key}: {other}"),
    };
    Scenario {
        versioned: boolean("versioned_final"),
        vlog: boolean("vlog"),
    }
}

fn load_oracle(directory: &Path) -> LegacyOracle {
    let text = fs::read_to_string(directory.join("oracle.tsv")).unwrap();
    let mut oracle = LegacyOracle::default();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let row = fields[0];
        let expected_fields = match row {
            "G" | "S" => 4,
            "H" => 7,
            "A" => 5,
            other => panic!("unknown legacy oracle row {other:?}"),
        };
        assert_eq!(
            fields.len(),
            expected_fields,
            "malformed {row} row: {line:?}"
        );
        match row {
            "G" => oracle
                .gets
                .push((unhex(fields[1]), digest_field(fields[2], fields[3]))),
            "S" => oracle
                .scan
                .push((unhex(fields[1]), digest_field(fields[2], fields[3]))),
            "H" => oracle.history.push(HistoryRow {
                key: unhex(fields[1]),
                timestamp: fields[2].parse().unwrap(),
                sequence: fields[3].parse().unwrap(),
                kind: fields[4].to_string(),
                value: digest_field(fields[5], fields[6]),
            }),
            "A" => oracle.probes.push((
                unhex(fields[1]),
                fields[2].parse().unwrap(),
                digest_field(fields[3], fields[4]),
            )),
            _ => unreachable!(),
        }
    }
    oracle
}

fn open_tree(path: &Path, scenario: &Scenario) -> Tree {
    TreeBuilder::new()
        .with_path(path.to_path_buf())
        .with_enable_vlog(scenario.vlog)
        .with_versioning(scenario.versioned, 0)
        .build()
        .unwrap()
}

fn assert_reads(tree: &Tree, oracle: &LegacyOracle, what: &str) {
    let transaction = tree.begin().unwrap();
    for (key, expected) in &oracle.gets {
        let actual = transaction.get(key.clone()).unwrap();
        assert_eq!(
            actual.as_deref().map(digest),
            expected.clone(),
            "{what}: get {key:02x?}"
        );
    }

    let mut iterator = transaction.range(vec![0_u8], vec![0xff_u8; 64]).unwrap();
    let mut scanned = Vec::new();
    let mut valid = iterator.seek_first().unwrap();
    while valid {
        scanned.push((
            iterator.key().user_key().to_vec(),
            Some(digest(&iterator.value().unwrap())),
        ));
        valid = iterator.next().unwrap();
    }
    assert_eq!(scanned, oracle.scan, "{what}: latest scan");
}

fn assert_versioned(tree: &Tree, oracle: &LegacyOracle, what: &str) {
    let transaction = tree.begin().unwrap();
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
        let tombstone = key.is_tombstone();
        let value = if tombstone {
            None
        } else {
            Some(digest(&iterator.value().unwrap()))
        };
        actual.push((
            key.user_key().to_vec(),
            key.timestamp(),
            key.seq_num(),
            format!("{:?}", key.kind()),
            value,
        ));
        valid = iterator.next().unwrap();
    }
    drop(iterator);

    let mut expected: Vec<(Vec<u8>, u64, u64, String, Option<Digest>)> = oracle
        .history
        .iter()
        .map(|row| {
            (
                row.key.clone(),
                row.timestamp,
                row.sequence,
                row.kind.clone(),
                row.value.clone(),
            )
        })
        .collect();
    expected.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then(right.1.cmp(&left.1))
            .then(right.2.cmp(&left.2))
    });
    expected.dedup();
    assert_eq!(actual, expected, "{what}: history");

    for (key, timestamp, expected) in &oracle.probes {
        let actual = transaction.get_at(key.clone(), *timestamp).unwrap();
        assert_eq!(
            actual.as_deref().map(digest),
            expected.clone(),
            "{what}: get_at {key:02x?} at {timestamp}"
        );
    }
}

async fn run_case(version: &str, name: &str) {
    let source = fixture(version, name);
    let scenario = scenario(&source);
    let oracle = load_oracle(&source);
    assert!(
        !oracle.gets.is_empty(),
        "{version}/{name}: empty get oracle"
    );
    assert_eq!(
        !oracle.history.is_empty(),
        scenario.versioned,
        "{version}/{name}: history/versioning metadata disagree"
    );

    let directory = TempDir::new().unwrap();
    copy_dir(&source.join("db"), directory.path());
    let what = format!("{version}/{name}");
    println!("legacy compatibility case: {what}");

    let tree = open_tree(directory.path(), &scenario);
    assert_reads(&tree, &oracle, &what);
    if scenario.versioned {
        assert_versioned(&tree, &oracle, &what);
    }
    assert!(
        directory.path().join("_surrealkv_v0_backup").is_dir(),
        "{what}: migration backup was not created"
    );
    tree.close().await.unwrap();

    let tree = open_tree(directory.path(), &scenario);
    assert_reads(&tree, &oracle, &format!("{what}, reopened"));
    if scenario.versioned {
        assert_versioned(&tree, &oracle, &format!("{what}, reopened"));
    }
    tree.close().await.unwrap();
}

pub async fn run_all() {
    for (version, name) in [
        ("v0.21.4", "tiny-plain"),
        ("v0.21.4", "tiny-versioned"),
        ("v0.21.4", "tiny-versioned-wal-only"),
        ("v0.21.4", "tiny-versioned-wal-tail"),
        ("v0.21.4", "tiny-wal-only"),
        ("v0.21.4", "tiny-wal-tail"),
        ("v0.20.1", "tiny-versioned-wal-only"),
        ("v0.20.1", "tiny-versioned-wal-tail"),
        ("v0.20.1", "tiny-wal-tail"),
    ] {
        run_case(version, name).await;
    }
}
