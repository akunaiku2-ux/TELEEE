# RocksDB compatibility fixture

`tiny-versioned/` is copied unchanged from SurrealKV **v1.4.0**, commit
`b0e974d5d2ca81cd3da3ab2f1f3de8646c2b4038`, at
`tests/fixtures/rocksdb/tiny-versioned/`.

Upstream documents this fixture as a database written by the real RocksDB C++
11.0.0 fork used by SurrealDB. Its `dump.tsv` is the oracle captured from
RocksDB: `V` rows contain every version (key, HLC timestamp, sequence, kind,
and resolved value digest), and `S` rows contain the latest live values.
The fixture uses table format 7 with XXH3 checksums and includes blob values.
It is test data, not a production database or a generated build artifact.

`SHA256SUMS` records the exact copied bytes. The integration test copies the
`db/` directory to a temporary directory before migration so the source
fixture is never modified. No `xxhash-rust` package or fixture generator is
added to TELEEE's dependency graph.
