# BAB 28 static self-review — bounded nested wrapper dispatch

Scope: `rust/stg-wire/src/dispatch.rs`, its export in `rust/stg-wire/src/lib.rs`, two small dispatch fixtures, and their deterministic tests. This is a source checkpoint, not a release, live verification, or G1-completion claim.

## BAB 28.1 — module, dependency, and trait review

- The module remains `no_std + alloc` and uses only existing `stg-tl` and `stg-wire` codecs. No dependency, schema registry, workflow, UI file, socket, storage, or async runtime was added.
- `NestedApplicationHandler` has a generic callback lifetime so a handler cannot retain a borrowed `TlValue` after the call. `NestedDispatchPlan` owns each retained body and exposes it read-only.
- `SessionOwner`, `validate_service_body`, the manual codec behavior, and `decode_application_object` are unchanged.

## BAB 28.2 — correctness review

- Planning validates the complete recursive tree before returning a plan. `dispatch_application_body` cannot invoke a handler for an earlier valid sibling when a later sibling is malformed.
- Container message IDs and sequence numbers are checked against the containing metadata. `msg_copy` uses the original message metadata; gzip uses the decompressed container's inner metadata. No global receipt monotonicity is invented.
- Top-level containers and gzip-produced containers are explicit exceptions. An `rpc_result` result must be one application `Object`; other manual wrappers inside it fail closed rather than being guessed. Nested containers hidden by `msg_copy` or `rpc_result` fail closed. Nested RPC results cannot overwrite an existing request correlation.
- Wrapper depth, wire-body count, aggregate byte accounting, per-body limits, TL exact consumption, truncation, unknown constructors, and gzip/container errors are bounded. Handler errors are deliberately not described as transactional.

## BAB 28.3 — security and failure review

- The context precondition is explicit: only metadata from an already verified record may be supplied. This module does not claim to authenticate a caller-forged `DecryptedRecord` or replace msg_key/AES-KDF verification.
- Replay/duplicate suppression and ACK state are not changed. The callback API must not be represented as a substitute for the caller's replay policy; that integration remains open.
- Unknown and non-application service constructors fail closed rather than being dispatched as application objects. Dynamic function-constructor policy remains with `decode_application_object`.
- Raw retained bodies have redacted `Debug` output. No secret, credential, authorization key, real DC value, or live endpoint is embedded. Allocation and decompression remain bounded.

## BAB 28.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, hidden I/O, or commented-out implementation was added. Test-only `expect` is used for pinned fixture constructors.
- The seven pre-existing UI/docs worktree entries remain separate and unstaged. No `app-android/**` or other UI-owned file is included in this CORE increment.
- The new fixtures are small test inputs, not a generated dataset or release artifact.

## BAB 28.5 — verification and remaining gates

Static source review, WASM rustfmt parsing/formatting of the changed Rust sources, independent Python fixture/hash verification, and `git diff --check` were performed locally. The earlier checkpoint `41aa581267fb905ed63e18391e4f475ad8f42c72` had core run `53044416698` fail on rustfmt, Clippy, and the gzip fixture's non-canonical constructor ID; its FFI/APK successes do not apply to this repair. No local native Rust compilation, Clippy, test, Android cross-build, live Test DC, physical-device verification, release, or merge was performed. Exact-head GitHub Actions evidence for this repair is tracked separately in PR #54/Status Board; results from PR #52 or earlier heads are not inherited.

Fixture SHA-256 values are recorded in ADR-0120. Still open: replay/ACK integration, constructor-by-constructor end-to-end coverage, durable production storage and key management, `stg-net`, Lab/probe/core/FFI integration, deterministic mock-server end-to-end tests, and independently approved live/device/release gates. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. No merge, tag, release, G1 completion, or `core-wave1-ready` claim is authorized by this review.
