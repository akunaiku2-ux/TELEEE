# Self-review BAB 28 — DH shared secret and handshake KDF

**Status: source checkpoint; static review and independent modeling completed
before the consolidated CI batch. Exact-head CI evidence is tracked in the
implementing PR and Status Board #2. This review does not claim a local build,
live verification, release, merge, overall G1 completion, or
`core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## Scope and ownership

This increment changes only:

- `rust/stg-wire/src/dh.rs`: fixed-width secret-exponent derivation, owned
  redacted/zeroizing shared-secret value, auth-key metadata conversion, and
  deterministic tests;
- `rust/stg-wire/src/auth_key.rs`: fixed-width auth-key hashes, nonce hashes,
  initial salt, temporary AES KDF, and tests;
- `rust/stg-wire/src/rsa_pad.rs`: visibility of the existing SHA-1 helper to
  the sibling auth-key module only;
- `rust/stg-wire/tests/fixtures/dh-shared-official.bin`: test-only vectors;
- `docs/adr/0041-dh-shared-secret-and-handshake-kdf.md` and this review.

ADR `0041` was checked as unused in the CORE `0001..0099` ownership range. No
UI ADR in `0100..0199` is added or edited by this increment. The seven
pre-existing protected UI/docs worktree entries remain separate and unstaged;
they are not part of the intended commit.

## Static compilation and API review

- The new runtime code uses only `core`, `alloc`, existing `zeroize`,
  `subtle`, and existing crate modules. No dependency, feature, lockfile,
  schema, generated registry, workflow, FFI/UDL, socket, or RNG implementation
  is added.
- `DhSharedSecret` does not implement `Clone`; its `Debug` output is redacted
  and its owned array is zeroized on drop. `TemporaryAesKeys` follows the same
  redaction/drop policy. New runtime paths contain no `unwrap`, `expect`,
  `panic!`, `todo!`, or `unimplemented!`; test-only decoding uses `unwrap` and
  `panic!` as in the existing test modules.
- Public values are bounded to 256 bytes and nonces to their fixed 32/16-byte
  wire widths. The secret exponent is also a fixed 256-byte array, so there is
  no attacker-controlled allocation or variable-length integer conversion.
- The new public error variants are typed and fail closed. No verifier falls
  back to plaintext, an unauthenticated mode, or a weaker algorithm.
- `subtle::ConstantTimeEq` is used for received nonce-hash comparison. The
  custom fixed-limb arithmetic is explicitly not represented as a formal
  constant-time or independently audited primitive.

These are static checks only. `cargo fmt`, Clippy, host tests, no-std checks,
and Android cross-builds remain GitHub Actions gates and have not been run
locally.

## Correctness and atomicity

- Client and server formulas are kept distinct: the client derives
  `g_b^a mod p` (equivalently `(2^a)^b mod p` in the independent vector), and
  the server derives `g_a^b mod p`. The fixture tests both directions against
  the same expected shared value rather than comparing exponents with different
  values.
- The gotd fixed-b vector, its second deterministic vector, the independent
  client direction, and a deterministic leading-zero shared-value vector all
  match Python bigint `pow`. The full fixed-limb Python model also matches all
  five current full-width cases.
- The exponent domain is the full fixed 2048-bit domain greater than one.
  An initial review incorrectly imposed `exponent <= p-2`; the gotd second
  vector has `random_b > p-1`, so that restriction was removed rather than
  weakening the test. Exponents 0 and 1 remain typed errors.
- Shared values outside `2..=p-2`, including zero, one, and `p-1`, fail closed.
  This is a deliberate security gate and is documented as a compatibility
  review trigger in ADR-0041.
- Auth-key serialization is always exactly 256 big-endian bytes. The added
  vector has a leading `0x00` shared byte and checks that no bytes are stripped.
- Nonce hashes use zero-based/end-exclusive slices: tag `1`, `2`, or `3`, then
  SHA-1 output `[4:20]`. Auth-key ID uses `[12:20]`; aux hash uses `[0:8]`.
  Initial salt XORs only the first eight bytes of the two fixed-width nonces.
- Temporary key/IV formulas preserve the complete nonce inputs, including
  leading zeroes, and the IV ends with `new_nonce[0:4]`. Tests cover both the
  gotd vector and the independent leading-zero regression.
- Failed validation returns before a shared-secret owner is returned. Existing
  validated DH parameter/cache state is not mutated by derivation; no network
  or session state is changed.

## Security and failure review

- No credential, real private exponent, real auth key, password, login token,
  socket, DNS request, real DC, storage, or live exchange is used. All exponents
  in the fixture are fixed test values.
- The secret path uses fixed 512-nibble bounds, fixed carry propagation, and
  mask-based window selection. It avoids the public routine's zero-nibble skip
  and variable carry loop. Arithmetic invalidity is accumulated through the
  schedule instead of using `?` for an early exit. This is source-level risk
  reduction only; compiler, CPU, side-channel, and independent audit
  verification remain open.
- Caller-supplied exponents must come from a CSPRNG. The module does not pretend
  that deterministic test exponents or the existing test random adapters are a
  production RNG.
- Secret values redact `Debug` and owned temporary arrays are zeroized. Caller-
  owned exponent/nonce buffers remain the caller's zeroization responsibility,
  as documented.
- Invalid exponent, peer, nonce tag, nonce hash, shared value, arithmetic
  invariant, or record-key conversion fails closed. No failure path emits a
  secret value in an error or log message.

## Verification artifacts and process

- `git diff --check`: clean after formatting.
- rustfmt WASM parsing/formatting: completed for the three edited Rust files;
  this is not a native build or test.
- Fixture length/hash: 3,072 bytes; SHA-256
  `eb439e04e80032a7cd9062c19fabf21abcda0b1c2be89343a8ae958ae2584a39`.
- Independent Python checks: all five current fixed-limb full-width vectors
  printed `PASS`; the separate bigint assertions and fixture reconstruction
  passed. `/tmp/teleee_ct_mont_model.py` is an editing-time oracle only.
- Rust tests were added for fixture hashes, both DH directions, leading-zero
  serialization, auth-key metadata, all nonce-hash tags, invalid tags, leading-
  zero nonce KDFs, salt, redaction, small-modulus schedule equivalence, and
  fail-closed cases. Exact-source-head CI passed: core `53310815935`, FFI
  `53310815838`, and APK `53310815904`.
- PR #104 merged at `e906f2aebb735bbfdf3a5e4a4a768296b4c4b4cd`. Post-merge core
  `53313600970`, FFI `53313600990`, and APK `53313600933` all passed. Results from
  earlier heads are not inherited by later increments.
- Commit staging was explicit and limited to the CORE/docs/fixture paths listed
  above; protected UI/docs entries were not staged or committed. The seven local
  protected differences remain unstaged after reconciliation.
- Any live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval.

Remaining gates: `server_DH_params_ok` and complete handshake state,
`set_client_DH_params`/retry/fail handling, PFS/SRP, durable cache/session
storage, socket/DC/DNS integration, Lab/probe/core/FFI integration,
independent constant-time/audit review, and independently approved live/device/
release verification.
