# ADR 0038 — Bounded auth-key PQ codecs and pinned RSA selection

Status: G1 source checkpoint. Exact-head CI and merge state are recorded in the
implementing PR and Status Board #2. This ADR does not claim a local native build,
live Test DC, physical-device verification, release, G1 completion, or
`core-wave1-ready`.

Date: 2026-12-29 UTC.

## Context

BAB 8.2 of `docs/prompts/PROMPT-AGENT-CORE.md` requires the official authorization
key creation sequence to begin with `req_pq_multi`, decode `resPQ`, select an official
RSA public key by fingerprint, and only then factor the 64-bit `pq`. The pinned
`schemas/mtproto.tl` declarations are:

- `req_pq_multi#be7e8ef1 nonce:int128 = ResPQ`;
- `resPQ#05162463 nonce:int128 server_nonce:int128 pq:string
  server_public_key_fingerprints:Vector<long> = ResPQ`.

`schemas/PROVENANCE.md` pins the production and Test RSA public keys and their
signed fingerprints. Those values were independently reproduced from the local PEM
files with a Python DER/TL/SHA-1 check during this increment. No private key is
included or needed by this module.

## Decision

Add `rust/stg-wire/src/auth_key.rs` and export it from `stg-wire`. The module is
Sans-I/O, `no_std + alloc`, and performs no socket, DNS, RNG, RSA, DH, storage, or
live network operation.

1. `encode_req_pq_multi` writes exactly the pinned constructor ID and caller-supplied
   16-byte nonce. It does not generate a nonce or claim CSPRNG quality. The caller
   owns nonce generation and zeroization.
2. `decode_res_pq` accepts one complete body no larger than the existing 1 MiB
   message-body bound, requires four-byte alignment, constructor identity, two
   nonces, an exactly eight-byte (`64`-bit) `pq`, a boxed `Vector<long>`, zero TL
   padding, and exact input consumption. It returns borrowed `pq` and fingerprint
   bytes; it does not allocate a vector from an attacker-controlled count.
3. The fingerprint vector has a local bound of **64** entries. This is an explicit
   resource bound, not a claimed Telegram server limit. Empty, negative, excessive,
   truncated, nonzero-padding, and trailing forms fail closed. The iterator exposes
   signed little-endian `i64` values without copying the input.
4. `RsaKeyProfile` distinguishes `Production` and `Test`. `pinned_rsa_key` returns
   the corresponding public PEM and fingerprint from `schemas/PROVENANCE.md`.
   `ResPq::select_pinned_key` selects only the requested profile. Unknown rotation
   fingerprints are ignored when the expected pinned fingerprint occurs exactly
   once; an absent expected key, a duplicate expected key, or the opposite pinned
   profile is rejected. This prevents silent production/Test key substitution.
5. `ResPq` and `PinnedRsaKey` redact sensitive/raw material in `Debug`. Nonce
   correlation remains an explicit caller operation through
   `matches_request_nonce`; decoding alone does not authenticate a handshake.
6. A `bot-worker` registry test pins the generated `req_pq_multi` and `resPQ`
   constructor IDs to the same values used by the manual codec. No schema, generated
   registry file, dependency, lockfile, workflow, FFI/UDL, or UI-owned path is changed.

## Verification artifacts

Three small independent golden fixtures are stored under
`rust/stg-wire/tests/fixtures/`:

- `req-pq-multi.bin` — 20 bytes, SHA-256
  `e2f4c121f39097c93e4504c076572d72f93df34530bb1c8d16c789feb20a06e0`;
- `res-pq-production.bin` — 72 bytes, SHA-256
  `c71ae7a451747776d36ef628afb85f3eafcf2e777a61376dd6a22ce7725b1366`;
- `res-pq-test.bin` — 72 bytes, SHA-256
  `613f09c541f8c426565d71a623c537ed31a15ab54f4e6617c657b7079845cfec`.

They were generated with a separate Python TL encoder using fixed public test
nonces, an eight-byte test `pq`, the pinned signed fingerprints, and one unknown
rotation fingerprint. Tests cover exact request bytes, both response profiles,
nonce correlation, fingerprint iteration, pinned PEM SHA-256 provenance, key
selection, unknown/duplicate/opposite profiles, wrong constructors, wrong `pq`
length, nonzero padding, negative/excessive/short vectors, empty vectors, truncated
and trailing input, oversized input, and redacted debug output.

## Boundaries and remaining gates

At the time of this codec-only checkpoint, this increment did **not** factor `pq`,
implement Pollard's rho/Brent, validate `p < q` or `p*q`, parse or verify RSA
signatures, implement RSA_PAD, derive DH values, verify safe primes, implement
PFS/SRP, correlate a complete handshake state machine, open sockets, or contact a
Test DC. Those were subsequent bounded increments. Exact-head `ci-core`,
`ci-android-ffi`, and `ci-android-apk` results must be recorded in the
PR/Status Board before merge. Live Test DC requires `STG_TEST_DC_ONLY=1` plus
separate explicit approval.

Addendum: ADR-0039 and BAB 28.19 subsequently implement bounded Pollard-rho/Brent
factorization, big-endian `pq_u64`, distinct-prime/`p < q`/exact-product validation,
and deterministic fallback tests in `stg-wire::pq`. RSA_PAD and the later DH/PFS/SRP,
handshake-integration, live, device, and release gates remain open.

Addendum: ADR-0040 and BAB 28.20 subsequently add strict pinned PKCS#1 public-key
parsing, MTProto fingerprint verification, and bounded Telegram RSA_PAD in
`stg-wire::rsa_pad`. DH/safe-prime, PFS/SRP, complete handshake/transport
integration, and live/device/release gates remain open.
