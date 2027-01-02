# ADR 0041 — DH shared-secret derivation and handshake KDF helpers

Status: G1 source checkpoint. Exact-head CI and merge state are recorded in the
implementing PR and Status Board #2. This ADR does not claim a local native
build, live Test DC, physical-device verification, release, overall G1
completion, or `core-wave1-ready`.

Date: 2026-12-29 UTC.

## Context

ADR-0145 implemented bounded DH safe-prime, generator/residue, strict
public-value, RNG, and cache validation, but deliberately stopped before a
secret-exponent path. BAB 8.3 requires that path's timing risk to be assessed
and documented; BAB 8.4 requires the 256-byte authorization key, its SHA-1
metadata, nonce hash, initial salt, and temporary handshake key/IV derivation.
This increment adds those bounded primitives without opening a socket or
implementing the complete handshake state machine.

The independent vectors are test-only. They are derived from the existing
`dh-official.bin` modulus and fixed gotd test values; no production credential,
private key, real DC key, or live exchange is included.

## Decision

1. `ValidatedDhParams::derive_shared_secret` accepts a strict-range public peer
   value and a caller-owned, fixed 256-byte secret exponent greater than one.
   The full 2048-bit exponent domain is retained because gotd does not reduce
   or bound it to `p-2`; this is required by its independent vectors. The
   result is an owned `DhSharedSecret` containing exactly 256 big-endian bytes,
   including left zero padding. It does not generate an exponent or use an OS
   RNG.
2. Secret exponentiation uses a separate fixed 512-nibble schedule. Every
   nibble performs four squarings and one multiplication; window selection is
   a fixed mask scan rather than a secret table index. Montgomery REDC uses
   fixed carry-propagation bounds and a masked final conditional subtraction.
   Arithmetic invalidity is accumulated through the schedule and returned only
   after the fixed work, rather than taking an early secret-dependent exit.
   The earlier variable-work public-exponent routine is not used for the
   secret path.
3. `DhSharedSecret` redacts `Debug` and zeroizes its owned value on drop. Its
   `auth_key_id` is SHA-1(value)[12:20], `auth_key_aux_hash` is
   SHA-1(value)[0:8], and conversion to the existing record-layer `AuthKey`
   derives the ID instead of accepting an unrelated caller-supplied ID.
4. `auth_key.rs` now provides fixed-width helpers for `new_nonce_hash1/2/3`,
   constant-time nonce-hash verification through `subtle`, the initial salt
   `new_nonce[0:8] XOR server_nonce[0:8]`, and the temporary AES-256 key/IV
   formulas. Nonces remain exactly 32 and 16 bytes, so leading zeroes are never
   stripped by integer conversion. Temporary key/IV values redact `Debug` and
   zeroize on drop.
5. This is a source-level timing review, not a formal constant-time proof, a
   compiler/CPU verification, or an independent cryptographic audit. The
   fixed-limb implementation remains subject to review before production use.
   No handshake decryption, `set_client_DH_params`, retry/fail state handling,
   PFS/SRP, durable session state, socket/DNS transport, or live operation is
   added.

## Alternatives and trade-offs

- Reusing the existing public-exponent window loop was rejected because its
  zero-nibble skip and data-dependent carry loop do not provide the requested
  fixed-work secret-exponent path.
- Adding a general big-integer dependency was not chosen for this bounded
  increment; retaining fixed-limb storage keeps the `no_std + alloc` design
  and makes the arithmetic bounds visible. The trade-off is a larger custom
  arithmetic review surface and substantial CPU cost.
- A third-party Telegram client or wrapper was not used, consistent with the
  clean-room CORE constraint. gotd is used only as an independent behavioral
  oracle and vector source, not as a runtime dependency.
- Degenerate exponents and shared values fail closed. This can reject unusual
  but mathematically possible keys; that is intentional at this security
  gate and must be revisited if protocol compatibility evidence requires it.

## Verification artifacts

- `rust/stg-wire/tests/fixtures/dh-shared-official.bin` is 3,072 bytes in this
  order: `p || g_a || b || g_b || shared || client_a || client_g_a ||
  client_shared || random_b || random_shared || leading_exponent ||
  leading_shared`, with each integer encoded as exactly 256 big-endian bytes.
  Its SHA-256 is
  `eb439e04e80032a7cd9062c19fabf21abcda0b1c2be89343a8ae958ae2584a39`.
  The final pair is a deterministic test-only regression generated from the
  gotd `g_a` peer and `client_a + 243`; its shared value begins with `0x00` and
  verifies fixed-width left zero padding.
- The gotd fixed-b vector checks `g_a^b mod p`, auth-key ID
  `91094ce16ee2ee73`, aux hash `02e23ebc3a797cf0`, and the documented nonce
  hash/salt/temporary-key values. A separate fixed client exponent checks
  both `g_b^a` and `(2^a)^b`; the second deterministic vector checks another
  full-width exponent. These are independent Python `pow` oracles, not native
  Rust test results.
- `/tmp/teleee_ct_mont_model.py` is an editing-time fixed-limb model. Its
  corrected REDC and full 512-nibble schedule matched Python `pow` for the
  generated gotd/fixture vectors and random 2048-bit cases. It is not
  production Rust and is not a constant-time implementation.
- Rust unit tests cover the fixture hash and conversions, full-width shared
  secrets in both directions, a leading-zero shared-value encoding, auth-key
  metadata, nonce hashes and invalid tags, leading-zero nonce KDFs, salt,
  redaction, small-modulus schedule equivalence, and fail-closed
  exponent/peer/degenerate-value cases. Native
  Rust compilation and test execution remain exact-head GitHub Actions gates.

## Boundaries and review triggers

No local native Rust build/test/lint/cross-compilation is claimed by this
ADR. Exact-source-head `ci-core` `53310815935`, `ci-android-ffi` `53310815838`,
and `ci-android-apk` `53310815904` passed before PR #104 merged at
`e906f2aebb735bbfdf3a5e4a4a768296b4c4b4cd`. Post-merge core `53313600970`, FFI
`53313600990`, and APK `53313600933` all passed. Later increments require their
own exact-head evidence.
Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval.

Revisit this decision if an audited fixed-limb or big-integer primitive is
adopted, if compiler/CPU constant-time evidence is available, if a protocol
vector exposes a range-compatibility issue, or if the handshake state machine
needs different ownership/zeroization boundaries. Until then, do not describe
this increment as a completed handshake, an audited constant-time DH
implementation, a live verification, or a release.
