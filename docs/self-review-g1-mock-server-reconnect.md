# Self-review BAB 28.11 — mock-server reconnect/retry composition

**Status: test-only implementation, ADR-0130, and this review were written before
CI. Source head `f342eeff85aaf4aaf99507aeccd1c35e14d57676` has exact-head GitHub
Actions SUCCESS for core, Android FFI, and Android APK; the documentation-only
follow-up does not inherit that result. Not G1 complete, live-verified,
physical-device verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.11.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: two deterministic reconnect/retry
  regression tests and test-only client record helpers;
- `docs/adr/0130-mock-server-reconnect-retry.md`: scope and verification boundary;
- this BAB 28.11 static review.

No production Rust module, public API, dependency, lockfile, schema, workflow,
generated registry, credential, live endpoint, or UI-owned source file is changed.
The seven preserved local UI/docs worktree entries remain separate and unstaged.
ADR-0127 and ADR-0128 are left to the PR #63 coordination lane; this increment
uses ADR-0130 and does not edit existing ADR files.

## BAB 28.11.2 — correctness review

- The idempotent test allocates an initial API RPC header from a seeded
  `SessionOwner`, encrypts and decrypts the client record with the existing record
  APIs, and records the initial send. It then checks that `plan_disconnect`
  returns `ResendRequired` without granting permission to send.
- An unauthorized `mark_sent` is rejected. The test explicitly authorizes one
  retry, obtains fresh headers, verifies a strictly newer client `msg_id`, records
  the second attempt, and checks the bounded attempt-exhaustion plan.
- The old response correlation is exercised through the atomic
  `SessionOwner::receive_rpc_response` path after retry. `RequestMsgIdMismatch`
  must leave the original owner replay/ACK/clock/allocation state, registry, and
  tracker unchanged. Explicit unregister/register then allows the current
  correlation to commit and transition the request to `Answered`.
- The non-idempotent test retains one stable `random_id` across an initial send
  and an authorized retry. It checks `ReconcileRandomId` before retry,
  `NotFound` followed by `ResendRequired`, consumption/reset of that outcome after
  a successful attempt, and a subsequent `Found`/`HoldForAnswer` decision that
  forbids another blind retransmission.
- The tests reuse the existing codecs, policies, tracker, planner, registry, and
  owner. They do not introduce a second production MTProto, gzip, encryption,
  replay, response-correlation, or retry implementation.

## BAB 28.11.3 — security and failure review

- The test key and padding are fixed fixtures only. No credential, OS RNG, socket,
  DNS, real DC, authentication handshake, storage, or production key management is
  used or claimed.
- A disconnect plan is not an authorization. The tests explicitly require
  `authorize_retry`, fresh owner headers, and a successful caller-recorded send.
  No automatic retransmission, connection replacement, or session migration is
  added.
- Non-idempotent writes fail closed until the caller supplies an explicit
  reconciliation outcome with the retained `random_id`. `Found` cannot be weakened
  into a blind resend, and a successful retry requires a fresh outcome on the next
  attempt.
- Stale response correlation is rejected before the atomic composition commits.
  The test checks owner, registry, and tracker state rather than assuming that a
  failed response is harmless.
- Reconciliation outcomes are direct deterministic caller assertions, not evidence
  of a server lookup. The tests do not claim exactly-once delivery, durable recovery,
  or end-to-end retry safety.

## BAB 28.11.4 — repair review

The first source checkpoint `2f5481ff9d0c39fbbc1dd26c1164c98be4be8096` was not
accepted as CI evidence. Core run `53109303298` failed at the aggregate host gate:
its annotations report an `unused_mut` Clippy error at the new non-idempotent test
and a rustfmt import-order difference. The repair changes only the unnecessary
`mut` and the import order. FFI run `53109303287` and APK run `53109303343` were
successful on that head, but are explicitly retained as repair history rather than
as evidence for the repaired SHA. The repaired source requires a new exact-head
batch and read-back.

## BAB 28.11.5 — exact repaired-source verification

The repaired source head `f342eeff85aaf4aaf99507aeccd1c35e14d57676` passed the
complete exact-head batch. REST `gh run view` read-back matched that SHA and
SUCCESS for all jobs:

- `ci-core` run `53109966259`: host job `164461499013` passed fmt, Clippy with
  `-D warnings`, workspace tests, G0 contract verification, and aggregation;
  the no-std and deny/audit jobs also passed.
- `ci-android-ffi` run `53109966134`: job `164461497529` passed the Android
  binding build and ELF verification.
- `ci-android-apk` run `53109966151`: job `164461497915` passed; public job
  annotations confirm `CI-EVIDENCE run=53109966151 test=success lint=success
  asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and
  `MERGED-GATE PASS`.

The APK annotations retain ten pre-existing Kotlin lint warnings and one Node.js
20 deprecation warning. Those nonfatal warnings are not edited in this CORE-only
increment. Earlier-head results and PR #64 mergeability are not inherited.

## BAB 28.11.6 — verification and remaining gates

The complete test additions, ADR-0130, and this review were written before
triggering CI. WASM rustfmt and `git diff --check` are static/editing checks only,
not native Rust compilation or test evidence. The CI results above are remote,
exact-source-head evidence only. No local native Rust build, Clippy, test,
Android cross-build, live Test DC, physical-device verification, tag, release,
merge, G1 completion, or `core-wave1-ready` claim is made.

A documentation-only `[skip ci]` checkpoint follows these results and receives no
CI inheritance. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit
approval. Broader replay/ACK integration, recursive wrapper/application dispatch,
constructor-by-constructor coverage, durable production storage/key management,
`stg-net`, Lab/probe/core/FFI integration, and independent live/device/release
gates remain open. Any future PR merge requires a new explicit **Continue**.
