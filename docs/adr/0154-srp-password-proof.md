# ADR 0154 — Telegram SRP password proof primitives

Status: G1 source checkpoint; exact-head CI is required before merge. This is not a
live Test DC, physical-device, release, overall-G1, or `core-wave1-ready` claim.

## Context

The DH handshake and record layers provide validated safe-prime parameters,
fixed-width arithmetic, injected randomness, and Sans-I/O framing, but they do not
provide the Telegram 2FA SRP password proof. A previous uncompiled draft was not
accepted as evidence. The gotd `crypto/srp` reference vector supplies an independent
deterministic check for `A` and `M1`.

## Decision

Add `stg_wire::srp` as a `no_std` Sans-I/O module. It accepts an existing
`ValidatedDhParams`, so callers cannot bypass the DH safe-prime and generator
validation capability. The implementation covers:

- `PH1 = SH(SH(password, salt1), salt2)` with `SH(data, salt) = H(salt | data | salt)`;
- PBKDF2-HMAC-SHA512 with 100,000 iterations and a 64-byte output, followed by PH2;
- canonical fixed-width big-endian `A`, `B`, `v`, `S`, and proof inputs;
- `u = H(A | B)`, `k = H(P | g)`, and the gotd-compatible `M1` construction;
- caller-supplied deterministic exponents for mock servers and a CSPRNG-backed
  `RandomSource` entry point for production callers.

The exponent `a + u*x` is reduced modulo `p-1` using fixed-width arithmetic. The
nonzero-exponent requirement and an explicit zero-base/zero-reduced-exponent mask
preserve the big-integer result, including the degenerate `0^0` edge case. `u == 0`,
zero exponents, malformed/out-of-range `B`, and RNG failures are rejected. Secret
intermediates use zeroizing owners; debug output for an answer is redacted.

The binary fixture `rust/stg-wire/tests/fixtures/srp-official.bin` is the transcribed
gotd `TestSRP` vector (1,118 bytes, SHA-256
`6601de65c7c3243e198c9bf2bad90d867a3886e83aa6e46a6d9b531358ba4ae9`). Its layout is
password, salt1, salt2, `P`, `B`, `a`, expected `A`, and expected `M1`. The Python
oracle previously checked the vector; native Rust CI must independently compile and
run the Rust tests before this ADR can be called verified.

## Boundaries

This increment does not open a socket, select an OS RNG, persist a password or
verifier, implement server-side SRP, integrate PFS renewal, or integrate the existing
`message_id::ServerTime` snapshot producer. Transport/session integration, deterministic
mock-server replay/ACK coverage, and any live Test DC operation remain separate gates.
Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval.
