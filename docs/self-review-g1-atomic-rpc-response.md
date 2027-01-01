# Self-review BAB 28.9 — atomic RPC response/session composition

**Status: implementation, deterministic tests, ADR-0126, and this review were written before CI. Source head `c46c3549cd8846d7bce4c4780df3d41a7baacbd7` has exact-head GitHub Actions SUCCESS for core, Android FFI, and Android APK; the documentation-only follow-up has no inherited CI claim. Not G1 complete, live-verified, physical-device verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.9.1 — scope and dependency review

Changed CORE inputs for this increment:

- `rust/stg-wire/src/session.rs`: private atomic snapshots, `SessionResponseError`, and `SessionOwner::receive_rpc_response` for direct `rpc_result` records, plus deterministic composition tests;
- `rust/stg-wire/src/request.rs`: crate-private tracker snapshot helper for the transaction;
- `rust/stg-wire/src/response.rs`: crate-private registry snapshot helper for the transaction;
- `docs/adr/0126-atomic-rpc-response-session.md`, this review, and `docs/core-progress.md`: decisions and honest status;
- `docs/adr/0125-rpc-response-correlation.md` and `docs/self-review-g1-rpc-response.md`: historical-status clarification for the preceding standalone increment.

No dependency, lockfile, schema, workflow, generated registry, socket, storage, Lab/probe/core/FFI, or UI-owned source change is included. The implementation uses existing session, record, service, response, request, and TL codecs. No public `Clone` implementation was added to `SessionOwner`, `RequestTracker`, or `ResponseRegistry`; snapshots are private/crate-private transaction helpers.

No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device test, or live Test DC probe was run. WASM rustfmt is only a parser/formatter editing aid; `git diff --check` is static evidence. Native and Android evidence must come from exact-head GitHub Actions.

## BAB 28.9.2 — correctness review

- `receive_rpc_response` checks that owner, registry, and tracker session IDs match before creating snapshots. Record session/authentication metadata is still checked by the existing receive path; the method does not authenticate a record itself.
- The receive half uses `receive_service_record` with `RPC_RESULT_CONSTRUCTOR_ID`, preserving the existing incoming ACK policy, replay window, synchronized clock, and direct wrapper-body validation. It does not add `rpc_error` to outgoing constructor policies.
- The response half uses the ADR-0125 registry and tracker. Complete direct payload validation and the `Answered` transition occur only on snapshots. An RPC error remains a typed, valid answered response.
- Owner, registry, and tracker are committed only after both halves succeed. A malformed inner `rpc_error`, unknown correlation, constructor mismatch, stale retry correlation, wrong session, replay failure, or tracker failure leaves original state unchanged.
- The malformed-response test retries the same authenticated record with a valid body afterward, proving that the failed attempt did not consume its replay ID or observe the clock.
- The method is intentionally limited to a direct top-level `rpc_result`. Containers, `msg_copy`, gzip, nested application trees, and bare standalone `rpc_error` records are not silently reinterpreted. Their integration remains a separate gate.
- Snapshot helpers are not public `Clone` APIs. This avoids giving callers a general way to duplicate session/replay or pending-request state outside the atomic transaction.

## BAB 28.9.3 — security and failure review

- All snapshots are bounded by the existing owner/replay/ACK, request-tracker, and response-registry limits. No allocation is driven by an unchecked network length. Existing input and nested TL limits remain in force.
- A failed transaction has no partial commit: no replay ID, clock observation, ACK update, registry consumption, or request status change is visible on the original objects.
- The method performs no I/O, authentication, key handling, session replacement, salt update, retransmission, or storage operation. It does not weaken nested application-object or caller gates.
- `SessionResponseError` distinguishes session, response, and cross-session mismatch failures without including raw RPC error messages. Existing redaction behavior is retained.
- No secret, credential, real DC value, live endpoint, physical-device result, or release artifact is introduced.

## BAB 28.9.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, commented-out implementation, or hidden I/O was added. Test-only fixture `expect` calls are confined to `#[cfg(test)]` in `session.rs`.
- The seven pre-existing UI/docs worktree entries remain preserved separately. No `app-android/**` or other UI-owned source file is included in the CORE patch. External `main` merges are integration history, not new CORE authorship.
- No schema registry, workflow, dependency manifest, lockfile, release tag, or contract tag is changed. No merge is authorized by this review.

## BAB 28.9.5 — process and remaining gates

Code, deterministic tests, ADR-0126, this BAB 28.9 static review, and the CORE progress checkpoint were written before the consolidated remote CI batch. WASM rustfmt and `git diff --check` are not native compilation or test evidence.

The completed source head `c46c3549cd8846d7bce4c4780df3d41a7baacbd7` was dispatched through `workflow_dispatch` after the checkpoint and self-review. Read-back confirms:

- `ci-core` run `53096002793` **SUCCESS**: host fmt/clippy/tests job `164418024031`, no_std job `164418024257`, and deny/audit/dependency job `164418024312`.
- `ci-android-ffi` run `53096002974` **SUCCESS**: Android arm64-v8a API 26 job `164418025237`.
- `ci-android-apk` run `53096002895` **SUCCESS**: Android arm64-v8a APK job `164418024043`; the received watch output included `CI-EVIDENCE run=53096002895 test=success lint=success asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`.

Results from source head `4ed61f6…`, PR #57, PR #56, or any earlier head are not inherited. The documentation-only `[skip ci]` follow-up does not claim CI for its own SHA. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Physical-device, release, deterministic mock-server, constructor-by-constructor end-to-end, recursive wrapper, broader replay/ACK, and G1 completion gates remain open. Any future active-session PR merge requires a new explicit **Continue**.
