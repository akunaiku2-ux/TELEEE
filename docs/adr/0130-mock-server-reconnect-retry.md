# ADR 0130 — Mock-server reconnect/retry composition

Status: G1 bounded test-only source checkpoint. The regression tests, this ADR,
and BAB 28.11 were written before CI. Source head
`f342eeff85aaf4aaf99507aeccd1c35e14d57676` has exact-head GitHub Actions SUCCESS
for core, Android FFI, and Android APK (run IDs below). A subsequent
documentation-only `[skip ci]` checkpoint does not inherit that result.

## Context

ADR-0129 covers fragmented encrypted responses, tamper rejection, bounded replay,
and fail-closed wrapper handling. Issue #9 still lists reconnect/retry behavior as
open. The existing `RequestTracker`, `plan_disconnect`, `SessionOwner`, record
codecs, and `ResponseRegistry` provide the Sans-I/O boundaries needed to test that
composition without adding a production reconnect or retransmission mechanism.

PR #63 remains UI-owned. This increment uses the still-free CORE ADR number 0130
and does not edit the UI lane's ADR renumbering or ADR-0128.

## Decision

Extend `rust/stg-wire/tests/mock_server.rs` with deterministic client-side
record helpers and two integration tests. The helpers use the existing
`encrypt_record`/`decrypt_record` APIs, a fixed test-only key, and deterministic
padding. They perform no socket, DNS, OS randomness, authentication, storage, or
live Test DC operation.

The idempotent test composes the complete caller-owned retry sequence:

1. Allocate and encrypt an initial API RPC record, decrypt it at the mock server,
   and record the send with `RequestTracker::mark_sent`.
2. Review the disconnected request with `plan_disconnect`; verify that the plan
   alone does not authorize a send.
3. Require explicit `authorize_retry`, allocate fresh `msg_id`/`seq_no` headers
   from `SessionOwner`, encrypt/decrypt the retry, and record the second attempt.
4. Verify that the old response correlation fails with `RequestMsgIdMismatch`
   without changing owner, registry, or tracker state.
5. Explicitly unregister/register the new correlation and verify that the current
   encrypted `rpc_result` atomically commits the owner and marks the request
   `Answered`.

The non-idempotent test uses the same caller-owned send path with a stable
`random_id`. It verifies that a disconnect first requires reconciliation, that
`NotFound` permits one explicitly authorized retry with the same ID and fresh
headers, that a successful retry clears the prior outcome, and that a later
`Found` result produces `HoldForAnswer` and forbids another blind retransmission.
The test supplies reconciliation outcomes directly; it does not implement or
claim a server lookup.

No production API, request queue, automatic resend, session migration, response
registration refresh, or recursive wrapper dispatch is added. Existing production
modules and their behavior are unchanged.

## Boundaries

This is deterministic test coverage only. It does not provide durable pending
request/body storage, encryption/key management, `stg-net`, Lab/probe/core/FFI
integration, constructor-by-constructor end-to-end dispatch, or live/device/
release verification. A reconnect is represented only by explicit caller actions
on existing Sans-I/O state. Live Test DC requires `STG_TEST_DC_ONLY=1` plus
separate explicit approval; any future PR merge requires explicit **Continue**.

## Verification boundary

WASM rustfmt and `git diff --check` are static editing checks only. No local
native Rust build, Clippy, test, Android cross-build, live Test DC, physical-device
verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is
made by this ADR. Required exact-head core, Android FFI, and Android APK CI must
be run and read back separately.

## Repair history

Source head `2f5481ff9d0c39fbbc1dd26c1164c98be4be8096` had core run
`53109303298` **FAILURE** at the aggregate host gate. The job annotations identify
an `unused_mut` Clippy error in the new non-idempotent test and a rustfmt import
ordering difference caused by the WASM formatting aid. The repair removes the
unnecessary `mut` and restores the CI-compatible import order. FFI run
`53109303287` and APK run `53109303343` were successful on that failed source head,
but they are repair history only and are not final evidence for the repaired head.
No result is inherited across SHAs.

## Exact repaired source-head verification

The repair checkpoint `f342eeff85aaf4aaf99507aeccd1c35e14d57676` passed the
complete exact-head batch:

- core `53109966259`: SUCCESS; host job `164461499013`, including fmt, Clippy
  with `-D warnings`, workspace tests, G0 contract verification, and aggregate;
- Android FFI `53109966134`: SUCCESS; job `164461497529`, including the Android
  binding build and ELF verification;
- Android APK `53109966151`: SUCCESS; job `164461497915`, with `CI-EVIDENCE`
  test/lint/asmDebug/asmRelease success, `VERIFY PASS`, `CI-SIGN PASS`, and
  `MERGED-GATE PASS`.

The APK annotation still reports ten pre-existing Kotlin lint warnings and one
Node.js 20 deprecation warning; these nonfatal notices are not edited in this
CORE-only increment. These checks are CI evidence only, not local native Rust
execution, live Test DC, physical-device verification, a production release, or
a PR merge.

## Remaining gates

The broader replay/ACK integration, recursive wrapper/application dispatch,
constructor-by-constructor coverage, durable production storage/key management,
`stg-net`, Lab/probe/core/FFI integration, and independently approved live/device/
release gates remain open.
