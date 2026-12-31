# Self-review BAB 28.8 — bounded disconnect reconciliation planner (non-live)

**Status: planner, deterministic tests, ADR-0035, and this static review written. Source head `73e1fc9942255eed797685accaf424d743e9f3ef` has exact-head remote CI SUCCESS; final documentation-head evidence is tracked separately in PR #44. Not G1 complete, live-verified, physical-device verified, released, merged, or `core-wave1-ready`.**

Date: 2026-12-29 UTC (session context; the ADR-0034 date audit remains open). Branch: `arena/1214e927-teleee`.
This review covers `rust/stg-wire/src/reconcile.rs`, its export in `rust/stg-wire/src/lib.rs`, deterministic unit tests, ADR-0035, and related CORE progress/specification notes. The existing `request.rs` implementation is reused and is not rewritten here.

## BAB 28.8.1 — scope and dependency review (BAB 28.1)

Changed CORE inputs at this checkpoint:

- `rust/stg-wire/src/reconcile.rs`: new no_std/alloc read-only disconnect planner, bounded action plan, redaction, and deterministic tests.
- `rust/stg-wire/src/lib.rs`: registers the public `reconcile` module in sorted module order.
- `docs/adr/0035-disconnect-reconciliation-planner.md`, this review, `docs/core-progress.md`, and `docs/mtproto-spec-notes.md`: decisions and honest status.

No dependency or lockfile change is needed. The implementation uses `core::fmt`, `alloc::vec::Vec`, and public types/methods from the existing `request` module. No socket, DNS, async runtime, Android cfg, auth-key, PFS/SRP, SessionStore, Lab, probe, core/FFI login, or live-probe code is added. No UI-owned path is included in the CORE patch.

Static source checks performed before commit: WASM rustfmt parsed/formatted `reconcile.rs` and checked the `lib.rs` module ordering; `git diff --check` is also a static check. These are not Rust compilation or test evidence. No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device test, or live Test DC probe was run. Remote exact-head CI is required before any CI PASSED claim for the relevant SHA.

## BAB 28.8.2 — correctness review (BAB 28.2)

- `plan_disconnect` borrows `&RequestTracker` and never mutates it. A nonzero session ID must match the tracker; a positive `max_actions` bounds both allocation and emitted actions. The plan retains insertion order and reports `pending_len`, `remaining_pending`, and `truncated` so a partial review cannot be mistaken for a complete one.
- `Queued` produces `SendInitial`. The initial action retains a non-idempotent `random_id`; it does not generate a new ID or send a packet.
- For `Sent`/`Acked` idempotent requests with attempts remaining, the plan produces `ResendRequired`. Exhaustion produces `RetryExhausted`. The plan does not call `authorize_retry`; a test verifies that a subsequent send still requires authorization.
- For `Sent`/`Acked` non-idempotent requests, `reconciliation=None` produces `ReconcileRandomId` **before** the attempt-budget decision. This is deliberate fail-closed ordering: an unreconciled write is looked up even when no retry remains.
- `RandomIdReconciliation::Found` produces `HoldForAnswer`, never a resend. `NotFound` produces `ResendRequired` with the same retained `random_id` only while attempts remain; otherwise it produces `RetryExhausted`. Tests cover both outcomes and the exhausted-but-unreconciled case.
- `Acked` follows the same explicit policy as `Sent`; `Answered`, `Cancelled`, and `Failed` are terminal and omitted. `WriteOperation::Other` remains non-idempotent and requires reconciliation rather than being treated as idempotent.
- A retry action is only a plan. The caller must still obtain fresh headers from `SessionOwner`, call `authorize_retry`, perform the send, and record it with `mark_sent`. The planner does not allocate `msg_id`/`seq_no`, impose global receipt monotonicity, reset/migrate a session, or automatically retransmit.
- Invalid internal record shapes and invalid planner configuration return typed errors instead of producing a partial action. `try_reserve` maps allocation failure to `AllocationFailed`; `remaining_pending` uses saturating subtraction. Tracker capacity and attempt budgets remain bounded.
- Deterministic tests written beside the module cover initial sends, idempotent plan-without-authorization, stable random-ID reuse, `Found`/`NotFound`, exhausted unreconciled writes, `Acked`, `Other`, terminal omission, session/bound validation, truncation, and debug redaction. They have been written but not executed locally; remote CI must execute them.

## BAB 28.8.3 — security and failure review (BAB 28.3)

- The module performs no I/O and stores no request body, password, auth key, or server response. `mark_sent`, `authorize_retry`, and server lookup remain caller/session-owner responsibilities outside this module.
- `Debug` for every action redacts `random_id`; the plan derives `Debug` through those actions. The explicit getter is intentional for reconciliation and must not be treated as permission to log the value indiscriminately.
- Unreconciled non-idempotent writes fail closed even at budget exhaustion. `Found` cannot be converted into a blind resend by the planner. The tracker's existing rule that `Found` cannot be weakened to `NotFound` remains intact.
- No secret, credential, real DC value, live endpoint, socket disconnect, salt update, session reset, or automatic resend is introduced. No new external input is accepted beyond the tracker metadata, session ID, and bounded action count.
- The planner is not a server lookup, exactly-once proof, durable recovery mechanism, or end-to-end retry safety claim. Ambiguous error semantics and the other previously noted audit items remain open rather than being silently resolved.

## BAB 28.8.4 — cleanliness and ownership review (BAB 28.4)

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, commented-out implementation, or hidden I/O was added in the new module. Tests use typed results and assertions.
- No dependency, schema registry, workflow, release tag, or contract tag is changed. No third-party Telegram client wrapper is introduced.
- The seven pre-existing UI/docs worktree entries remain unstaged and separate. No `app-android/**` or other UI-owned file is included in this CORE patch. PR #43 on the separate UI branch is not touched.
- No merge, tag, release, G1-completion, or `core-wave1-ready` claim is authorized by this review.

## BAB 28.8.5 — process and remaining gates (BAB 28.5)

Code, deterministic tests, ADR-0035, this BAB 28.8 static review, and progress/spec notes were written before the first remote CI batch for this increment. Checkpoint commits use `[skip ci]`; CI is triggered explicitly afterward. The number and IDs of runs must be recorded from the actual remote API after each batch; no result is inherited across SHA values.

Source head `73e1fc9942255eed797685accaf424d743e9f3ef` has exact-head remote SUCCESS: `ci-core` run `53025070448` (host `164187427825`, no_std `164187427418`, deny/audit `164187427960`), `ci-android-ffi` run `53025070470` (job `164187428164`), and `ci-android-apk` run `53025070415` (job `164187426222`, with the `CI-EVIDENCE` annotation and existing UI/Node.js warning caveats). The final documentation-only head requires separate verification; its results are recorded in PR #44/Status Board #2 and are not inherited from the source head.

Live Test DC still requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Physical-device, release, server reconciliation, transport migration, end-to-end mock testing, and `core-wave1-ready` remain unestablished. Any future active-session PR merge requires a new explicit **Continue**.

Open audit items carried forward without closure: ADR-0034 date/static-review consistency, same-outcome reconciliation handling, operation mapping/`Other`, `SessionOwner` `seq_no` boundaries, durable pending-request/body storage boundaries, and ambiguous errors.
