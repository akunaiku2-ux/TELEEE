# Self-review BAB 28 — pending-request storage contract (non-live)

**Status: source head `92a88d0dd43d1be2b18008f229d0a88b1d78533e` has exact-head remote CI SUCCESS; deterministic tests, ADR-0036, and this static review are written. The subsequent documentation-only head is verified separately in PR #47. This is not durable production storage, live-verified, physical-device verified, released, merged, G1 complete, or `core-wave1-ready`.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.
This review covers `rust/stg-store-api/src/lib.rs`, `rust/stg-lab/src/pending.rs`, the `pending` export in `rust/stg-lab/src/lib.rs`, deterministic tests, ADR-0036, and CORE progress notes. The existing `RequestTracker`, `SessionStore`, and `LabSessionStore` implementations are reused without rewriting their merged behavior.

## BAB 28.1 — scope and dependency review

Changed CORE inputs at this checkpoint:

- `rust/stg-store-api/src/lib.rs`: adds the pending-request ID/key/record/trait contract, bounded encrypted-value metadata, and deterministic contract tests. The crate remains `#![no_std]` with `alloc`.
- `rust/stg-lab/src/pending.rs`: adds a bounded process-memory `PendingRequestStore` adapter with optimistic versions and tests.
- `rust/stg-lab/src/lib.rs`: registers and exports the new Lab adapter in sorted module order.
- `docs/adr/0036-pending-request-storage-contract.md`, this review, and `docs/core-progress.md`: record decisions and honest evidence status.

No dependency or lockfile change is needed. The Lab adapter uses the same `std::sync::Mutex` and `zeroize::Zeroizing` pattern as the existing Lab session adapter. No socket, DNS, async runtime, Android cfg, auth-key, PFS/SRP, live probe, or UI-owned path is added. The seven pre-existing UI/docs worktree entries remain unstaged and separate; no `app-android/**` file is included in this CORE patch.

Static source checks performed before commit: WASM rustfmt parsed/formatted the changed Rust sources and `git diff --check` was run. These are not Rust compilation or test evidence. No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device test, or live Test DC probe was run.

## BAB 28.2 — correctness review

- The initial draft keyed records only by account scope and request ID. Review found that this could collide with the same numeric request ID in a replacement session. `PendingRequestKey` now includes nonzero `session_id`, and every storage operation uses the complete `(AccountScope, session_id, request_id)` key. A test creates the same numeric request ID in two sessions and verifies that they remain independent.
- `PendingRequestId::new(0)` and `PendingRequestKey::new(0, ...)` fail closed. Session IDs follow the existing `RequestTracker`/`SessionOwner` nonzero convention; negative nonzero i64 values are not silently assigned new semantics.
- `list_pending_requests` filters one complete account scope, sorts by the complete `(session_id, request_id)` key, and applies an exclusive `after` cursor. The page limit is validated against `MAX_PENDING_REQUEST_PAGE`; references and returned records are allocation-bounded. `next_after` is the last returned key only when more matching entries exist, so callers can recover all pages without duplicates or omissions. Tests cover deterministic ordering, scope isolation, a second page, an exhausted cursor, and invalid limits.
- Create returns version 1 and returns `Conflict` for an existing complete key rather than overwriting it. Load and list use the same owned-copy helper and do not expose mutable references into the mutex-protected store.
- CAS validates a nonzero expected version, finds the exact complete key, and compares the current version before replacing anything. A stale version returns `Conflict`; a missing key returns `NotFound`. Version increment is checked before the buffer is replaced, so overflow cannot leave a partially updated record.
- Delete uses the same version check and removes only the matching entry. Stale delete cannot remove a newer value; deleting an already missing key returns `NotFound`.
- Value length is checked before allocation and copied with `try_reserve_exact`. The Lab capacity is 64 distinct records across scopes; replacement is allowed at capacity, while a new key is rejected. Allocation and poisoned-lock failures map to typed `StoreError` values.
- Deterministic tests written beside the implementation cover owned copies, scope/session isolation, duplicate create, stale CAS/delete, missing keys, invalid keys/versions, empty and oversized values, capacity, replacement at capacity, clear, debug redaction, and bounded ordered pagination with exclusive/exhausted cursors. They have been written but not executed locally; remote CI must execute them.

## BAB 28.3 — security and failure review

- The API carries opaque encrypted bytes only. It does not serialize plaintext request bodies, encrypt them, store passwords/auth keys, open sockets, or perform network I/O. The presence of the word `encrypted` in an API name is not treated as proof of encryption; ADR-0036 makes caller responsibility explicit.
- `PendingRequestRecord::Debug` redacts the value and reports only version and byte length. `LabPendingRequestStore::Debug` reports only entry count. Tests use canary strings to ensure neither debug path prints the supplied value.
- Retained Lab buffers use `Zeroizing<Vec<u8>>`; replacing, deleting, or clearing entries drops and zeroizes retained buffers. Load returns an owned `Vec`, so its zeroization lifecycle remains with the caller, as documented for the existing Lab session adapter. No claim is made that every returned copy is automatically zeroized.
- Create/CAS/delete share one mutex per Lab store, preventing two stale writers from both succeeding. Poisoned locks fail closed with `StoreError::Backend` rather than panicking in production code.
- The adapter is not durable and is not an encryption vault. Process restart recovery, crash consistency, production encryption/key management, and atomic durable transactions remain open. No exactly-once delivery, server reconciliation, automatic resend, or session migration claim is made.

## BAB 28.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, commented-out implementation, or production `unwrap`/`expect` was added. Tests use assertions and typed results; the test helper's `unwrap` is confined to `#[cfg(test)]`.
- No dependency, schema registry, workflow, release tag, or contract tag is changed. No third-party Telegram client wrapper is introduced.
- The pre-existing UI/docs entries are not staged or committed by this increment. No Android/UI-owned file is included in the CORE patch. PR #44 and PR #41 remain externally merged; this agent does not repeat or perform a merge.
- No merge, tag, release, G1-completion, or `core-wave1-ready` claim is authorized by this review.

## BAB 28.5 — process and remaining gates

Code, deterministic tests, ADR-0036, this BAB 28 static review, and progress notes are written before the first remote CI batch for this increment. Checkpoint commits use `[skip ci]`; CI is triggered explicitly afterward. Run IDs and conclusions must be recorded from the actual remote API after each batch; no result is inherited across SHA values.

Source head `92a88d0dd43d1be2b18008f229d0a88b1d78533e` has exact-head remote **SUCCESS**: `ci-core` run `53031520941` (host `164208867345`, no_std `164208866698`, deny/audit `164208867163`), `ci-android-ffi` run `53031519107` (job `164208858869`), and `ci-android-apk` run `53031519155` (job `164208993436`; the `CI-EVIDENCE` annotation and existing UI/Node.js warnings remain caveats despite the successful aggregate conclusion). Any documentation-only checkpoint requires separate treatment; a green run for another SHA is not evidence for this head.

Live Test DC still requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Durable production storage, serialization/encryption integration, `stg-net` paths, deterministic mock-server end-to-end tests, physical-device/release gates, and live behavior remain unestablished. Any future active-session PR merge requires a new explicit **Continue**.

Open audit items carried forward without closure: constructor-by-constructor end-to-end behavior, durable pending-request/body production storage, session trait integration, `stg-net` connection/multiplexer/pool/migration/login/retry/proxy paths, Lab/probe/core/FFI surfaces, independent physical-device/live/release gates, and the previously recorded ADR-0034 audit items.
