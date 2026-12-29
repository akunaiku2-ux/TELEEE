# TELEEE dependency patch: SurrealKV hash backend

## Provenance

- Upstream: `https://github.com/surrealdb/surrealkv`
- Release: tag `v1.4.0`, commit `b0e974d5d2ca81cd3da3ab2f1f3de8646c2b4038`
- Upstream license: Apache-2.0; the upstream `LICENSE` is retained here.
- Included packages: `surrealkv 1.4.0` and its `surrealkv-compat-rocksdb 0.2.4`
  production sources. `surrealkv-compat-v1` and `surrealkv-compat-indxdb` remain
  registry dependencies; CLI, simulator, benches, and upstream test-only modules
  are not part of this dependency-only vendor.

This is a source patch, not a claim that the upstream release has changed. The
workspace uses the local path `vendor/surrealkv` directly. The upstream
workspace and dev-only manifest sections are intentionally omitted so TELEEE's
lockfile contains only the runtime graph used by `stg-store`. The host fmt gate
uses `cargo fmt -- --check` (without `--all`) so all TELEEE workspace members are
checked without rewriting this pinned upstream vendor through path dependencies.

## Reason for the patch

The resolved upstream graph selected `xxhash-rust 0.8.21`, whose registry
license is `BSL-1.0` (Boost Software License 1.0). TELEEE's current license
policy rejects it; no global allowlist entry or per-crate license exception is
used to hide that result. The replacement is `twox-hash 2.1.5`, whose registry
license is MIT.

Both manifests pin `twox-hash =2.1.5` with `default-features = false` and only
the required `alloc`/hash features. The `alloc` feature is needed for streaming
`XxHash3_64`; no random-number feature is enabled.

## Mechanical substitutions

The public SurrealKV API and on-disk format code are otherwise retained. The
following API mappings preserve the original algorithms and zero/default seeds:

| Upstream `xxhash-rust` | Patched `twox-hash` |
| --- | --- |
| `xxh3::xxh3_64(data)` | `XxHash3_64::oneshot(data)` |
| `Xxh3::new()`, `update`, `digest` | `XxHash3_64::new()`, `write`, `finish` |
| `Xxh32::new(0)`, `update`, `digest` | `XxHash32::with_seed(0)`, `write`, `finish() as u32` |
| `Xxh64::new(0)`, `update`, `digest` | `XxHash64::with_seed(0)`, `write`, `finish` |

`std::hash::Hasher` is imported where streaming methods are used. The changes
are limited to `src/migrate/mod.rs`, `src/ring/index.rs`, `src/sstable/ribbon.rs`,
the test-only digest expression in `src/wal/writer.rs`, and
`crates/surrealkv-compat-rocksdb/src/checksum.rs`, plus the two manifests and
removal of omitted upstream test-module declarations.

## Required verification

This patch is not considered verified until CI proves all of the following on
the final commit:

1. `cargo test --workspace --locked`, including the existing SurrealKV write,
   read, and versioned-read diagnostic in `stg-store`.
2. Android `arm64-v8a` API 26 compilation/link and the FFI storage self-check.
3. `cargo deny` with advisories, bans, licenses, and sources all passing; the
   lockfile must contain `twox-hash 2.1.5` and no `xxhash-rust`.
4. A review of hash/format compatibility against upstream vectors or persisted
   fixtures before claiming compatibility with existing SurrealKV databases.

No live Test DC or physical-device result is implied by this document.

## Final review evidence (2026-12-29)

- Code checkpoint `66a7f769dc84fd6f1c8e7f139d8541d26fcca0bc` passed the
  host, supply-chain, no_std, Android, and five targeted SurrealKV compatibility
  tests in CI. The targeted suite covers six RocksDB scenarios and nine legacy
  migration/reopen scenarios.
- A local non-compilation audit compared 97 payload files with the upstream
  fixtures with zero mismatches; all 113 fixture files are tracked, including
  the six RocksDB WAL files. This audit is fixture-integrity evidence, not a
  substitute for the CI execution results above.
- The common-source comparison found the substitutions, manifest pruning, and
  omitted test modules described above. `src/transaction.rs` and
  `src/sstable/error.rs` differ from upstream only by trailing-whitespace
  normalization; no token or behavior changed.
- Compatibility is claimed only for the reviewed upstream vectors and fixtures,
  not for untested database versions or formats. No live Test DC or physical
  device result is implied.
