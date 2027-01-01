# Self-review BAB 28.14 — mock-server bad-server-salt composition

**Status: test-only implementation, ADR-0135, and this review were written before
CI. No exact-head CI result is claimed for this checkpoint. Not G1 complete,
live-verified, physical-device verified, released, merged, or
`core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.14.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: one deterministic bad-server-salt
  integration test using the existing fixed-key harness;
- `docs/adr/0135-mock-server-bad-server-salt.md`: scope and verification boundary;
- `docs/self-review-g1-mock-server-bad-server-salt.md`: this BAB 28.14 static review;
- `docs/core-progress.md`: the bounded wave-boundary entry.

No production Rust module, public API, dependency, lockfile, schema, workflow,
generated registry, credential, live endpoint, or UI-owned source file is changed.
The seven preserved local UI/docs worktree entries remain separate and unstaged.
ADR-0134 is reserved by open UI PR #69; ADR-0133 and the merged PR #67 evidence
are not rewritten. This increment uses ADR-0135.

## BAB 28.14.2 — correctness review

- The valid code-48 fixture is encoded with `encode_bad_server_salt`, encrypted
  and decrypted by the existing mock-server record helpers, and received through
  `SessionOwner::receive_service_record`. The test checks `ReplayDecision::Accepted`,
  no ACK, and no automatic batch.
- `decode_bad_server_salt` must return the original notification. The existing
  planner must return `BadServerSaltAction::Ignore` when the caller supplies
  `was_sent_recently = false`.
- With `was_sent_recently = true`, the planner must return
  `BadServerSaltAction::UpdateSaltAndResend(99)`. This checks only the returned
  plan; it does not perform a recent-send lookup, salt update, fresh-ID allocation,
  budget consumption, or resend.
- The code-20 fixture is preserved by the codec but must be rejected by service
  validation as `UnsupportedBadMessageCode(20)`. The before/after tuple includes
  session ID, replay length, pending ACK length, clock offset, client message-ID
  state, and outgoing content count, so a partial receive commit cannot pass the
  test unnoticed.

## BAB 28.14.3 — security and failure review

- The fixed key and padding are test fixtures only. No credential, OS RNG, socket,
  DNS, real DC, authentication handshake, storage, or production key management is
  used or claimed.
- The test reuses the existing notification codec, service policy, and planner. It
  does not introduce a second production error, salt registry, or retry
  implementation.
- Unsupported error codes fail closed during service-body validation. The test
  checks the complete relevant session state rather than assuming that rejection
  is harmless.
- The recent-send boolean is an explicit caller input to the existing planner.
  The test does not claim that a real lookup occurred and does not authorize an
  unsolicited salt change or automatic retry.

## BAB 28.14.4 — static verification and remaining gates

`git diff --check` and static import/layout review are editing checks only. WASM
formatting, if used, is an editing aid rather than CI or test evidence. No local
native Rust build, Clippy, test, Android cross-build, live Test DC, physical-device
verification, tag, release, merge, G1 completion, or `core-wave1-ready` claim is
made.

The complete source and documentation were reviewed before triggering one
consolidated exact-head `ci-core`, `ci-android-ffi`, and `ci-android-apk` batch.
Read-back confirmed that source SHA `f9a793764b52768c3999f8ec60db08745b943cae`
had SUCCESS for core run `53126793053` (jobs `164514116285`, `164514116528`, and
`164514116590`), FFI run `53126795167` (job `164514122644`), and APK run
`53126797465` (job `164514129684`). APK annotations confirmed `CI-EVIDENCE`,
`VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`. Results from earlier heads
are not inherited, and a documentation-only `[skip ci]` follow-up does not receive
inherited CI evidence.

Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Full
bad-message and bad-salt recovery integration, constructor-by-constructor coverage,
recursive wrapper/application dispatch, durable production storage/key management,
`stg-net`, Lab/probe/core/FFI integration, and independent live/device/release gates
remain open. Any future PR merge requires a new explicit **Continue**.
