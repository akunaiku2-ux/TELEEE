# Self-review BAB 28.18 — auth-key PQ codecs and pinned RSA selection

**Status: source checkpoint; static review completed before the consolidated CI
batch. Exact-head CI evidence is tracked in the implementing PR and Status Board.
This review does not claim a local build, live verification, release, merge, G1
completion, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.18.1 — scope and ownership

Changed inputs for this increment:

- `rust/stg-wire/src/auth_key.rs`: bounded `req_pq_multi`/`resPQ` codecs,
  pinned public-key selection, and deterministic tests;
- `rust/stg-wire/src/lib.rs`: module export;
- `rust/stg-tl/src/lib.rs`: `bot-worker` constructor-ID pin test;
- `rust/stg-wire/tests/fixtures/req-pq-multi.bin`,
  `res-pq-production.bin`, and `res-pq-test.bin`: independent golden vectors;
- `docs/adr/0038-auth-key-pq-codecs.md`: decisions, provenance, and boundaries;
- `docs/self-review-g1-auth-key-pq-codecs.md`: this BAB 28 review;
- `docs/core-progress.md`: bounded checkpoint and remaining gates.

No dependency, lockfile, schema declaration, generated registry file, workflow,
credential, private key, live endpoint, or UI-owned source file is changed. ADR-0038
is in the CORE-owned `0001..0099` range and does not collide with UI ADR-0143 in
open PR #86. The seven preserved local UI/docs worktree entries remain separate
and unstaged.

## BAB 28.18.2 — compilation and API review (static)

- The module uses `core::fmt`, `alloc::vec::Vec`, existing `stg-tl` bounded
  `Reader`/`Writer`, and the existing `sha2` dependency in tests. No new crate,
  feature flag, dependency, or lockfile change is introduced.
- `ResPq` borrows `pq` and fingerprint bytes with an explicit lifetime. Its iterator
  yields copied `i64` values and has an exact size hint. No vector is allocated from
  an untrusted count.
- Public plan/result fields are private and exposed through typed getters.
  `PinnedRsaKey` contains only public static PEM data and a profile/fingerprint;
  custom `Debug` redacts the PEM. `ResPq` custom `Debug` redacts both nonces and does
  not print `pq` bytes.
- Runtime code contains no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`,
  `dbg!`, socket, RNG, or unchecked network-length allocation. Test-only `unwrap`
  calls construct fixed fixtures and are not runtime error handling.
- The module is exported beside the existing `stg-wire` modules. The `bot-worker`
  registry test is cfg-gated and uses `Result` rather than production `unwrap`.

These are static checks only. `cargo fmt`, Clippy, host tests, no-std checks, and
Android cross-builds remain GitHub Actions gates and have not been run locally.

## BAB 28.18.3 — correctness and atomicity

- The request constructor is `req_pq_multi#be7e8ef1`, not the older `req_pq` path.
  The response constructor is `resPQ#05162463`; both IDs are also checked against
  the generated pinned registry in the `bot-worker` test.
- The decoder checks the body limit and four-byte alignment before constructing a
  reader. It requires exact constructor identity, both 16-byte nonces, exactly eight
  `pq` bytes, the boxed vector constructor, a nonempty bounded count, sufficient
  remaining bytes, zero TL padding, and exact consumption.
- The fingerprint count is checked before multiplication and reading. The local
  64-entry bound is explicit and is not represented as a Telegram protocol limit.
  Negative counts, excessive counts, truncated vectors, nonzero padding, and trailing
  bytes return errors rather than partial values.
- A response is returned only after `reader.finish()` succeeds. There is no mutable
  handshake state to roll back and no partial `ResPq` is exposed on failure.
- The golden fixtures were generated independently in Python, not by the Rust
  encoder under test. Their hashes and the PEM SHA-256 values are recorded in ADR-0038
  and the test source.

## BAB 28.18.4 — security and failure review

- No credential, private key, auth key, password, login token, socket, DNS request,
  real DC, storage, or production key is used. The PEM files are the already pinned
  **public** keys from `schemas/PROVENANCE.md`.
- The Python DER/TL/SHA-1 reproduction matched both documented signed fingerprints:
  production `-3414540481677951611` and Test `-5595554452916591101`. The Rust tests
  additionally pin the exact PEM SHA-256 hashes so a key substitution cannot pass
  silently.
- Selection is profile-aware. Unknown rotation fingerprints do not cause a fallback
  to another key; the expected fingerprint must occur exactly once. Duplicate and
  opposite-profile pinned fingerprints fail closed.
- Nonce correlation is not inferred from successful decoding. The caller must check
  `matches_request_nonce` and the handshake state before using `pq` or selecting a
  key for an outgoing request.
- Factorization is delegated to the separate `pq` module documented in ADR-0039;
  RSA_PAD, DH, safe-prime checks, PFS/SRP, retry/timeout state, and live network
  behavior remain outside this codec module. No such completion claim is made.

## BAB 28.18.5 — hygiene and process

- `git diff --check`, source/delimiter review, fixture hashes, and the independent
  Python fingerprint reproduction are editing/static checks only.
- Initial exact-head run `53209775577` exposed three test-only `E0716` temporary
  buffer borrows and rustfmt differences. The repair binds each generated response
  buffer before decoding and applies the reported formatter diff; production codec
  logic is unchanged. Run `53210282376` then exposed two incorrect test expectations:
  selecting the opposite pinned profile correctly returns `ProfileMismatch`, not
  `UnknownFingerprint`. Those assertions and the remaining formatter diff were
  corrected on the following head. Final CI results are tracked separately.
- Commit staging will be explicit and limited to the CORE/docs paths listed above;
  protected UI/docs entries will not be staged or committed.
- The increment has no new dependency or advisory exception and does not weaken a
  lint, test, or security gate.
- Exact-head core/FFI/APK CI must be reviewed before merge. Results from earlier
  heads are not inherited. Any live Test DC requires `STG_TEST_DC_ONLY=1` plus
  separate explicit approval.

Addendum: ADR-0039 and BAB 28.19 subsequently complete the bounded Pollard-rho/Brent
factorization and factor-validation gate, including big-endian decoding and
independent official/large vectors. The remaining gates are RSA_PAD and RSA key
parsing, DH/safe-prime validation, complete handshake state and nonce/time checks,
PFS/SRP, durable session state, socket/DC/DNS integration, Lab/probe/core/FFI
integration, and independently approved live/device/release verification.

Addendum: ADR-0040 and BAB 28.20 subsequently cover pinned public-key parsing,
fingerprint verification, and exact bounded RSA_PAD. DH/safe-prime, PFS/SRP,
complete handshake/transport integration, and live/device/release gates remain
open.
