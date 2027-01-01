# ADR 0135 — Deterministic mock-server bad-server-salt composition

Status: G1 bounded test-only source checkpoint. The regression test, this ADR,
and BAB 28.14 were written before CI. No exact-head CI result is claimed yet;
a new source checkpoint requires a consolidated core/FFI/APK batch and read-back.

## Context

ADR-0133 covers `bad_msg_notification` planning and bounded caller-owned resend
budgets. The related `bad_server_salt` constructor has an existing codec and a
Sans-I/O planner whose decision depends on a caller-supplied recent-send lookup.
Issue #9 still lists bad-message recovery integration and constructor-by-
constructor coverage as open. This increment tests that existing boundary without
adding recovery, storage, networking, or a production lifecycle API.

PR #67 was merged at merge commit `b6b840f20ced02a6d25d776df1f2f1fc6281a9f5`.
Open UI PR #69 reserves ADR-0134 for EngineStateStore regression tests, so this
CORE increment uses ADR-0135 and BAB 28.14. No UI-owned path is edited.

## Decision

Extend `rust/stg-wire/tests/mock_server.rs` with
`mock_server_bad_server_salt_is_caller_owned_and_fail_closed`. The test uses the
existing fixed-key mock-server harness, deterministic padding, and injected time;
it performs no socket, DNS, OS randomness, authentication, storage, or live Test
DC operation.

For a valid code-48 `bad_server_salt` notification, the test encodes the complete
body, encrypts and decrypts it through the mock record helpers, and passes it to
`SessionOwner::receive_service_record`. It verifies `ReplayDecision::Accepted`,
the existing `Never` incoming ACK policy, no automatic ACK batch, and no pending
ACK. It then decodes the body and checks round-trip equality.

The planner is called explicitly with both recent-send lookup outcomes:
`was_sent_recently = false` must produce `BadServerSaltAction::Ignore`, while
`true` must produce `BadServerSaltAction::UpdateSaltAndResend(99)` for the fixture's
`new_server_salt`. These are assertions about a plan only. The test does not
perform a recent-send lookup, apply a salt, allocate a fresh message ID, consume a
resend budget, or send anything.

For unsupported code 20, the existing codec can preserve the fields, but service
validation must reject the notification with `UnsupportedBadMessageCode(20)`.
The test compares session ID, replay length, pending ACK length, clock offset,
client message-ID state, and outgoing content count before and after the call to
prove that rejection does not commit receive or session state.

No production API, salt storage, recent-send registry, automatic retransmission,
container splitting, session reset, connection replacement, recursive dispatch,
or network operation is added. Existing production modules and their behavior are
unchanged.

## Boundaries

This is deterministic test coverage of an existing codec and planner only. It is
not full bad-message recovery integration, a production recent-send lookup,
durable salt/key management, constructor-by-constructor end-to-end coverage,
`stg-net`, Lab/probe/core/FFI integration, or live/device/release verification.
It does not claim exactly-once delivery, a real server error exchange, or G1
completion. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit
approval; any future PR merge requires explicit **Continue**.

## Verification boundary

`git diff --check` and static import/layout review are editing checks only. No
local native Rust build, Clippy, test, Android cross-build, live Test DC,
physical-device verification, tag, release, merge, G1 completion, or
`core-wave1-ready` claim is made by this ADR. Complete source and documentation
must be reviewed before one consolidated exact-head `ci-core`, `ci-android-ffi`,
and `ci-android-apk` batch. Results from earlier heads are not inherited.

## Exact-source-head verification

The source commit `f9a793764b52768c3999f8ec60db08745b943cae` was read back after
all three manually dispatched workflows completed:

- `ci-core` run `53126793053`: host fmt/Clippy/tests job `164514116285`,
  deny/audit/dependency job `164514116528`, and bare-metal no-std job
  `164514116590` all succeeded.
- `ci-android-ffi` run `53126795167`: Android job `164514122644` succeeded.
- `ci-android-apk` run `53126797465`: job `164514129684` succeeded. Its public
  annotations include `CI-EVIDENCE run=53126797465 test=success lint=success
  asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and
  `MERGED-GATE PASS` for
  `app-android/app/build/outputs/apk/release/app-release-debug-no-keystore-secret.apk`.

These results apply only to the source SHA above. Nonfatal Kotlin lint diagnostics
in UI-owned files and Node.js 20 deprecation notices remain caveats; no UI-owned
file was edited by this increment. A subsequent documentation-only `[skip ci]`
commit has no inherited CI claim. No local native Rust build, test, lint,
cross-compilation, live Test DC, physical-device verification, tag, release,
merge, G1 completion, or `core-wave1-ready` claim is made.

## Remaining gates

Full bad-message and bad-salt recovery integration, constructor-by-constructor
coverage, recursive wrapper/application dispatch, durable production storage/key
management, `stg-net`, Lab/probe/core/FFI integration, and independently approved
live/device/release gates remain open.
