# ADR 0126 — Atomic RPC response/session composition

Status: G1 bounded source checkpoint. Source head `c46c3549cd8846d7bce4c4780df3d41a7baacbd7` has exact-head GitHub Actions SUCCESS for core, Android FFI, and Android APK (run IDs below). Implementation, deterministic tests, this ADR, and BAB 28.9 were written before CI. The earlier standalone response head `4ed61f6…` is historical and is not inherited. A documentation-only follow-up uses `[skip ci]` and does not claim CI for its own SHA.

## Context

ADR-0125 added a bounded response registry and request-tracker correlation, but it was not called by `SessionOwner`. A caller could validate a record and decode a response in separate steps, allowing replay/ACK state or request state to change partially when the response payload is malformed. ADR-0125 also deliberately left recursive wrapper dispatch open.

## Decision

Add `SessionOwner::receive_rpc_response` for one complete, direct top-level `rpc_result` record:

- The owner, `ResponseRegistry`, and `RequestTracker` must have the same nonzero session ID. A mismatch fails before any state change.
- The method uses private snapshot helpers, not a public `Clone` implementation. This preserves the session owner's replay/monotonicity boundary and avoids exposing a way to duplicate pending-request state.
- The receive half runs `receive_service_record` with `RPC_RESULT_CONSTRUCTOR_ID` on the owner snapshot. This applies the existing record metadata, incoming ACK policy, replay, clock, and wrapper-body checks.
- The response half runs `ResponseRegistry::decode` on the registry/tracker snapshots. Complete payload validation and the tracker `Answered` transition happen only on those snapshots.
- Only after both halves succeed are the owner, registry, and tracker committed. Any receive, correlation, constructor, decode, or tracker error leaves all original state unchanged.
- A malformed response therefore does not consume its replay ID or observe the clock. The same authenticated record can be retried with a valid body after the caller fixes the input.

The composition accepts a direct `rpc_result` result handled by `ResponseRegistry`; it does not recursively dispatch containers, `msg_copy`, gzip, or nested application trees. A bare `rpc_error` still requires the explicit `decode_body` correlation contract and is not accepted as a standalone service record by this method. No socket, authentication, storage, session replacement, or automatic retry is added.

## Verification boundary

Deterministic tests cover a successful RPC error response committing the owner replay/ACK state, registry consumption, and tracker `Answered` state together; malformed inner RPC error bytes leaving owner clock/replay/ACK, registry, and tracker unchanged; and successful retry of the same record afterward. Existing response tests continue to cover registration bounds, stale retry correlations, constructor gates, and capacity. WASM rustfmt and `git diff --check` are static/editing checks only. No local native Rust build, Clippy, tests, Android cross-build, live Test DC, physical-device verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is made by this ADR. Required exact-head CI must be run and recorded separately.

## Exact-head evidence

For source head `c46c3549cd8846d7bce4c4780df3d41a7baacbd7`, read-back confirms `completed`/`success` for all three `workflow_dispatch` runs:

- `ci-core` run `53096002793`: host fmt/clippy/tests job `164418024031`, no_std job `164418024257`, and deny/audit/dependency job `164418024312` succeeded.
- `ci-android-ffi` run `53096002974`: Android arm64-v8a API 26 job `164418025237` succeeded.
- `ci-android-apk` run `53096002895`: Android arm64-v8a APK job `164418024043` succeeded. The received watch output included `CI-EVIDENCE run=53096002895 test=success lint=success asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`.

The subsequent documentation-only `[skip ci]` commit has no inherited CI result. Live Test DC, physical-device verification, release, merge, and G1 completion remain separate gates.

## Remaining gates

Recursive response/wrapper integration, constructor-by-constructor end-to-end coverage, broader replay/ACK integration, durable production storage/key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server coverage, and independently approved live/device/release gates remain open. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Any future PR merge requires explicit **Continue**.
