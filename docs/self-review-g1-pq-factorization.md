# Self-review BAB 28.19 — bounded Pollard-rho/Brent pq factorization

**Status: source checkpoint; static review completed before the consolidated CI
batch. Exact-head CI evidence is tracked in the implementing PR and Status Board.
This review does not claim a local Rust build, live verification, release, merge,
G1 completion, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.19.1 — scope and ownership

Changed inputs for this increment:

- `rust/stg-wire/src/pq.rs`: bounded Brent factorization, deterministic seed
  fallback, full-range modular arithmetic, semiprime validation, tests, redaction,
  and zeroization;
- `rust/stg-wire/src/auth_key.rs`: big-endian `pq_u64` and factorization helpers;
- `rust/stg-wire/src/lib.rs`: export of `pq`;
- `rust/stg-wire/tests/fixtures/res-pq-official.bin`: independent official response
  vector;
- `docs/adr/0039-pq-factorization.md`: decisions, limits, provenance, and boundaries;
- `docs/self-review-g1-pq-factorization.md`: this BAB 28 review;
- `docs/adr/0038-auth-key-pq-codecs.md` and
  `docs/self-review-g1-auth-key-pq-codecs.md`: addenda reconciling the earlier
  codec-only checkpoint;
- `docs/core-progress.md`: bounded checkpoint and remaining gates.

No dependency, lockfile, schema declaration, generated registry file, workflow,
credential, private key, socket, live endpoint, or UI-owned source file is changed.
`zeroize` was already a direct `stg-wire` dependency. ADR-0039 is in the CORE-owned
`0001..0099` range and does not collide with UI ADR-0143. The seven preserved local
UI/docs worktree entries remain separate and unstaged.

## BAB 28.19.2 — compilation and API review (static)

- The new module uses `core::fmt` and the existing `zeroize` dependency. It uses no
  allocation, unsafe code, platform API, RNG, socket, or new feature flag. The crate
  remains `no_std + alloc`; the module itself needs no allocator.
- `FactorizationLimits` owns two bounded integers and has typed getters. `PqFactors`
  owns its values, has private fields, typed getters, redacted `Debug`, and zeroizing
  `Drop`. It deliberately does not implement `Clone` or `Copy`; getter copies remain
  the caller's responsibility to dispose of.
- `PqError` is a typed, copyable error with no raw modulus or factor payload. Public
  factorization functions return `Result` rather than panicking on invalid input.
- `ResPq::pq_u64` copies the already validated eight-byte slice into a fixed array;
  it cannot fail or allocate. The two factorization helpers delegate to `crate::pq`
  without changing codec state.
- Runtime code contains no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`,
  or `dbg!`. Test-only `unwrap` calls construct fixed vectors and are not runtime
  error handling.

These are static checks only. `cargo fmt`, Clippy, host tests, no-std checks, and
Android cross-builds remain GitHub Actions gates and have not been run locally.

## BAB 28.19.3 — correctness and atomicity

- The official TL byte order is big-endian for `pq`, `p`, and `q`; nonces and TL
  integer fields retain their existing little-endian handling. The independent
  64-byte fixture decodes to `0x17ed48941a08f981`, not a reversed integer.
- The polynomial evaluates `value^2 + c` in `u128`. For all operands below a
  `u64` modulus, the intermediate is below `2^128`; modular multiplication and
  the final `p*q` check use the same safe domain. No signed cast or truncation is
  used to make the arithmetic appear to fit.
- Brent uses a 128-element product batch, doubling radius capped by the iteration
  budget, and the `ys` fallback when a batch gcd equals the modulus. Every polynomial
  evaluation increments the same counter and is rejected when the cap is reached.
  The radius uses saturating multiplication before the cap, so it cannot wrap.
- Seed derivation uses wrapping SplitMix64-style operations and explicit attempt
  numbers. The default seed is zero; an explicit seed is available for reproducible
  or caller-injected input. The fallback test independently establishes that the
  first seed can exhaust 16,384 evaluations while the second succeeds.
- The initial modulus is checked for primality. A successful factor is checked to
  divide the modulus exactly, sorted into `p < q`, checked for distinctness and the
  exact `u128` product, and both factors are checked for primality. Prime, square,
  and multi-prime inputs therefore cannot be returned as valid `PqFactors`.
- The fixed small-divisor pass and Miller-Rabin validation are separately bounded
  work; the iteration counter specifically measures Brent polynomial evaluations.
  No result is exposed until every invariant succeeds.

## BAB 28.19.4 — security and failure review

- No credential, auth key, private key, password, login token, socket, DNS request,
  real DC, storage, or production key is used. The fixture contains public test
  nonces and an already pinned public RSA fingerprint only.
- The deterministic Miller-Rabin bases are for unsigned 64-bit factor validation;
  they are not represented as the later DH safe-prime 40-round random policy. No
  safe-prime, DH generator, PFS, SRP, RSA_PAD, or live handshake claim is made.
- The seed schedule is deterministic and is not a CSPRNG. A production caller may
  supply a CSPRNG seed explicitly, but this module does not generate or claim one.
- `PqFactors::Debug` redacts `pq`, `p`, and `q`; errors contain no factor values.
  Stored values are zeroized on drop. Getters return copied integers, so callers
  must zeroize any copies they retain; this limitation is documented rather than
  hidden.
- Invalid limits, invalid modulus, non-semiprime input, invalid factorization,
  iteration exhaustion, and seed exhaustion fail closed. No socket retry, ambient
  randomness, allocation failure path, or partial handshake state is introduced.

## BAB 28.19.5 — hygiene and process

- WASM rustfmt was used only as an editing aid; `git diff --check`, source review,
  fixture hash/independent decoding, OpenSSL primality checks, and the independent
  Python arithmetic model are static checks, not Rust test evidence.
- The official fixture was generated by a separate Python TL encoder. The encoder
  first reproduced the existing production fixture byte-for-byte, then wrote the
  official vector; a separate decoder verified all fields and exact consumption.
- The large vector's factors were independently identified as prime by OpenSSL.
  The Python model also compared modular exponentiation with Python `pow` and
  primality with OpenSSL. These checks do not replace exact-head Rust CI.
- Session Git metadata was reinitialized during continuation. The current branch
  and index were restored to `f3b33dd5caf7d368d108a8120a30b4f71ae07cd8` with a
  guarded ref/index operation that did not rewrite worktree files. Protected file
  hashes were verified before and after recovery; only intended CORE paths will be
  staged.
- Commit staging will be explicit and limited to the paths listed above; protected
  UI/docs entries will not be staged or committed.
- The increment has no new dependency or advisory exception and does not weaken a
  lint, test, or security gate.
- Exact-head core/FFI/APK CI must be reviewed before merge. Results from earlier
  heads are not inherited. Any live Test DC requires `STG_TEST_DC_ONLY=1` plus
  separate explicit approval.

Remaining gates: RSA_PAD and RSA key parsing, DH/safe-prime validation, complete
handshake state and nonce/time checks, PFS/SRP, durable session state,
socket/DC/DNS integration, Lab/probe/core/FFI integration, and independently
approved live/device/release verification.

Addendum: ADR-0040 and BAB 28.20 subsequently cover the separate RSA_PAD and
pinned public-key gate. RSA private-key operations, DH/safe-prime validation,
PFS/SRP, complete handshake/transport integration, and live/device/release
verification remain open.
