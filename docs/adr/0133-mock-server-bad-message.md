# ADR 0133 — Deterministic mock-server bad-message composition

Status: G1 bounded test-only source checkpoint. The regression test, this ADR,
and BAB 28.13 were written before CI. The previous PR #67 source head has its own
historical CI evidence, but that result is not inherited by this new checkpoint.
A new exact-head batch and read-back are required.

## Context

ADR-0132 covers deterministic ACK/replay composition. Issue #9 still lists
`bad_msg_notification` handling and bounded retransmission behavior as open. The
existing notification codec, `plan_bad_message`, and caller-owned `ResendBudget`
provide Sans-I/O boundaries for testing that composition without adding a
production retry, session replacement, or network lifecycle.

PR #67 is the current CORE lane. Open PR #66 reserves ADR-0131 for UI, and ADR-0132
records the preceding CORE increment. This increment therefore uses ADR-0133 and
does not edit either existing ADR or any UI-owned path. PR #64's external merge is
not repeated.

## Decision

Extend `rust/stg-wire/tests/mock_server.rs` with
`mock_server_bad_message_is_caller_owned_and_fail_closed`. The test uses the
existing fixed-key mock-server harness, deterministic padding, and injected time;
it performs no socket, DNS, OS randomness, authentication, storage, or live Test
DC operation.

For a valid code-64 notification, the test encrypts and decrypts the complete
body, passes it through `SessionOwner::receive_service_record`, and verifies the
existing `Never` incoming ACK policy. It then decodes the notification, checks the
`SplitContainerAndResendOnce` plan, and consumes a caller-owned one-attempt
`ResendBudget`. A second consume must return `RetryLimitExceeded`; the test does
not split a container or resend anything.

For code 17, the test checks only the `SynchronizeTimeAndNewSession` plan and
verifies that `ResendBudget::for_bad_message` rejects it with
`InvalidConfiguration`. It does not call session replacement or perform a resend.

For unsupported code 999, the existing codec can preserve the bytes, but service
validation must reject the notification with `UnsupportedBadMessageCode(999)`.
The test compares session ID, replay length, pending ACK length, clock offset,
client message-ID state, and outgoing content count before and after the call to
prove that rejection does not commit receive or session state.

No production API, automatic retransmission, container splitting, session reset,
connection replacement, recursive dispatch, or network operation is added.
Existing production modules and their behavior are unchanged.

## Boundaries

This is deterministic test coverage of existing codecs and plans only. It is not
full bad-message recovery integration, constructor-by-constructor coverage,
durable production storage/key management, `stg-net`, Lab/probe/core/FFI
integration, or live/device/release verification. It does not claim exactly-once
delivery, a real server error exchange, or G1 completion. Live Test DC requires
`STG_TEST_DC_ONLY=1` plus separate explicit approval; any future PR merge requires
explicit **Continue**.

## Verification boundary

`git diff --check` and static import/layout review are editing checks only. No
local native Rust build, Clippy, test, Android cross-build, live Test DC,
physical-device verification, tag, release, merge, G1 completion, or
`core-wave1-ready` claim is made by this ADR. Complete source and documentation
must be reviewed before one consolidated exact-head `ci-core`, `ci-android-ffi`,
and `ci-android-apk` batch. Results from earlier heads are not inherited.

## Exact-source-head verification

The source commit `19eb251887a73bee8cfdcaf1a9add7b2ebbad3a3` was read back after
all three manually dispatched workflows completed:

- `ci-core` run `53119141346`: host fmt/Clippy/tests job `164490187823`,
  bare-metal no-std job `164490187619`, and deny/audit/dependency job
  `164490187796` all succeeded.
- `ci-android-ffi` run `53119143768`: Android job `164490194870` succeeded.
- `ci-android-apk` run `53119146182`: job `164490202776` succeeded. Its public
  annotations include `CI-EVIDENCE run=53119146182 test=success lint=success
  asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and
  `MERGED-GATE PASS` for
  `app-android/app/build/outputs/apk/release/app-release-debug-no-keystore-secret.apk`.

These results apply only to the source SHA above. Nonfatal Kotlin lint diagnostics
in UI-owned files and Node.js 20 deprecation notices remain caveats; no UI-owned
file was edited by this increment. A subsequent documentation-only
`[skip ci]` commit has no inherited CI claim. No local native Rust build, test,
lint, cross-compilation, live Test DC, physical-device verification, tag, release,
merge, G1 completion, or `core-wave1-ready` claim is made.

## Remaining gates

Full bad-message recovery integration, constructor-by-constructor coverage,
recursive wrapper/application dispatch, durable production storage/key management,
`stg-net`, Lab/probe/core/FFI integration, and independently approved live/device/
release gates remain open.
