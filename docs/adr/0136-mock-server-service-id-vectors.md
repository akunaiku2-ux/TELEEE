# ADR 0136 — Mock-server service ID vector codecs and policies

Status: G1 bounded test-only source checkpoint. Two regression tests, this ADR,
BAB 28.15, and the progress entry were written before CI. No exact-head CI result
is claimed yet; a new source checkpoint requires a consolidated core/FFI/APK
batch and read-back.

## Context

Issue #9 still requires constructor-by-constructor coverage. The existing shared
`encode_id_vector`/`decode_id_vector` implementation is used by `msgs_ack`,
`msgs_state_req`, and `msg_resend_req`; its boxed `Vector<long>` framing and
positive-ID bound are existing production behavior. The mock-server harness had
coverage for other service constructors, but not an end-to-end regression test
for these two ID-vector constructors and their receive policies.

PR #70 was merged at merge commit
`c16b94f4f10e528830a4d216814fe02dd1da9c6c`. Its bad-server-salt evidence is
historical and is not rewritten. ADR-0134 and ADR-0135 belong to earlier
increments; this CORE increment uses ADR-0136 and BAB 28.15. No UI-owned path is
edited.

## Decision

Extend `rust/stg-wire/tests/mock_server.rs` with two deterministic tests:

- `mock_server_service_id_vectors_round_trip_and_policies` checks both
  `msgs_state_req` and `msg_resend_req`. For each constructor it encodes positive
  IDs `[4, 8, 12]`, checks the outer constructor, the boxed TL vector constructor,
  the vector count, each little-endian `i64`, and decoder round-trip equality.
  It checks the existing outgoing policies (`NonContentRelated` for
  `msgs_state_req`, explicit `Either` for `msg_resend_req`) and incoming parity
  ACK policy. Even seq_no is accepted without an ACK; odd seq_no is accepted with
  an ACK and one pending ACK on a fresh owner. Negative incoming seq_no fails
  closed. Each record is encrypted and decrypted by the fixed-key mock-server
  helpers before it reaches `SessionOwner::receive_service_record`.
- `mock_server_service_id_vectors_reject_bad_input_atomically` checks direct
  decoder rejection of a truncated three-byte header and encoder rejection of a
  zero ID and more than `MAX_SERVICE_IDS` IDs. It then exercises record-compatible
  malformed/missing-field, truncated-ID, bare-vector, trailing-byte, excessive-count,
  and nonpositive-ID bodies for both constructors. The standalone decoder and
  service-validation path must return the expected error for each case.

Every invalid service fixture is encrypted and decrypted through the mock server
and passed to `receive_service_record` with an even seq_no. The test compares a
before/after snapshot containing session ID, replay length, pending ACK length,
server-clock offset and observed flag, client/server message-ID state, and outgoing
content count. Rejection must leave the complete snapshot unchanged.

The tests use no socket, DNS, OS randomness, authentication handshake, storage,
live Test DC, automatic recovery, recent-send management, resend, or production
lifecycle API. Existing production modules and behavior are unchanged.

## Boundaries

This is deterministic test coverage of existing codecs and policies only. It is
not full constructor-by-constructor end-to-end coverage, recovery integration,
recursive wrapper/application dispatch, durable production storage/key
management, `stg-net`, Lab/probe/core/FFI integration, or live/device/release
verification. It does not claim exactly-once delivery, G1 completion, or
`core-wave1-ready`. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate
explicit approval; any future PR merge requires a new explicit **Continue**.

## Verification boundary

`git diff --check`, delimiter review, and static API/layout review are editing
checks only. No local native Rust build, Clippy, test, Android cross-build, live
Test DC, physical-device verification, tag, release, merge, G1 completion, or
`core-wave1-ready` claim is made by this ADR. Complete source and documentation
must be reviewed before one consolidated exact-head `ci-core`, `ci-android-ffi`,
and `ci-android-apk` batch. Results from earlier heads are not inherited.

## Exact-source-head verification

Pending. No source SHA, workflow run, job, or CI success is claimed for this
checkpoint yet. A documentation-only follow-up will record read-back results only
after the exact source head has completed the consolidated batch.

## Remaining gates

Full constructor-by-constructor coverage, recovery integration, recursive wrapper
and application dispatch, durable production storage/key management, `stg-net`,
Lab/probe/core/FFI integration, and independently approved live/device/release
gates remain open.
