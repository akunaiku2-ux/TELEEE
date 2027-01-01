# Self-review BAB 28.12 — mock-server ACK/replay composition

**Status: test-only implementation, ADR-0132, and this review were written before
CI. Source head `5239005f8e5bb92f173bea08d2cda3575117516a` has exact-head GitHub
Actions SUCCESS for core, Android FFI, and Android APK; the documentation-only
follow-up does not inherit that result. Not G1 complete, live-verified,
physical-device verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.12.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: a test-only service-body helper and two
  deterministic ACK/replay integration tests;
- `docs/adr/0132-mock-server-ack-replay-composition.md`: scope and verification
  boundary;
- `docs/self-review-g1-mock-server-ack.md`: this BAB 28.12 static review;
- `docs/core-progress.md`: the bounded wave-boundary entry.

No production Rust module, public API, dependency, lockfile, schema, workflow,
generated registry, credential, live endpoint, or UI-owned source file is changed.
The seven preserved local UI/docs worktree entries remain separate and unstaged.
ADR-0131 is reserved by open UI PR #66 and is not edited; this increment uses
ADR-0132. PR #64's external merge is not repeated.

## BAB 28.12.2 — correctness review

- The first test constructs two encrypted server records through `MockServer`,
  decrypts them through the existing record API, and passes them to
  `SessionOwner::receive_record`. With the test owner's batch size of two, the
  first receive leaves one pending ACK and the second returns a batch containing
  exactly the two server message IDs and the expected session ID.
- The returned IDs are encoded with `encode_msgs_ack` and decoded with
  `decode_msgs_ack`, checking the existing boxed-vector codec rather than a
  duplicate test implementation. The pending queue is empty after the count
  batch is returned.
- Receiving the first record again must produce `ReplayDecision::Duplicate` and
  an independent content-related ACK decision. After the prior batch was taken,
  the duplicate queues exactly one repair ACK for that ID. This checks the
  existing replay/ACK composition without claiming another application dispatch.
- The second test uses complete service bodies accepted by the existing
  `validate_service_body` policy. `new_session_created` has three `i64` fields and
  even outer `seq_no`; its `Always` policy must produce an ACK. `ping` has its
  `i64` payload and odd outer `seq_no`; its `Never` policy must not add an ACK or
  discard the already pending service ACK.
- The flush assertions use the owner's injected nanosecond clock: just before
  2,000 ms returns no batch, and at 2,000 ms returns the pending
  `new_session_created` ID. No wall clock or network timing is involved.
- The malformed `new_session_created` fixture contains only its constructor ID.
  The test expects a service TL error and compares replay length, pending ACK
  length, clock offset, client message-ID state, and outgoing content count before
  and after the call. This checks the atomic failure boundary rather than assuming
  that a rejected body is harmless.

## BAB 28.12.3 — security and failure review

- The fixed key and padding are test fixtures only. No credential, OS RNG, socket,
  DNS, real DC, authentication handshake, storage, or production key management is
  used or claimed.
- The tests reuse the existing record, replay, ACK, service-policy, and codec
  implementations. They do not introduce a second production MTProto, ACK,
  replay, encryption, or retry implementation.
- Service-body validation happens before owner state is committed. The malformed
  body case checks all relevant state rather than weakening fail-closed behavior.
- Duplicate handling is limited to replay and ACK repair. The tests do not claim
  exactly-once delivery, automatic ACK sending, recursive dispatch, durable
  recovery, or end-to-end network safety.
- Ordinary opaque record bodies are not represented as application constructor
  coverage. Constructor-by-constructor and bad-message integration remain separate
  gates.

## BAB 28.12.4 — exact source-head verification

REST `gh run view` read-back matched source head
`5239005f8e5bb92f173bea08d2cda3575117516a` and `success` for every job:

- `ci-core` run `53117871928`: host job `164486190349` passed fmt, Clippy with
  `-D warnings`, workspace tests, G0 contract verification, and aggregation; the
  no-std job `164486190646` and deny/audit job `164486190656` also passed.
- `ci-android-ffi` run `53117871809`: job `164486189436` passed the Android
  binding build and ELF verification.
- `ci-android-apk` run `53117871789`: job `164486188831` passed; public job
  annotations confirm `CI-EVIDENCE run=53117871789 test=success lint=success
  asmDebug=success asmRelease=success`, `VERIFY PASS`, `CI-SIGN PASS`, and
  `MERGED-GATE PASS`.

The APK annotations retain ten Kotlin lint diagnostics in UI-owned files and one
Node.js 20 deprecation warning. Those nonfatal diagnostics were not edited in this
CORE-only increment. Earlier-head results and PR mergeability are not inherited.

## BAB 28.12.5 — static verification and remaining gates

`git diff --check` and a lexical import-order check are static editing checks only.
WASM formatting was used only as an editing aid and is not CI or test evidence. No
local native Rust build, Clippy, test, Android cross-build, live Test DC,
physical-device verification, tag, release, merge, G1 completion, or
`core-wave1-ready` claim is made.

The complete source and documentation were reviewed before the consolidated
`ci-core`, `ci-android-ffi`, and `ci-android-apk` batch. The actual source SHA and
all job results were read back; results from PR #64 or any earlier head are not
inherited. A documentation-only `[skip ci]` follow-up does not receive inherited
CI evidence.

Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval.
Constructor-by-constructor coverage, recursive wrapper/application dispatch,
bad-message recovery integration, durable production storage/key management,
`stg-net`, Lab/probe/core/FFI integration, and independent live/device/release
gates remain open. Any future PR merge requires a new explicit **Continue**.
