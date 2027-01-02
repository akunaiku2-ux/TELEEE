# ADR 0040 — Bounded Telegram RSA_PAD and pinned RSA public keys

Status: G1 source checkpoint. Exact-head CI and merge state are recorded in the
implementing PR and Status Board #2. This ADR does not claim a local native
build, live Test DC, physical-device verification, release, overall G1
completion, or `core-wave1-ready`.

Date: 2026-12-29 UTC.

## Context

BAB 8.2 of `docs/prompts/PROMPT-AGENT-CORE.md` requires the authorization-key
sequence to select a pinned RSA key after `resPQ`, factor `pq`, and then perform
the Telegram `RSA_PAD` construction before `req_DH_params`. The pinned public
keys and their provenance are in `schemas/PROVENANCE.md`; no private key is
present or needed.

The earlier codec and factorization increments deliberately stopped before
RSA_PAD. This increment implements that bounded cryptographic gate without
adding a socket, an OS RNG, a private-key operation, DH, or a third-party
Telegram wrapper.

## Decision

Add `rust/stg-wire/src/rsa_pad.rs` and export it from `stg-wire`.

1. `RsaPublicKey::from_pem` accepts exactly one PKCS#1 `RSA PUBLIC KEY` PEM
   block. `from_der` accepts one complete canonical DER SEQUENCE containing two
   positive INTEGERs. Indefinite, non-minimal, negative, trailing, oversized,
   and malformed forms fail closed. PKIX and private-key labels are not silently
   accepted.
2. The parsed key retains a minimal big-endian modulus in a fixed 256-byte
   array and a `u32` public exponent. `validate_telegram` requires exactly a
   2048-bit odd modulus and exponent 65537. Parsing alone does not bypass that
   policy.
3. `fingerprint` computes SHA-1 over `TL(n:string) || TL(e:string)` using
   minimal big-endian values. A long TL byte/string field uses `0xfe` followed
   by a **three-byte little-endian length**, then zero padding to a four-byte
   boundary. Digest bytes 12..20 are interpreted as signed little-endian `i64`.
   `PinnedRsaKey::parse_pinned` additionally requires the parsed fingerprint to
   equal the fingerprint selected from `resPQ`.
4. `rsa_pad` implements the exact BAB 8.2 sequence: inner data at most 144
   bytes; random padding to 192 bytes; byte reversal; a fresh 32-byte temporary
   key per attempt; `SHA256(temp_key || data_with_padding)`; AES-256-IGE with a
   zero 32-byte IV over 224 bytes; `temp_key XOR SHA256(aes_encrypted)`;
   `adjusted_key || aes_encrypted` as a 256-byte big-endian candidate; retry
   when that candidate is greater than or equal to the modulus; and raw RSA
   public-key exponentiation with an exactly 256-byte big-endian result.
   Initial padding is generated once, while a retry generates a new temporary
   key, matching the protocol construction.
5. Random bytes come only from the existing injected `record::RandomSource`.
   The local retry cap is 64 attempts and is an anti-DoS bound, not a Telegram
   server limit. The implementation performs no random generation itself.
6. Fixed-size arithmetic uses 32 little-endian `u64` limbs (2048 bits), fixed
   double-and-add modular multiplication, and 32 rounds for the public `u32`
   exponent. This avoids a new big-integer dependency and keeps the crate
   `no_std + alloc`. It is not a private-key or secret-exponent constant-time
   implementation; secret DH exponentiation remains a separate gate.
7. `RsaPublicKey`, `EncryptedRsaData`, temporary buffers, and arithmetic values
   redact or zeroize sensitive material as appropriate. SHA-1 is used only for
   the MTProto-mandated fingerprint, never as a replacement for SHA-256 in
   RSA_PAD.

## Verification artifacts

- `rust/stg-wire/tests/fixtures/rsa-pad-zero.bin` is the 256-byte result of the
  independent gotd `crypto/rsa_pad_test.go` `TestRSAPad` vector: 144 ASCII `a`
  bytes, the pinned production public key, and `ZeroRand`. Its SHA-256 is
  `e7f8903bc62da5a0fd544abd09f2ea52a8af7034d30ae3151c1329a451671321`.
- An independent Python/OpenSSL model reproduced that ciphertext and verified
  the retry case. The first scripted temporary key
  `7d9406bdc6cd6bc32ec9ec1c1c6b6a15e95f4f225220803a8fef0415a2e5e11a`
  produces a candidate greater than or equal to the production modulus; the
  following zero temporary key produces the golden result.
- A second independent fixed-limb Python model checked modular addition,
  multiplication, small exponentiation, and full 2048-bit public exponentiation
  against Python bigint arithmetic. OpenSSL independently parsed both pinned
  PEMs and reproduced their documented fingerprints.
- Rust tests cover standard SHA-1 vectors, both pinned fingerprints, strict
  PEM/DER rejection, Telegram key policy, the golden RSA_PAD vector, modulus
  retry, retry exhaustion, random-source failure, oversized inner data, fixed
  arithmetic, and redacted Debug output.

## Boundaries and remaining gates

This increment does not implement RSA private-key parsing/decryption, RSA
signature verification, `req_DH_params` handshake state, DH safe-prime checks,
PFS/SRP, socket/DNS transport, durable session state, or live Test DC behavior.
No local native Rust build/test/lint/cross-compilation is claimed; exact-head
`ci-core`, `ci-android-ffi`, and `ci-android-apk` results must be reviewed in
GitHub Actions. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate
explicit approval.

## Addendum — subsequent DH gate

ADR-0147 and BAB 28.21 subsequently cover bounded DH safe-prime,
generator/residue, strict public-value, RNG, and full-pair cache validation.
They do not implement `server_DH_params_ok`, secret-exponent timing review,
DH shared secrets, PFS/SRP, transport, or live verification.
