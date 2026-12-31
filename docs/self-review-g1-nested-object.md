# BAB 28 static self-review — nested application Object caller gate

Scope: `rust/stg-wire/src/nested.rs`, its export in `rust/stg-wire/src/lib.rs`, and the documentation-only pointer in `service_body.rs`. This is a source checkpoint, not a release or G1-completion claim.

## Reviewed behavior

- `decode_application_object` accepts one borrowed byte slice and returns the borrowed `TlValue` produced by the existing generated-registry decoder.
- The reader is bounded to `MAX_MESSAGE_BODY_BYTES` (1 MiB) and `MAX_NESTED_OBJECT_DEPTH` (64). `Reader::with_limits` retains its own 64-depth cap.
- `Reader::read_value(TlType::Object)` performs constructor lookup and recursive schema-field/vector decoding. `reader.finish()` rejects unconsumed trailing input; truncation and malformed nested values propagate as `ServiceError::Tl`.
- Input larger than the MTProto body limit is rejected before decoding with `ServiceError::BodyTooLarge`.
- Dynamic `Object` mode rejects RPC function constructors with `InvalidResultType`. This is intentional fail-closed behavior, not a missing function-dispatch implementation. Explicit function/generic decoding remains a separate caller contract.
- No socket, clock, replay tracker, ACK batcher, authorization key, storage, randomness, or session-state mutation was added. `validate_service_body` still validates only its manual wrappers and retains opaque nested application bodies.

## Deterministic tests written

The module tests cover a valid nested `tlsBlockScope` object/vector, exact consumption with trailing-byte rejection, unknown nested constructor IDs, truncation and empty input, recursive depth exhaustion, and oversized input. Fixtures use only constructors present in the minimal generated registry; they do not depend on a UI feature or a live endpoint. Function-constructor rejection is inherited from the existing dynamic `Object` decoder and is reviewed statically rather than tested with a profile-dependent function fixture.

## Static risk review

- Returning `TlValue` does not itself dispatch an operation; callers must inspect the decoded value and apply their own application policy.
- This API does not recursively extract manual wrapper payloads. `rpc_result`, `msg_copy`, containers, and gzip still require wrapper-specific caller handling. The increment must not be described as closing that end-to-end gate.
- The generated decoder's existing depth/allocation/vector checks are reused rather than replaced. The new layer adds an explicit byte ceiling and exact-consumption requirement.
- Function responses and wrapper-specific nested `rpc_result` policy remain open; no permissive fallback was introduced.
- The pre-existing UI-owned worktree entries are not part of this increment and must remain uncommitted/outside the CORE commit.

## Verification honesty

Static source review and `git diff --check` were performed locally. No local native Rust compilation, Clippy, test, Android cross-build, live Test DC, physical-device verification, release, or merge was performed. Exact-head GitHub Actions evidence must be obtained for the actual commit and recorded in the PR/Status Board; results from PR #50 or earlier heads are not inherited.

Still open: automatic wrapper-specific nested dispatch, application handler integration, durable production storage and key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server end-to-end tests, and independently approved live/device/release gates.
