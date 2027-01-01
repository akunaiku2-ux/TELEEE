# ADR 0142 — Mock-server info and future-salt vector composition

Status: G1 bounded test-only source checkpoint. Two regression tests, this ADR,
BAB 28.16, and the progress entry were written before CI. No exact-head CI result
is claimed yet; a new source checkpoint requires a consolidated core/FFI/APK
batch and read-back.

## Context

Issue #9 still requires constructor-by-constructor coverage. ADR-0137 on
`origin/main` covers the earlier `msgs_state_req`/`msg_resend_req` ID-vector
increment (renumbered from ADR-0136 during the UI lane's ADR renumbering). This
increment uses the still-free ADR-0142 and does not rewrite that historical ADR.

The existing service-body validator supports `msgs_all_info` with a boxed
`Vector<long>` followed by a TL string, and `future_salts` with a bare vector of
fixed-size `future_salt` bodies. Their mock-server composition and constructor
policies have not yet been covered end to end. This increment tests those
existing boundaries without adding production APIs or behavior.

## Decision

Extend `rust/stg-wire/tests/mock_server.rs` with two deterministic tests:

- `mock_server_info_and_future_salts_valid_and_never_ack` builds aligned fixtures
  with the test-only TL `Writer`. For `msgs_all_info`, it checks the outer
  constructor, boxed vector constructor, count, positive IDs, and the padded
  `"info"` string. For `future_salts`, it checks the outer positive message ID,
  valid-since field, bare vector count, and both 16-byte salt entries. Each body
  is encrypted and decrypted through the fixed-key mock server and received through
  `SessionOwner::receive_service_record` with odd and even seq_no values.
- Both constructors retain `SeqNoPolicy::Unverified` and
  `IncomingAckPolicy::Never`. The test requires outgoing validation to fail closed
  with `UnverifiedConstructor`, while valid incoming records are accepted without
  an ACK or pending ACK regardless of parity.
- `mock_server_info_and_future_salts_reject_bad_input_atomically` exercises six
  aligned invalid fixtures per constructor: missing fields, truncated input,
  incorrect vector framing (bare for `msgs_all_info`, boxed for `future_salts`),
  nonpositive IDs, excessive vector counts, and trailing bytes. Expected service
  errors include `UnexpectedEof`, `InvalidConstructor`, `InvalidMessageId`,
  `TooManyIds`, `TooManyVectorElements`, and `TrailingBytes` as appropriate.
- Every invalid fixture goes through encryption/decryption and
  `receive_service_record`. The before/after snapshot includes session ID, replay
  length, pending ACK length, clock offset and observed flag, client/server
  message-ID state, and outgoing content count. Every rejection must leave that
  snapshot unchanged.

The tests use no socket, DNS, OS randomness, authentication handshake, storage,
live Test DC, automatic recovery, recent-send management, resend, or production
lifecycle API. Existing production modules and behavior are unchanged.

## Boundaries

This is deterministic test coverage of existing codecs and policies only. It is
not full constructor-by-constructor end-to-end coverage, recursive wrapper or
application dispatch, recovery integration, durable production storage/key
management, `stg-net`, Lab/probe/core/FFI integration, or live/device/release
verification. It does not claim exactly-once delivery, G1 completion, or
`core-wave1-ready`. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate
explicit approval; any future PR merge requires a new explicit **Continue**.

## Verification boundary

`git diff --check`, delimiter review, fixture alignment review, and static API
review are editing checks only. No local native Rust build, Clippy, test, Android
cross-build, live Test DC, physical-device verification, tag, release, merge, G1
completion, or `core-wave1-ready` claim is made by this ADR. Complete source and
documentation must be reviewed before one consolidated exact-head `ci-core`,
`ci-android-ffi`, and `ci-android-apk` batch. Results from earlier heads are not
inherited.

## Exact-source-head verification

Pending. No source SHA, workflow run, job, or CI success is claimed for this
checkpoint yet. A documentation-only follow-up will record read-back results only
after the exact source head has completed the consolidated batch.

## Remaining gates

Full constructor-by-constructor coverage, recovery integration, recursive wrapper
and application dispatch, durable production storage/key management, `stg-net`,
Lab/probe/core/FFI integration, and independently approved live/device/release
gates remain open.
