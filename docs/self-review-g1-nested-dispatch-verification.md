# BAB 28.6 static self-review — nested dispatch verification matrix

Scope: deterministic tests added to `rust/stg-wire/src/dispatch.rs`, ADR-0121, and the CORE progress checkpoint. This is a source checkpoint, not a release, live verification, or G1-completion claim.

## BAB 28.6.1 — scope and ownership review

- The increment changes test code only. Production planner/dispatcher code, public API, wrapper semantics, `nested.rs`, `SessionOwner`, replay/ACK behavior, authentication, storage, and all UI-owned paths remain unchanged.
- `StopAfterTwo` is a test-only handler. It records message IDs and fails on the second call; it does not retain borrowed `TlValue` data or access I/O, session state, keys, or storage.
- No dependency, schema, workflow, fixture, credential, real DC value, or live endpoint was added.

## BAB 28.6.2 — correctness and security review

- The malformed `msg_copy` sibling is structurally encodable but has an unknown application constructor. The test requires the complete plan to fail before the collector receives any callback, including the earlier valid sibling.
- The container/RPC test checks both explicit metadata dimensions: inner `msg_id`/`seqno` remain distinct from the outer context, while `rpc_result.req_msg_id` is retained as `request_id` without replacing message metadata.
- The handler-error test distinguishes validation from callback execution. It expects two calls, no third call, and `NestedDispatchError::Handler("stop")`; it does not claim rollback of the first callback's side effects.
- The tests retain the existing fail-closed dynamic `Object` gate and do not weaken function-constructor, unknown-constructor, depth, size, or aggregate-budget checks.

## BAB 28.6.3 — verification and remaining gates

WASM rustfmt parsed/formatted the changed Rust source and `git diff --check` was run locally. These are static/editing checks, not native Rust compilation, Clippy, tests, Android cross-builds, live Test DC, physical-device verification, release, or merge. Exact-head GitHub Actions evidence must be obtained for the actual commit and recorded separately; results from PR #54 or earlier heads are not inherited.

Still open: replay/ACK integration, application/service constructor integration, durable production storage and key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server end-to-end tests, and independently approved live/device/release gates. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. No merge, tag, release, G1 completion, or `core-wave1-ready` claim is authorized by this review.
