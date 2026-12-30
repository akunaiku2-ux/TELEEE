# Self-review G1 — MTProto 2.0 record layer (non-live)

**Status: READY as an uncompiled source checkpoint; not CI PASSED, not G1 complete.**

Date: 2026-12-29 UTC. Repository branch: `arena/1214e927-teleee`.
This review covers the record-layer source, tests, fixtures, manifest/lockfile,
and documentation written for Issue #9. It does not establish compilation,
test execution, live Test DC behavior, physical-device behavior, or a release.

## Scope and evidence boundaries

Changed source inputs:

- `rust/stg-wire/src/record.rs`: MTProto 2.0 KDF, AES-256-IGE over RustCrypto
  AES block primitives, constant-time `msg_key` verification, record encoding/
  decoding, injected randomness/time, session/direction/length/padding checks,
  and integration with the existing bounded `ReplayTracker`.
- `rust/stg-wire/src/lib.rs`: exports `record` alongside the existing modules.
- `rust/stg-wire/Cargo.toml` and `rust/Cargo.lock`: direct pinned `aes 0.9.1`,
  `sha2 0.11.3`, `subtle 2.6.1`, and `zeroize 1.8.1` dependencies with no
  Telegram client wrapper or I/O dependency.
- `rust/stg-wire/tests/fixtures/record-ige-aes256.bin` and the two
  `record-mtproto2-*-envelope.bin` files: small synthetic independent vectors.
- `docs/adr/0025-mtproto-record-layer.md`, this review, and
  `docs/core-progress.md`: decisions, provenance, and accurate status.

No `app-android/**`, workflow, pinned schema, `SessionStore`, authorization-key
handshake, Obfuscated2, socket, or live-probe file is changed. Existing container,
gzip, ACK, resend, and bad-message code is retained rather than redefined.

No local `cargo`, `rustc`, `rustfmt`, Android cross-compilation, or live Test DC
probe was run. The API names and third-party calls were checked against the
downloaded RustCrypto source for the locked versions, but that is not compiler
evidence. `git diff --check`, TOML parsing, independent Python/OpenSSL fixture
verification, and this static review are not Rust test evidence.

## BAB 28.1 — module/dependency/trait review

- `record` is registered in `stg-wire/src/lib.rs`; the crate remains `#![no_std]`
  and the module uses `alloc`, `core`, and the four direct dependencies above.
- `aes::cipher::{Array, BlockCipherEncrypt, BlockCipherDecrypt, KeyInit}`,
  `aes::{Aes256, Block}`, `sha2::{Digest, Sha256}`, `subtle::ConstantTimeEq`,
  and `zeroize::Zeroize` were checked against the downloaded locked-source APIs.
  `aes` and `sha2` have default features disabled; their zeroize features are
  explicit. Final feature unification and bare-metal compilation remain CI gates.
- `AuthKey`, `IgeMaterial`, and temporary plaintext/ciphertext buffers have drop
  zeroization. `RandomSource` is an injected trait, not an OS RNG implementation.
- Every `RecordError` display arm is present. `From<MtprotoError>` and
  `From<RandomSourceError>` are explicit; no error is silently discarded.
- Public record APIs are Sans-I/O and bounded. No future, socket, Android `cfg`,
  or `Send` bound is introduced in this increment.

**Not checked by compilation:** names, trait bounds, macro expansion, formatting,
lint cleanliness, and target-specific feature behavior must be established by the
remote exact-head CI batch.

## BAB 28.2 — correctness review

- KDF uses `x=0` for client and `x=8` for server, includes random padding in the
  SHA-256 input, and takes bytes 8..24 of the large hash. AES key/IV composition
  uses the 32-byte two-block IGE IV. Client and server gotd KDF vectors are tests.
- IGE encryption/decryption uses previous ciphertext/plaintext blocks and the two
  IV blocks. `chunks_exact(16)` plus equal-length/whole-block guards prevents
  partial-block processing and silent padding. The independent OpenSSL vector
  covers three blocks in both directions.
- Full client and server envelope fixtures independently cover the external
  header, inner little-endian fields, padding, `msg_key`, KDF, and IGE composition.
  They were decrypted again with Python/OpenSSL, including `msg_key` verification.
- Body length is at least four bytes and a multiple of four (not a multiple of
  AES blocks); total plaintext including padding is block-aligned. Negative,
  excessive, and out-of-buffer lengths fail closed. Padding is restricted to
  12..1024 bytes and all size/offset calculations use checked arithmetic.
- `msg_key` is compared constant-time before inner fields are trusted or body
  bytes are copied. `auth_key_id`, expected session, direction parity, nonzero
  client fractional msg_id, and nonnegative seq_no are checked.
- Receive time uses the injected synchronized server clock and the closed
  `[-300s,+30s]` window. Unsynchronized/negative/overflowing time fails closed;
  no local-clock fallback or replay bypass is present.
- Existing `ReplayTracker` is reused. `TooOld` is an explicit error; duplicates
  are not redispatched but retain parity-based ACK behavior. The test drives
  1,001 IDs and then an ID below the retained oldest entry. No global receipt
  monotonicity is imposed.
- The tests are source additions, not passed-test evidence until CI executes them.

## BAB 28.3 — security review

- External envelope length is capped before allocation/decryption. Body output is
  capped at 1 MiB; plaintext and envelope maxima are checked constants. Random
  padding length is bounded before reservation; all allocations use `try_reserve`.
- `msg_key` and auth-key ID comparisons use constant-time equality. No
  verification failure falls back to unauthenticated plaintext.
- Key material, hash intermediates, AES temporary key, previous plaintext blocks,
  and temporary plaintext/ciphertext buffers are zeroized. Debug output redacts
  `AuthKey` and does not print body bytes. Fixtures contain only synthetic keys.
- No `unsafe` code, real credential, Telegram session, live DC value, or secret
  log is added. Error values do not contain plaintext or key material.
- The module does not perform a socket disconnect itself. The connection owner
  must discard the packet and close the connection on a record-validation error;
  that integration remains an explicit G1 gate rather than a claimed result.

## BAB 28.4 — cleanliness/ownership review

- No `todo!`, `unimplemented!`, `dbg!`, debug print, commented-out implementation,
  or production `unwrap`/`expect` was found in the new module. Tests use
  assertions and typed errors.
- Opaque object bodies remain separate from the manual service schema. Unknown
  constructor policy, container limits, gzip limit, ACK batching, bounded resends,
  and bad-message mappings are not weakened or reimplemented here.
- No `app-android/**` or other UI-owned path is included. No contract tag,
  release, merge, or live-probe action is part of this review.

## BAB 28.5 — process and next batch

The code, tests, fixtures, ADR, progress note, and this review were written before
this static review. The next process step is one consolidated exact-head CI batch
for the resulting code commit, followed by a documentation-only `[skip ci]`
checkpoint for any verified run metadata. No CI result is claimed for a
`[skip ci]` SHA, and `MERGEABLE` is not CI approval.

Current increment CI count: **0 run triggered by this review**. Historical run IDs
for earlier SHAs remain historical and do not verify this tree. After CI, update
the exact full SHA and actual job results; do not infer success from source review.
Live Test DC still requires `STG_TEST_DC_ONLY=1` and explicit authorization.
