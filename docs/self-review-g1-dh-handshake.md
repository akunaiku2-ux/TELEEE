# Self-review BAB 28.22 — DH handshake codecs and Sans-I/O state

Status: source checkpoint before exact-head CI. This review is not a native build,
test run, live handshake, physical-device result, release, or G1 completion claim.

## BAB 28.22.1 — scope and ownership

- Production changes are limited to `rust/stg-wire/src/handshake.rs`, the new
  generator-public helper in `dh.rs`, internal AES wrappers in `record.rs`, and
  the `handshake` export in `lib.rs`.
- `docs/adr/0151-dh-handshake-codecs-state.md`, this BAB 28.22 review, and
  `docs/core-progress.md` record the decision and boundaries.
- Protected UI/docs entries are not staged or committed with this increment.
  No `app-android/**`, dependency, lockfile, schema, workflow, FFI/UDL, socket,
  or live Test DC path is changed.

## BAB 28.22.2 — static API and correctness review

- TL constructors and field order come from `schemas/mtproto.tl`; `stg-tl`
  handles byte-string lengths, padding, and exact input consumption.
- Outer and inner nonce pairs are correlated independently. The server fail
  hash is `SHA1(new_nonce)[4..20]`; `dh_gen_*` uses tags 1/2/3 and the current
  attempt's aux hash.
- Handshake ciphertext must be nonempty, bounded, and block-aligned. The SHA-1
  prefix is checked before inner TL decoding. Encryption uses 0..15 random
  padding bytes and never adds padding implicitly during decryption.
- `g_a` is stored right-aligned in a fixed 256-byte array and sliced at the
  original length; this preserves its numeric big-endian value. `g_b` wire
  encoding may be minimal or fixed-width but remains bounded and nonzero.
- A verified retry sets `retry_id` from the previous aux hash in little-endian
  byte order and requires a fresh exponent on the next explicit prepare call.
  Only verified `dh_gen_ok` returns an owned record `AuthKey` and initial salt.

## BAB 28.22.3 — security and failure review

- Nonce/hash mismatch, malformed TL, bad ciphertext length, invalid padding,
  invalid state, verified server failure, verified `dh_gen_fail`, RNG failure,
  and retry exhaustion fail closed. Errors move an active state machine to
  `Failed`; replay after completion is rejected.
- Secret exponents, temporary plaintext buffers, nonces, and attempt material
  have redaction/zeroization boundaries. Debug output does not print key or
  nonce values. This is not a formal constant-time or side-channel audit.
- Deterministic tests cover TL/AES round trips, leading-zero `g_b`, all three
  `dh_gen` variants, bad hashes/nonces, retry then success, fail, retry limit,
  replay, and explicit RNG failure/exhaustion using the existing official
  fixture. Tests use no socket and no implicit randomness.

## BAB 28.22.4 — verification and remaining gates

WASM rustfmt parsing/formatting and `git diff --check` are editing-time checks
only. Native `cargo fmt`, Clippy, workspace tests, no-std builds, Android FFI,
and APK verification require exact-head GitHub Actions; earlier PR #104 results
are not inherited by this increment.

Remaining gates are PFS/SRP, complete transport/session integration, durable
session storage, deterministic mock-server/replay/ACK composition at the
transport layer, applicable Lab/core/FFI integration, independent constant-time
review, and separately approved live/device/release verification. Live Test DC
requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. No `core-wave1-ready`
claim is made.
