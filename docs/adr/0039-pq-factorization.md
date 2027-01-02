# ADR 0039 — Bounded Pollard-rho/Brent pq factorization

Status: source checkpoint. Deterministic tests and independent static models are
written; exact-head Rust/CI verification is tracked in the implementing PR and
Status Board #2. This ADR does not claim a local native Rust build, live Test DC,
physical-device verification, release, merge, G1 completion, or
`core-wave1-ready`.

Date: 2026-12-29 UTC.

## Context

BAB 8.2 of `docs/prompts/PROMPT-AGENT-CORE.md` requires the authorization-key
sequence to factor the 64-bit `pq` after `req_pq_multi`/`resPQ` and pinned RSA
selection. ADR-0038 implemented the bounded codecs but deliberately left
factorization open. Telegram's authorization-key documentation defines `pq`,
`p`, and `q` as unsigned **big-endian** byte strings and describes `pq` as the
product of two different odd prime numbers. The gotd reference test vectors in
`crypto/pq_test.go` provide an independent official-vector cross-check; this
repository does not add or depend on a third-party Telegram implementation.

## Decision

Add `rust/stg-wire/src/pq.rs` as a `no_std`-compatible, allocation-free module and
export it from `stg-wire`. `ResPq` gains `pq_u64`, `factor_pq`, and
`factor_pq_with_seed`; the codec remains responsible only for TL decoding and
the factorization module remains responsible only for arithmetic.

1. **Input and result invariants.** The modulus must be odd and at least 15,
   the smallest product of two distinct odd primes. A successful `PqFactors`
   contains private fields proving `p < q`, both factors are prime, and
   `u128::from(p) * u128::from(q) == u128::from(pq)`. Prime inputs, even or too
   small inputs, squares, and products with additional factors fail closed.
   The function does not recursively accept a non-semiprime factorization.
2. **Full-range arithmetic.** Modular multiplication and the Brent polynomial
   use `u128`. For `value,c < modulus <= u64::MAX`, the largest polynomial
   intermediate is below `2^128`; the same bound covers modular multiplication
   and the final factor-product check. This includes moduli above `i64::MAX`;
   the API does not silently truncate to signed 64-bit values.
3. **Bounded Brent variant.** The default limit is **1,000,000 Brent polynomial
   evaluations per seed**, with at most **8 seeds**. The batch size is 128 and
   the doubling radius is capped by the remaining iteration budget. A batch
   whose accumulated gcd is the modulus enters the bounded `ys` fallback. All
   polynomial evaluations, including fallback evaluations, share the cap.
   These are local anti-DoS limits, not Telegram protocol constants.
4. **Deterministic seeds and fallback.** `factor_pq` starts with seed zero;
   `factor_pq_with_seed` accepts an explicit reproducibility seed. A SplitMix64-
   style wrapping schedule derives each attempt's polynomial constant and
   starting value from the modulus, seed, and attempt number. A failed seed is
   retried with the next deterministic seed until the seed bound. The seed is
   not represented as CSPRNG output; a production caller may inject one.
5. **Semiprime validation.** A fixed ascending small-divisor pass through 255
   handles small factors. Deterministic Miller-Rabin with the seven bases
   `[2, 325, 9375, 28178, 450775, 9780504, 1795265022]` validates the complete
   unsigned 64-bit domain for the initial modulus and returned factors. This is
   factor validation only; it is not the later DH safe-prime requirement of 40
   random rounds and does not implement safe-prime or generator validation.
6. **Fail-closed errors and ownership.** `PqError` distinguishes invalid limits,
   invalid modulus, non-semiprime input, invalid internal factorization,
   iteration exhaustion, and seed exhaustion. No partial `PqFactors` is
   returned on error. `PqFactors` redacts numeric material in `Debug` and
   zeroizes its stored `pq`, `p`, and `q` on drop using the existing `zeroize`
   dependency. Getters return copies; callers must dispose of any copies they
   retain.

## Verification artifacts

- `rust/stg-wire/tests/fixtures/res-pq-official.bin` is a 64-byte independent
  TL response containing the official `pq = 0x17ed48941a08f981`, fixed public
  test nonces, and the pinned production fingerprint. SHA-256:
  `085da0a77945e002f7297ad1915f5f8a8a78d5b20af89a2d35dad95198e047a1`.
  A separate Python TL decoder verified its constructor, big-endian `pq`,
  padding, vector, fingerprint, and exact length.
- The official factors are `p = 0x494c553b` and `q = 0x53911073`; their product
  is exactly the fixture modulus. OpenSSL independently identified both as
  prime. Tests also cover `15 = 3 * 5` and `378221 = 613 * 617`.
- A large deterministic vector uses `p = 4294967279`,
  `q = 4294967291`, and `pq = 18446743979220271189` (`0xffffffea00000055`).
  OpenSSL independently identified both factors as prime. This vector is above
  `i64::MAX` and exercises the full `u64`/`u128` path.
- The fallback test uses the official modulus, seed zero, and a 16,384-iteration
  cap with two seeds. An independent Python model found that seed zero exhausts
  the cap and seed one succeeds, so the Rust test asserts `attempts() == 2` and
  also checks the one-seed `IterationLimit` failure.
- Additional tests cover deterministic repetition, invalid moduli, primes,
  squares, multi-prime products, zero/excessive limits, full-`u64` modular
  arithmetic, and redacted debug output. The independent Python model was
  checked against OpenSSL primality and Python `pow` for modular exponentiation.
  WASM rustfmt and `git diff --check` are editing/static checks only; no local
  Cargo/Rustc build or test is claimed.

## Boundaries and remaining gates

This increment does not implement RSA_PAD, RSA private-key parsing or signature
verification, DH/safe-prime validation, PFS/SRP, a complete handshake state
machine, nonce/time correlation beyond the existing codec helper, durable
session state, socket/DNS/DC integration, Lab/probe/core/FFI integration, or
live/device/release verification. Exact-head `ci-core`, `ci-android-ffi`, and
`ci-android-apk` results must be recorded before merge; results from another
head are not inherited. Live Test DC still requires `STG_TEST_DC_ONLY=1` plus
separate explicit approval.

Addendum: ADR-0040 and BAB 28.20 subsequently implement the separate bounded
RSA_PAD and pinned public-key gate. This factorization module still performs no
RSA, DH, socket, RNG, or live operation.
