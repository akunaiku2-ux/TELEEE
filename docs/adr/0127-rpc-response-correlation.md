# ADR 0127 — Bounded RPC response correlation

> Renumbered from 0125 to 0127 (G4.11, ADR 0128): number 0125 was already
> taken on main by the UI lane's G4.10 ADR when PR #62 merged. Content
> unchanged; all references updated mechanically.

Status: historical standalone response checkpoint. Source head `4ed61f6a977b03056edfed40b0b35089e4e683d3` has exact-head GitHub Actions SUCCESS for core, Android FFI, and Android APK (run IDs below). ADR-0126 subsequently changed the request/response/session integration scope and requires a new exact-head CI result; the evidence below is not inherited by that later head. This documentation-only follow-up uses `[skip ci]` and does not claim CI for its own SHA.

## Context

ADR-0122 added the bounded `rpc_error` codec, but an incoming RPC response still needs an explicit correlation and decoder contract. The master prompt requires response decoders to be registered by request ID because TL does not carry the expected response type name on the wire. `RequestTracker` already records sent requests by caller request ID and client `msg_id`; `mtproto::decode_rpc_result` exposes the response `req_msg_id` while leaving its result bytes opaque.

A dynamic `Object` decoder alone is not sufficient: `rpc_error` is a type constructor that can pass that generic gate, and `future_salt` is a bare vector element rather than a standalone application response. Treating either as an ordinary application result would blur the caller contract established by ADR-0119 and ADR-0122.

## Decision

Add `stg_wire::response`, a Sans-I/O `ResponseRegistry` with these boundaries:

- one nonzero session ID and at most `MAX_RESPONSE_REGISTRATIONS = 1024` registrations;
- registration from an existing `RequestTracker` only after its record is `Sent` or `Acked`, with matching session, a positive aligned client `msg_id`, and no duplicate request/msg ID;
- `ResponseDecoder::RpcError` for the dedicated `rpc_error` codec and `ResponseDecoder::ApplicationObject` for the existing `decode_application_object` gate;
- complete `rpc_result` decoding through `req_msg_id`, plus `decode_body` for an already delimited result when the caller explicitly supplies the request ID;
- typed `RpcResponse` values retaining the tracker request ID, wire request msg ID, session ID, and either the borrowed `RpcError` or borrowed `TlValue`;
- known service constructors, including `rpc_error`, `future_salt`, and constructors in `CONSTRUCTOR_POLICIES`, are rejected on the application-response path rather than promoted to application dispatch.

Decoding takes the mutable `RequestTracker` as an explicit integration boundary. After complete payload validation, a successful decode marks the matching request `Answered` and consumes its registration. An `rpc_error` is a valid answered RPC response and remains available as a typed error; it is not silently reclassified as a transport failure. A duplicate response then fails closed because both the registration and active request state are gone.

A malformed, unknown, mismatched, stale, or wrong-session response leaves the registration and tracker lifecycle unchanged. After a retry changes the tracked `msg_id`, the caller must explicitly unregister the old registration and register the new one; an old response returns `RequestMsgIdMismatch`.

`unregister` is an explicit caller operation for cancellation/failure cleanup and does not change tracker state. The caller remains responsible for `mark_cancelled`/`mark_failed` and for any retry orchestration.

This increment does not recursively dispatch containers, `msg_copy`, or gzip, does not change `plan_nested_dispatch` or the default dynamic Object gate, and does not process encrypted records, replay/session state, sockets, storage, or retries. Its only tracker mutation is the explicit `Answered` transition after a valid correlated response; `SessionOwner` replay/ACK processing remains separate. Constructor-specific typed response decoders and end-to-end constructor coverage remain separate work.

## Verification boundary

Deterministic tests beside the module cover request/session registration gates, duplicate and unknown correlations, RPC error and application response decoding, explicit bare-body correlation, constructor mismatch, malformed/trailing/oversize input without registration or tracker consumption, terminal-request rejection, service-constructor rejection, duplicate response after successful consumption, `Answered` transitions from `Sent`/`Acked`, stale retry correlations and explicit registration refresh, wrong-session decode rejection, bounded capacity with stale records, and redacted debug output. WASM rustfmt and `git diff --check` are static/editing checks only. No local native Rust build, Clippy, tests, Android cross-build, live Test DC, physical-device verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is made by this ADR. Required exact-head CI must be run and recorded separately.

## Exact-head evidence

For source head `4ed61f6a977b03056edfed40b0b35089e4e683d3`, all three `workflow_dispatch` runs read back as `completed`/`success`:

- `ci-core` run `53095443220`: host fmt/clippy/tests job `164416330656`, no_std job `164416330818`, and deny/audit/dependency job `164416330831` all succeeded.
- `ci-android-ffi` run `53095434055`: Android arm64-v8a API 26 job `164416244167` succeeded.
- `ci-android-apk` run `53095433885`: Android arm64-v8a APK job `164416242671` succeeded, with `CI-EVIDENCE run=53095433885 test=success lint=success asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`.

An accidental duplicate core dispatch `53095434145` was cancelled by the workflow concurrency gate and is not evidence. The successful run above is the sole core result used for this checkpoint. The subsequent documentation-only `[skip ci]` commit has no inherited CI result. Live Test DC, physical-device verification, release, merge, and G1 completion remain separate gates.

## Remaining gates

ADR-0126 adds the bounded direct `rpc_result` session composition. Recursive response/wrapper integration, constructor-by-constructor end-to-end coverage, broader replay/ACK integration, durable production storage/key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server coverage, and independently approved live/device/release gates remain open. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Any future PR merge requires explicit **Continue**.
