# Self-review G1 — manual MTProto objects (non-live)

**Status: READY as an uncompiled source checkpoint; not CI PASSED, not G1 complete.**
Scope is the current uncommitted/pushed exact-head batch described below. This
review does not establish compilation, tests, live Test DC behavior,
physical-device behavior, or a release.

Date: 2026-12-29 UTC. Repository branch: `arena/1214e927-teleee`.

## Scope and evidence boundaries

Changed source inputs:

- `rust/stg-tl/src/lib.rs`: bounded raw slice reader/writer plus tests.
- `rust/stg-tl-gen/src/schema.rs`: separate manual-schema inclusion, canonical
  service-form CRC tests, and explicit preservation of legacy `%Name` mismatch.
- `schemas/mtproto-manual.tl`: six canonical service declarations kept separate
  from pinned schema.
- `rust/stg-wire/src/mtproto.rs`: manual codecs, bounded gzip inflation, replay
  tracking, and deterministic tests; `stg-wire/src/lib.rs` exports the module.
- `rust/stg-wire/Cargo.toml` and `rust/Cargo.lock`: `stg-tl`, locked
  `miniz_oxide 0.9.1` with `with-alloc` and no default `std`, and locked
  `crc32fast 1.5.6` without default `std`.
- `rust/stg-wire/tests/fixtures/`: independently generated gzip/container
  vectors, including optional headers, checksum failures, trailing data, nested
  containers, and the exact 32 MiB/32 MiB+1 boundary.
- `docs/adr/0024-mtproto-manual-objects.md`, `docs/mtproto-spec-notes.md`,
  `docs/core-progress.md`, and `schemas/PROVENANCE.md`: decisions, status, and
  provenance. These do not modify generated golden output or pinned schemas.

No `app-android/**`, workflow, pinned `schemas/mtproto.tl`, or `schemas/api.tl`
change is included. No local `cargo`, `rustc`, `rustup`, or native `rustfmt` is
available or used for compilation. The WASM formatter parsed all four changed
Rust files with edition 2024 and reported no remaining format difference. This
is formatting evidence only. TOML parsing, independent Python CRC/gzip fixture
checks, `git diff --check`, and the static G0 contract audit are not Rust test
evidence.

## BAB 28.1 — module/dependency/trait review

- `stg-wire/src/lib.rs` exports `pub mod mtproto;`; the module uses `alloc`,
  `core::fmt`, `stg_tl`, `miniz_oxide`, and `crc32fast`. Both external crates are
  pinned in the existing lockfile; no Telegram client wrapper or OS/I/O dependency
  was introduced.
- `stg-tl` reader methods return `Result<_, TlError>`; manual-codec reader
  failures use `From<TlError> for MtprotoError`. The new error enum has explicit
  display arms for gzip, replay, and constructor failures.
- The `no_std` style is retained: the module forbids unsafe code, uses
  `extern crate alloc`, and does not import `std`. External crates are selected
  with default features disabled and `with-alloc` for miniz. Final transitive
  feature and cross-target verification remains an exact-head CI gate.
- `read_rpc_result` remains private because its result consumes the reader
  remainder; it must not be reused for nested fields. Public top-level decoders
  retain the input borrow lifetime.

**Not checked by compilation:** names, trait bounds, macro expansion, and lint
clean must be established by remote CI. No checkbox is marked as compiler
evidence here.

## BAB 28.2 — correctness review

- Container encoding computes constructor + bare vector count + each 16-byte
  message header + opaque body using checked additions. It rejects more than
  1,020 messages, bodies outside 4 bytes through 1 MiB, encoded containers above
  1 MiB, and direct simple `msg_container` nesting. Zero messages are allowed.
- `validate_container_message_ids` checks container `msg_id > every inner
  msg_id`; `validate_container_seq_no` checks non-negative values and that the
  container sequence is not smaller than an inner sequence. These are structural
  container checks, not a global receive-order rule.
- Bare container messages omit the outer constructor; boxed messages include
  it. `msg_copy` stores a boxed original `Message`, matching gotd's generated
  `mt.MsgCopy` call to `Message.Encode`. The separate gotd raw container path
  uses bare elements. `msg_copy` remains preservation-only; no recursive claim
  is made for its hidden payload.
- The manual schema uses `vector<message>` so canonical text is the official
  `vector message` form and CRC `0x73f1f8dc`; `msg_copy` uses boxed `Message`
  and CRC `0xe06046b2`; gzip uses `string` and CRC `0x3072cfa1`. The old Rust
  literal `0xe064_6b2` was corrected. Legacy `%message`/`%Message` forms are not
  silently stripped to manufacture a matching CRC. Direct `bytes` normalization
  to `string` is tested separately.
- Gzip parsing validates magic/method/reserved flags, optional FEXTRA/FNAME/
  FCOMMENT fields, optional FHCRC, raw DEFLATE completion, exact trailer
  consumption, CRC32, and ISIZE. Inflation uses a boxed streaming state and
  16 KiB output chunks. At the 32 MiB boundary a one-byte probe distinguishes an
  exact-limit stream from additional output. Trailing bytes and malformed or
  truncated input fail closed. `validate_gzip_message_container` applies the
  same container checks after decompression.
- `ReplayTracker` keeps a sorted bounded buffer (500-window/1,000-capacity).
  It accepts an unseen reordered ID inside the window, rejects exact duplicates,
  and rejects IDs below the retained minimum after the window fills. It does
  not require global monotonic receipt. `receive_message` derives ACK from odd
  `seq_no` independently of duplicate handling, including duplicate ACKs.

**Outstanding acceptance work:** full constructor-by-constructor `seq_no`
classification, time-window/bootstrap policy, PFS/SRP, encrypted transport, full
test execution, cross-target/no_std verification, and live behavior are not
complete. Deterministic tests are source additions, not passed-test evidence
until CI runs. In particular, miniz streaming behavior at the exact output
boundary must be confirmed by the remote test run.

## BAB 28.3 — security review

- External-input paths have body/container limits and checked length arithmetic.
  No allocation is based on an unchecked decoded body length. Gzip output is
  counted and capped at 32 MiB; compressed input remains bounded by the TL reader.
  Header optional fields are skipped without allocating their contents.
- Replay state is bounded and sorted; it does not allocate per received message
  after initialization unless the vector needs capacity, and all reservation
  failures are typed. Duplicate handling does not weaken parity-based ACK.
- No secret, credential, Telegram session, authorization key, database, or live
  DC value is included. No `unsafe` code was added. No constant-time comparison
  is applicable to these public constructor/length/checksum checks.

## BAB 28.4 — cleanliness/ownership review

- No `todo!`, `unimplemented!`, `dbg!`, debug print, commented-out implementation,
  or new production `unwrap`/`expect` was found in the codec. Tests use `assert!`
  and `?`, not production error suppression.
- Documentation distinguishes written source, formatting/static checks, and
  compiled/passed/live evidence. ADR-0024 records the manual-object decision and
  remaining gates.
- `git diff --check`, WASM formatting, TOML parsing, independent fixture checks,
  and the static G0 contract audit were run locally. `verify_lockfile.py` cannot
  complete metadata resolution without Cargo; this is not a passing lockfile
  verification.

## BAB 28.5 — process and next batch

This is a source checkpoint with documentation/ADR updates. The next step is one
consolidated remote CI batch on the resulting exact head: format, clippy, tests,
TL profiles, supply-chain/lockfile verification, Android FFI/APK as applicable,
and no_std checks including `thumbv7em-none-eabi`. Any failure is collected into
one repair batch. No merge is performed by this review; stop before merge and
request the user's **Continue** decision after verification.
