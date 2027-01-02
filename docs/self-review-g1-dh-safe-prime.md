# Self-review BAB 28.21 — bounded DH safe-prime and public-value validation

**Status: source checkpoint; static review and independent modeling completed
before the consolidated CI batch. Exact-head CI evidence is tracked in the
implementing PR and Status Board #2. This review does not claim a local build,
live verification, release, merge, overall G1 completion, or
`core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.21.1 — scope and ownership

Changed inputs for this increment:

- `rust/stg-wire/src/dh.rs`: fixed-limb DH parameter, safe-prime, generator,
  public-range, RNG, and bounded-cache implementation with deterministic tests;
- `rust/stg-wire/src/lib.rs`: `dh` module export;
- `rust/stg-wire/tests/fixtures/dh-official.bin`: independent gotd public
  `p || g_a || g_b` vector;
- `docs/adr/0147-dh-safe-prime.md` and this BAB 28 review;
- `docs/core-progress.md` plus the ADR-0040/RSA_PAD addendum linking the next
  gate.

No dependency, lockfile, schema declaration, generated registry, workflow,
credential, private key, live endpoint, FFI/UDL, socket, RNG implementation,
or UI-owned source file is changed. The seven preserved local UI/docs
worktree entries remain separate and unstaged.

## BAB 28.21.2 — compilation and API review (static)

- The module uses only `core`, `alloc`, existing `zeroize`, and the existing
  `record::RandomSource` adapter. No new crate, feature, dependency, or
  lockfile change is introduced.
- `DhParams` is only an unvalidated input shape. `ValidatedDhParams` has
  private fields and is returned only after both safe-prime checks; cache hit
  construction is confined to the cache module. Public-value checks require
  that token rather than accepting an arbitrary modulus.
- Runtime code contains no socket, OS RNG, private exponent, DH
  exponentiation, `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, or
  unchecked allocation from an attacker-controlled count. Test-only `unwrap`
  and hex decoding are confined to `#[cfg(test)]`.
- All big integers have fixed 32-limb storage. PEM/DER-style variable-length
  allocation is not involved. Public values are bounded to 256 bytes; cache
  entries are bounded to eight and use `try_reserve`.
- Fixed-limb indexing is deliberate for arithmetic. Targeted Clippy allows are
  limited to those arithmetic routines; no lint, test, or security gate is
  globally disabled.

These are static checks only. `cargo fmt`, Clippy, host tests, no-std checks,
and Android cross-builds remain GitHub Actions gates and have not been run
locally.

## BAB 28.21.3 — correctness and atomicity

- Montgomery setup computes `R mod n` and `R^2 mod n` before using REDC. The
  full product and reduction retain an extra high limb, check zero low limbs,
  and perform the final conditional subtraction with checked high-carry
  handling. Independent Python modeling covered moduli from 3 through 2048
  bits and full-width exponentiation against Python `pow`.
- The four-bit window uses 16 precomputed powers. Full-size exponents traverse
  exactly 512 nibbles; shorter public exponents traverse only their significant
  nibbles. No secret exponent is exposed or claimed constant-time.
- Miller–Rabin decomposes `n - 1 = 2^s d`, samples bases in `[2, n - 2]`, and
  handles the initial `1`/`n - 1` cases plus all `s - 1` squarings. Both `p`
  and `(p - 1) / 2` must pass the configured minimum of 40 rounds. Small
  primes may return through the exact trial-division equality shortcut; full
  DH values cannot take that shortcut.
- Random bytes are masked to the modulus bit length and rejection-sampled into
  `[2, n - 2]`, avoiding modulo bias. RNG errors and exhausted sampling never
  fall back to a deterministic or zero base.
- Generator residue rules and strict public ranges are pure read-only checks.
  A failed pair validation does not mutate the validated token, cache, RNG
  state beyond the requested sampling, or any session state.
- Cache keys compare the entire 256-byte `p` and complete `g`, not a prefix.
  Cache hits require sufficient stored rounds. Failed validation does not
  insert an entry; a full cache simply declines additional retention. Tests
  cover eight-entry capacity, no eviction for a ninth pair, round upgrades,
  and rejection of an insufficient-round cache hit when RNG fails.
- The fixture combines the official `g=3` modulus/eligibility vector with
  `g_a || g_b` from gotd's `TestGAB` example (`g=2`). Those public bytes are
  used only for strict range checks; they are not represented as a `g=3`
  DH key-exchange vector. Public-value parsing normalizes left zero padding
  while enforcing the strict numeric interval.

## BAB 28.21.4 — security and failure review

- No credential, private key, auth key, password, login token, socket, DNS
  request, real DC, storage, or private DH exponent is used. The fixture contains
  only public DH values from gotd's documentation example.
- SHA-1/SHA-256 are not substituted for the required primality work. Miller–
  Rabin uses the existing fixed-limb arithmetic and injected randomness; the
  module does not claim that a deterministic test adapter is CSPRNG.
- Secret-exponent timing risk is not implemented or assessed. This increment
  deliberately stops before DH shared-secret generation and documents that
  separate gate rather than implying BAB 8.3 is complete end to end.
- CPU-heavy validation is bounded but must be dispatched by the caller off
  async workers, as required by the master prompt. Cache storage is volatile
  and is not a durable reconnect store.
- Invalid shapes, composite values, bad generator residues, malformed or
  out-of-range public values, RNG failures, base exhaustion, invalid limits,
  allocation failure, and arithmetic invariant failures all return typed
  errors without a validated token.

## BAB 28.21.5 — hygiene and process

- `git diff --check`, rustfmt WASM parsing/formatting, source/delimiter review,
  fixture length/hash checks, and independent Python models are editing/static
  checks only.
- The first independent MR model compared normal-domain values with
  Montgomery-domain values and falsely rejected small primes. The model was
  corrected to compare in one domain; it then passed small safe primes,
  composites, and official 40-round `p`/`(p-1)/2` checks. A test expectation
  that incorrectly treated 13 as composite was also corrected: 13 is prime,
  but not a safe prime because its cofactor is 6.
- An initial Montgomery model assertion was too strict about the iterator
  position after the last limb; it was corrected without changing arithmetic.
  Full-width exponentiation then matched Python `pow`.
- CI repair corrected two test-oracle mistakes without weakening the algorithm:
  `5 * 7 mod 23 = 12`, and Fermat requires `2^(p-1) mod p = 1` (whereas
  `2^(p-2) mod p` is the inverse of two for odd `p`). The latter was confirmed
  independently against Python `pow` before the final test correction.
- Commit staging will be explicit and limited to the CORE/docs/fixture paths
  listed above; protected UI/docs entries will not be staged or committed.
- Exact-head core/FFI/APK CI must be reviewed before merge. Results from earlier
  heads are not inherited. Any live Test DC requires `STG_TEST_DC_ONLY=1` plus
  separate explicit approval.

Remaining gates: `server_DH_params_ok` and complete handshake state, secret-
exponent timing review, DH shared-secret/auth-key derivation, PFS/SRP,
durable cache/session storage, socket/DC/DNS integration, Lab/probe/core/FFI
integration, and independently approved live/device/release verification.
