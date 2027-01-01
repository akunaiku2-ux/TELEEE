# Self-review BAB 28.13 — mock-server bad-message composition

**Status: test-only implementation, ADR-0133, and this review were written before
CI. The previous PR #67 source head has historical CI evidence only; this new
checkpoint requires its own exact-head batch and read-back. Not G1 complete,
live-verified, physical-device verified, released, merged, or
`core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.13.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: one deterministic bad-message integration
  test using the existing fixed-key harness;
- `docs/adr/0133-mock-server-bad-message.md`: scope and verification boundary;
- `docs/self-review-g1-mock-server-bad-message.md`: this BAB 28.13 static review;
- `docs/core-progress.md`: the bounded wave-boundary entry.

No production Rust module, public API, dependency, lockfile, schema, workflow,
generated registry, credential, live endpoint, or UI-owned source file is changed.
The seven preserved local UI/docs worktree entries remain separate and unstaged.
ADR-0131 remains reserved by open UI PR #66; ADR-0132 and the preceding PR #67
source evidence are not rewritten. This increment uses ADR-0133.

## BAB 28.13.2 — correctness review

- The valid code-64 fixture is encoded with `encode_bad_msg_notification`, encrypted
  and decrypted by the existing mock-server record helpers, and received through
  `SessionOwner::receive_service_record`. The test checks `ReplayDecision::Accepted`,
  no ACK, and no automatic batch.
- `decode_bad_msg_notification` must return the original notification. The existing
  planner must return `BadMessageAction::SplitContainerAndResendOnce`.
- `ResendBudget::for_bad_message` must start with one attempt. The first explicit
  `consume` succeeds, the remaining count becomes zero, and the second consume
  returns `ServiceError::RetryLimitExceeded`. This checks the bounded caller-owned
  budget without performing a resend.
- The code-17 fixture checks `BadMessageAction::SynchronizeTimeAndNewSession` and
  verifies that the resend-budget constructor rejects the action with
  `InvalidConfiguration`. No session replacement method is called.
- The code-999 fixture is preserved by the codec but must be rejected by service
  validation as `UnsupportedBadMessageCode(999)`. The before/after tuple includes
  session ID, replay length, pending ACK length, clock offset, client message-ID
  state, and outgoing content count, so a partial receive commit cannot pass the
  test unnoticed.

## BAB 28.13.3 — security and failure review

- The fixed key and padding are test fixtures only. No credential, OS RNG, socket,
  DNS, real DC, authentication handshake, storage, or production key management is
  used or claimed.
- The test reuses the existing notification codec, service policy, planner, and
  resend budget. It does not introduce a second production error or retry
  implementation.
- Unsupported error codes fail closed during service-body validation. The test
  checks the complete relevant session state rather than assuming that rejection
  is harmless.
- Planning and budget consumption are caller-owned assertions. The test does not
  claim container splitting, exactly-once delivery, automatic retry, session reset,
  connection replacement, durable recovery, or end-to-end network safety.

## BAB 28.13.4 — static verification and remaining gates

`git diff --check` and static import/layout review are editing checks only. WASM
formatting, if used, is an editing aid rather than CI or test evidence. No local
native Rust build, Clippy, test, Android cross-build, live Test DC, physical-device
verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is
made.

The complete source and documentation were reviewed before triggering one
consolidated exact-head `ci-core`, `ci-android-ffi`, and `ci-android-apk` batch.
Read-back confirmed that source SHA `19eb251887a73bee8cfdcaf1a9add7b2ebbad3a3`
had SUCCESS for core run `53119141346` (jobs `164490187823`, `164490187619`, and
`164490187796`), FFI run `53119143768` (job `164490194870`), and APK run
`53119146182` (job `164490202776`). APK annotations confirmed `CI-EVIDENCE`,
`VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`. Results from earlier heads
are not inherited, and a documentation-only `[skip ci]` follow-up does not receive
inherited CI evidence.

Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Full
bad-message recovery integration, constructor-by-constructor coverage, recursive
wrapper/application dispatch, durable production storage/key management, `stg-net`,
Lab/probe/core/FFI integration, and independent live/device/release gates remain
open. Any future PR merge requires a new explicit **Continue**.
