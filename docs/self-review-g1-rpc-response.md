# Self-review BAB 28.8 — bounded RPC response correlation

**Status: historical standalone response checkpoint. Implementation, deterministic tests, ADR-0127, and this review were written before CI. Source head `4ed61f6a977b03056edfed40b0b35089e4e683d3` has exact-head GitHub Actions SUCCESS for core, Android FFI, and Android APK; ADR-0126 subsequently changed the integration scope and requires a new exact-head result. Not G1 complete, live-verified, physical-device verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.8.1 — scope and dependency review

Changed CORE inputs for this increment:

- `rust/stg-wire/src/response.rs`: new bounded response registry, request correlation, explicit decoder selection, validated `Answered` tracker transition, borrowed response values, and deterministic tests;
- `rust/stg-wire/src/lib.rs`: exports `response`;
- `docs/adr/0127-rpc-response-correlation.md`, this review, and `docs/core-progress.md`: decisions and honest status.

The implementation uses `core::fmt`, `alloc::vec::Vec`, the existing TL/MTProto codecs, `RequestTracker`, `decode_application_object`, and `decode_rpc_error`. No dependency, lockfile, schema, workflow, generated registry, socket, storage, Lab/probe/core/FFI, or UI-owned source change is included. ADR-0123 and ADR-0124 are external `main` history and are not edited by this increment.

No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device test, or live Test DC probe was run. WASM rustfmt is only a parser/formatter editing aid; `git diff --check` is static evidence. Native and Android evidence must come from exact-head GitHub Actions.

## BAB 28.8.2 — correctness review

- `ResponseRegistry` is session-scoped and bounded to 1,024 registrations. Registration requires the matching tracker session and a record already in `Sent` or `Acked`; queued, terminal, unknown, and wrong-session requests fail closed. Tests also pin oversized input, terminal-request rejection, and capacity with stale registry records.
- A registration stores both the stable tracker request ID and the client wire `req_msg_id`. Duplicate request IDs or wire IDs are rejected. The wire ID must be positive, 4-byte aligned, and match the existing request-tracker header contract.
- Complete `rpc_result` input is decoded with the existing bounded MTProto codec and correlated by its positive `req_msg_id`. `decode_body` is limited to callers that already have a delimited result and explicitly supply the request ID; a bare `rpc_error` never obtains an implicit correlation.
- `ResponseDecoder::RpcError` requires the `rpc_error` constructor and uses ADR-0122's exact field/padding/consumption checks. `ResponseDecoder::ApplicationObject` calls the unchanged `decode_application_object` gate, so unknown constructors and function constructors remain rejected rather than being made permissive.
- The application-response path rejects known service constructors before dynamic Object decoding, including `rpc_error`, the bare `future_salt` element, manual message wrappers, and constructors in `CONSTRUCTOR_POLICIES`. This prevents service objects from being silently promoted to application dispatch. Nested application values retain the existing gate's semantics; this increment does not claim a new recursive constructor policy.
- Decoding takes the mutable tracker explicitly. After complete payload validation, successful decoding marks the matching request `Answered` and removes the registration. A second response returns `UnknownResponse`, and the request can no longer be registered while it remains terminal. Unknown, mismatched, truncated, trailing, oversized, stale, wrong-session, and malformed responses return before either mutation. An `rpc_error` is a valid answered RPC response; its typed error is returned to the caller rather than silently converted into a transport failure.
- `RpcResponse` retains session, tracker request ID, and wire request msg ID. Borrowed `RpcError`/`TlValue` values cannot outlive the input body. `Debug` output redacts the RPC error message and does not print application fields.
- The caller remains responsible for handling the returned response and for explicit cancellation/failure or retry orchestration. `unregister` is explicit and does not mutate tracker state. After a retry changes the tracked `msg_id`, the caller must unregister and register the new correlation; old responses fail with `RequestMsgIdMismatch`. This is not an exactly-once delivery claim or an automatic retry mechanism.

## BAB 28.8.3 — security and failure review

- Registration capacity is checked before allocation and uses `try_reserve`; no allocation size is derived from an incoming vector count or response length. Input is capped by the existing 1 MiB MTProto body limit, and nested TL depth remains bounded by the existing decoder.
- Unknown request IDs, unknown response correlations, duplicate registrations, wrong sessions, invalid request IDs, stale retry correlations, wrong constructors, and known service constructors all fail closed. Errors do not include the raw RPC error message.
- A malformed response does not consume its registration or change tracker status. A successful response performs the tracker transition before the infallible registry removal, preventing accidental duplicate application/error handling without a partial success path. Tests cover both `Sent` and `Acked` requests reaching `Answered`.
- The module performs no I/O, authentication, encrypted-record replay/session processing, session replacement, salt update, retransmission, or storage operation. Its only tracker mutation is the explicit `Answered` transition after a valid correlated response; `SessionOwner` replay/ACK processing remains separate. It does not weaken nested application-object or caller gates and does not add `rpc_error` to outgoing constructor policies.
- No secret, credential, real DC value, live endpoint, physical-device result, or release artifact is introduced.

## BAB 28.8.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, commented-out implementation, or hidden I/O was added. Test-only `expect`/assertions are confined to `#[cfg(test)]`.
- The seven pre-existing UI/docs worktree entries remain preserved separately. No `app-android/**` or other UI-owned source file is included in the CORE patch. External `main` merges are integration history, not new CORE authorship.
- No schema registry, workflow, dependency manifest, lockfile, release tag, or contract tag is changed. No merge is authorized by this review.

## BAB 28.8.5 — process and remaining gates

Code, deterministic tests, ADR-0127, this BAB 28.8 static review, and the CORE progress checkpoint were written before the consolidated remote CI batch. WASM rustfmt and `git diff --check` are not native compilation or test evidence.

The completed source head `4ed61f6a977b03056edfed40b0b35089e4e683d3` was dispatched through `workflow_dispatch` after the checkpoint and self-review. Read-back confirms:

- `ci-core` run `53095443220` **SUCCESS**: host fmt/clippy/tests job `164416330656`, no_std job `164416330818`, and deny/audit/dependency job `164416330831`.
- `ci-android-ffi` run `53095434055` **SUCCESS**: Android arm64-v8a API 26 job `164416244167`.
- `ci-android-apk` run `53095433885` **SUCCESS**: Android arm64-v8a APK job `164416242671`; annotation `CI-EVIDENCE run=53095433885 test=success lint=success asmDebug=success asmRelease=success`, plus `VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`.

An accidental duplicate core dispatch `53095434145` was cancelled by concurrency and is not used as evidence. Results from PR #57, PR #56, or any earlier head are not inherited. The documentation-only `[skip ci]` follow-up does not claim CI for its own SHA. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Physical-device, release, deterministic mock-server, constructor-by-constructor end-to-end, replay/ACK, and G1 completion gates remain open. Any future active-session PR merge requires a new explicit **Continue**.
