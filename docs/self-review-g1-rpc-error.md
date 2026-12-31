# BAB 28.7 static self-review — bounded RPC error codec

Scope: new `rust/stg-wire/src/rpc.rs`, its `stg_wire` export, ADR-0122, and the CORE progress checkpoint. This is a source checkpoint, not a release, live verification, or G1-completion claim.

## BAB 28.7.1 — scope and ownership review

- The increment adds one CORE module and its export. It does not edit `dispatch.rs`, `nested.rs`, `service_body.rs`, `SessionOwner`, schemas, workflows, dependencies, fixtures, credentials, or any UI-owned path.
- `RpcError` borrows its TL string from the decoded input. Encoding uses the existing bounded `Writer`; decoding uses the existing bounded `Reader` and requires exact consumption.
- No RPC response is automatically routed to an application handler. No outgoing `seq_no` policy is added for `rpc_error`, and no replay, ACK, authentication, storage, or session state is changed.

## BAB 28.7.2 — correctness and security review

- The constructor ID is checked before fields are read. TL string padding, truncation, trailing bytes, and the MTProto body-size limit are enforced by the existing primitives and explicit checks.
- `FLOOD_WAIT_<decimal>` and `<name>_MIGRATE_<decimal>` use checked decimal `u32` parsing. Unknown names, malformed suffixes, and overflow remain `Other`; the original bytes are retained rather than truncated or silently rewritten.
- `name_bytes` exposes the parsed base name for recognized forms and the complete raw message for `Other`. `error_message` retains the original bytes, including non-UTF-8 input.
- `Debug` output for both `RpcError` and `RpcErrorKind` redacts message/name bytes. Tests cover redaction and the distinct `rpc_error`/`future_salt` constructor boundary.
- The module does not weaken the dynamic `Object` gate or expand automatic application dispatch. RPC response registration remains an explicit remaining integration gate.

## BAB 28.7.3 — verification and remaining gates

WASM rustfmt parsed/formatted the changed Rust source and `git diff --check` was run locally. These are static/editing checks, not native Rust compilation, Clippy, tests, Android cross-builds, live Test DC, physical-device verification, release, or merge. Exact-head GitHub Actions evidence must be obtained for the actual commit and recorded separately; results from PR #56 or earlier heads are not inherited.

Repair history: initial source head `a0a9b3820ce422bb43cb3e5d823838e87cadaa9f` had core run `53049122023` fail on Clippy `collapsible_if` and test-only `E0716` from a borrowed temporary encoded buffer. APK run `53049127253` succeeded on that old head but is historical only. The first repair kept encoded buffers alive before decoding and refactored classifier control flow. A subsequent core run `53049600751` on `bd25c1f…` exposed that a non-UTF-8 prefix could be misclassified as a migration name when the fixture contained `_MIGRATE_`; FFI `53049603433` and APK `53049606366` succeeded on that old head but remain historical only. The latest repair requires an ASCII graphic migration name so non-UTF-8 input remains `Other` with raw bytes intact. Final exact-head CI is still required.

Still open: RPC response registration/dispatch integration, constructor-by-constructor end-to-end coverage, replay/ACK integration, durable production storage and key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server end-to-end tests, and independently approved live/device/release gates. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. No merge, tag, release, G1 completion, or `core-wave1-ready` claim is authorized by this review.
