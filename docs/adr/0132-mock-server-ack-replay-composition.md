# ADR 0132 — Deterministic mock-server ACK/replay composition

Status: G1 bounded test-only source checkpoint. The regression tests, this ADR,
and BAB 28.12 were written before CI. Source head
`5239005f8e5bb92f173bea08d2cda3575117516a` has exact-head GitHub Actions SUCCESS
for core, Android FFI, and Android APK (run IDs below). A subsequent
documentation-only `[skip ci]` checkpoint does not inherit that result.

## Context

ADR-0129 covers fragmented encrypted responses, tamper rejection, bounded replay,
and fail-closed wrapper handling. ADR-0130 covers caller-owned reconnect/retry
composition. Issue #9 still lists broader replay/ACK integration as open. The
existing `SessionOwner`, `AckBatcher`, service-body policy, and `msgs_ack` codecs
provide the Sans-I/O boundaries needed to compose those behaviors without adding
a production ACK sender or network lifecycle.

PR #64 was merged externally at `879e93096685f3326f974fbcdba644ae594778c9`; this
is a new increment, not a repeat merge. Open PR #66 reserves ADR-0131 for the UI
lane. This CORE increment therefore uses ADR-0132 and does not edit ADR-0131 or
any UI-owned path.

## Decision

Extend `rust/stg-wire/tests/mock_server.rs` with a test-only service-body helper
and two deterministic integration tests. The harness continues to use the fixed
test key, deterministic padding, injected time, and existing record codecs. It
performs no socket, DNS, OS randomness, authentication, storage, or live Test DC
operation.

The first test, `mock_server_ack_batch_and_duplicate_repair_round_trip`, uses two
encrypted content-related records with the owner's count threshold of two. It
verifies that the second receive returns one session-scoped batch containing both
server message IDs, that the pending queue is empty, and that the batch survives
an `encode_msgs_ack`/`decode_msgs_ack` round trip. Receiving the first record again
returns `ReplayDecision::Duplicate`, does not add a second replay entry, and queues
one repair ACK that the caller can explicitly take.

The second test, `mock_server_service_ack_exceptions_and_malformed_body_are_atomic`,
uses complete valid `new_session_created` and `ping` bodies. It verifies the
existing constructor policy overrides parity: `new_session_created` requires an
ACK with even outer `seq_no`, while `ping` requires none with odd outer `seq_no`.
It checks the configured two-second flush boundary and then rejects a truncated
`new_session_created` body. The rejection must leave replay length, pending ACK
length, observed clock offset, client message-ID state, and outgoing content
counter unchanged.

The ordinary `BODY` fixtures in the first test are record-layer inputs only. They
do not constitute application constructor dispatch or constructor-by-constructor
end-to-end coverage.

No production API, automatic ACK transmission, recursive wrapper/application
dispatch, request retry, session replacement, or network operation is added.
Existing production modules and their behavior are unchanged.

## Boundaries

This is deterministic test coverage only. It does not provide durable pending
request/body storage, encryption/key management, `stg-net`, Lab/probe/core/FFI
integration, constructor-by-constructor end-to-end dispatch, bad-message recovery
integration, or live/device/release verification. It does not claim exactly-once
delivery, a real server ACK exchange, or G1 completion. Live Test DC requires
`STG_TEST_DC_ONLY=1` plus separate explicit approval; any future PR merge requires
explicit **Continue**.

## Verification boundary

`git diff --check` and the static import-order review are editing checks only. No
local native Rust build, Clippy, test, Android cross-build, live Test DC,
physical-device verification, tag, release, merge, G1 completion, or
`core-wave1-ready` claim is made by this ADR. The complete source and documentation
were reviewed before one consolidated exact-head `ci-core`, `ci-android-ffi`, and
`ci-android-apk` batch. Results from earlier heads are not inherited.

## Exact source-head verification

For source head `5239005f8e5bb92f173bea08d2cda3575117516a`, REST `gh run view`
read-back confirms `completed`/`success` for the complete batch:

- core `53117871928`: host job `164486190349` passed fmt, Clippy with
  `-D warnings`, workspace tests, G0 contract verification, and aggregation;
  no-std job `164486190646` and deny/audit job `164486190656` also passed;
- Android FFI `53117871809`: job `164486189436` passed the Android binding build
  and ELF verification;
- Android APK `53117871789`: job `164486188831` passed. Public annotations confirm
  `CI-EVIDENCE run=53117871789 test=success lint=success asmDebug=success
  asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`.

The APK annotations retain ten Kotlin lint diagnostics in UI-owned files and one
Node.js 20 deprecation warning. Those nonfatal diagnostics are not edited in this
CORE-only increment. These are remote CI results only, not local native Rust
execution, live Test DC, physical-device verification, a production release, or a
PR merge.

## Remaining gates

Constructor-by-constructor coverage, recursive wrapper/application dispatch,
bad-message recovery integration, durable production storage/key management,
`stg-net`, Lab/probe/core/FFI integration, and independently approved live/device/
release gates remain open.
