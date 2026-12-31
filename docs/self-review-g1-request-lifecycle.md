# Self-review BAB 28.7 — request lifecycle and bounded retry (non-live)

**Status: implementation and deterministic tests written; code head `c57fa92164708732b86891aa25e9dcbe65075251` has exact-head remote CI SUCCESS. Final documentation-head evidence is tracked separately in PR #41. Not G1 complete, live-verified, physical-device verified, released, or `core-wave1-ready`.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.
This review covers `rust/stg-wire/src/request.rs`, its export in `lib.rs`, deterministic
unit tests, ADR-0034, and the related CORE progress/specification notes.

## BAB 28.7.1 — scope and dependency review

Changed CORE inputs:

- `rust/stg-wire/src/request.rs`: new no_std/alloc request metadata tracker, lifecycle
  transitions, idempotency classification, random_id retention, and single-use retry
  authorization.
- `rust/stg-wire/src/lib.rs`: exports the new module.
- `docs/adr/0034-request-lifecycle-retry.md`, this review, `docs/core-progress.md`, and
  `docs/mtproto-spec-notes.md`: decisions and honest status.

No dependency or lockfile change is needed. The implementation uses `core::fmt`,
`alloc::vec::Vec`, and the existing `record::RandomSource` adapter. No socket, DNS,
async runtime, Android cfg, auth-key, PFS/SRP, SessionStore, Lab, probe, core/FFI login,
or live-probe code is added. No UI-owned path is included in the CORE patch.

No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device
test, or live Test DC probe was run. WASM rustfmt was used only as a parser/formatter
editing aid; `git diff --check` is static evidence. Remote exact-head CI is required
before any CI PASSED claim for the relevant SHA.

## BAB 28.7.2 — correctness review

- Every request starts in `Queued` and has an explicit path through `Sent`, `Acked`,
  `Answered`, `Cancelled`, or `Failed`. Invalid transitions fail instead of silently
  skipping a lifecycle state.
- Non-idempotent requests require a random_id at enqueue time. The known
  `SendMessage`, `SendMedia`, and `ForwardMessages` operations have explicit
  `NonIdempotent(WriteOperation)` variants. The injected-RNG constructor stores all
  eight bytes before returning, and `mark_sent` verifies that the caller supplies the
  same retained random_id (or `None` for an idempotent request).
- Initial sends record one attempt. A retry from `Sent` or `Acked` requires the
  single-use authorization and a strictly newer, positively aligned client msg_id in
  the same session. The existing session owner remains responsible for
  constructor-specific seq_no allocation and global ID monotonicity; this tracker does
  not guess parity or impose global receipt monotonicity.
- `authorize_retry` returns `ReconcileRandomId` for an unreconciled non-idempotent
  request. The caller must confirm the observed random_id and an explicit `Found` or
  `NotFound` outcome. `Found` forbids blind retransmission; `NotFound` permits a later
  authorization. New evidence may tighten `NotFound` to `Found` and revoke a pending
  authorization; `Found` cannot be weakened to `NotFound`. A successful retry clears
  the old outcome, so every new attempt needs fresh reconciliation. Idempotent requests
  do not require that extra step.
- Only one retry authorization can be pending. A successful retry consumes it;
  invalid headers do not consume it. A changed reconciliation outcome invalidates a
  pending authorization, and ACK, answer, cancellation, and failure transitions clear it so a terminal request
  cannot be retried accidentally.
- The attempt budget is checked before both authorization and send recording. Exhaustion
  returns `RetryLimitExceeded`; it does not loop or automatically mark a request failed.
- The tracker is deliberately session-scoped. It does not migrate pending requests when
  `SessionOwner` replaces a session. The caller must reconcile old requests and
  re-enqueue them in the new session, preserving random_id where required. `requests`
  and `pending_requests` expose a bounded view for disconnect review. `purge_terminal`
  is explicit, terminal-only capacity management; it never performs a retry or automatic
  ID reuse, and the caller owns uniqueness after an explicit purge.

## BAB 28.7.3 — security and failure review

- The module performs no I/O and stores no request body, password, auth key, or server
  response. `mark_sent` is a record of an action already performed by the caller, not a
  send primitive. `authorize_retry` is an authorization, not a retransmission.
- `Debug` redacts random_id. The explicit getter is intentional so the caller can use
  the stable identifier for reconciliation; callers must avoid logging it indiscriminately.
- Duplicate request IDs and random IDs fail closed for retained records, including
  terminal records, to prevent accidental reuse within one tracker. Capacity is bounded
  at 1,024 records. Only an explicit terminal purge releases capacity; active records
  cannot be purged and ID uniqueness after purge remains the caller's responsibility.
- Invalid session, message ID, seq_no, status, and authorization inputs return typed
  errors. RNG failure does not enqueue a record. External RNG consumption on a later
  duplicate-random-ID error is documented and does not mutate tracker state.
- `confirm_random_id_reconciliation` requires the observed random_id to match and is a
  trusted caller assertion after a lookup, not proof that a network lookup happened.
  `Found` and `NotFound` are deliberately different; neither is silently converted into
  a send. This increment does not claim server reconciliation, exactly-once delivery, or
  end-to-end retry safety.
- No secret, credential, real DC value, live endpoint, socket disconnect, salt update,
  session reset, or automatic resend is introduced.

## BAB 28.7.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, commented-out
  implementation, or hidden I/O was added. Tests use typed results and assertions.
- The seven pre-existing UI/docs worktree entries remain preserved separately. No
  `app-android/**` or other UI-owned file is included in this CORE patch, and no staged
  UI change is represented as CORE work.
- No schema registry, workflow, dependency manifest, lockfile, release tag, or contract
  tag is changed. No merge is authorized by this review.

## BAB 28.7.5 — process and remaining gates

Code, deterministic tests, ADR-0034, this BAB 28.7 static review, and progress/spec notes
were written before the consolidated remote CI batch. The final source was parsed and
formatted with WASM rustfmt and checked with `git diff --check`; these are not Rust
compilation or test evidence.

Code head `c57fa92164708732b86891aa25e9dcbe65075251` has exact-head remote SUCCESS:
`ci-core` run `53017568000` (host `164162443058`, supply-chain `164162442828`, no_std
`164162443072`), `ci-android-ffi` run `53017567979` (job `164162442230`), and
`ci-android-apk` run `53017567938` (job `164162443524`, with the `CI-EVIDENCE` caveat).
The final documentation-only head requires separate verification; its results are recorded
in PR #41/Status Board and are not inherited from the code head. Live Test DC still
requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Physical-device, release,
G1 completion, server reconciliation, transport migration, end-to-end mock testing, and
`core-wave1-ready` remain unestablished. Any future active-session PR merge requires a
new explicit **Continue**.
