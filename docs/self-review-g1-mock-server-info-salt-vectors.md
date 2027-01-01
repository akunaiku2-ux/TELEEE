# Self-review BAB 28.16 — mock-server info and future-salt vectors

**Status: test-only implementation, ADR-0142, and this review were written before
CI. Source `9bf2ad5f81570c28fc7a7e98525cea30b519b6b4` completed core/FFI/APK
verification. This documentation-only evidence follow-up is `[skip ci]` and does
not inherit CI for its own SHA. Not G1 complete, live-verified, physical-device
verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.16.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: two deterministic tests and test-only TL
  fixtures for `msgs_all_info` and `future_salts`;
- `docs/adr/0142-mock-server-info-salt-vectors.md`: scope and verification
  boundary;
- `docs/self-review-g1-mock-server-info-salt-vectors.md`: this BAB 28.16 static
  review;
- `docs/core-progress.md`: the bounded wave-boundary entry.

No production Rust module, public API, dependency, lockfile, schema, workflow,
generated registry, credential, live endpoint, or UI-owned source file is changed.
The seven preserved local UI/docs worktree entries remain separate and unstaged.
ADR-0137 on `origin/main` is the renumbered historical service-ID-vector ADR; this
increment uses the free ADR-0142 and does not rewrite earlier evidence.

## BAB 28.16.2 — correctness review

- The valid `msgs_all_info` fixture checks the boxed vector constructor, two
  positive IDs, and the padded `"info"` string. Its 36-byte body is aligned for the
  existing record codec.
- The valid `future_salts` fixture checks the positive outer message ID and two
  bare 16-byte `future_salt` entries. Its 52-byte body is aligned; no boxed vector
  constructor is inserted.
- Both constructors must retain `SeqNoPolicy::Unverified` and
  `IncomingAckPolicy::Never`. Outgoing validation must fail closed, while valid
  odd and even incoming records must be accepted without ACK or pending ACK.
- The rejection matrix covers missing fields, truncation, incorrect vector
  framing, nonpositive IDs, excessive counts, and trailing bytes for both
  constructors. Expected errors are asserted through the complete service receive
  path, not only by inspecting fixture bytes.
- Every invalid body is record-compatible and passes through encryption/decryption.
  The before/after snapshot includes session ID, replay length, pending ACK length,
  clock offset/observed state, client/server message IDs, and outgoing content
  count, so a partial receive commit cannot pass unnoticed.

## BAB 28.16.3 — security and failure review

- The fixed key, padding, IDs, strings, and clock are deterministic test fixtures
  only. No credential, OS RNG, socket, DNS, real DC, authentication handshake,
  storage, or production key management is used or claimed.
- The tests reuse the existing bounded service validator and constructor policies.
  They do not introduce a second production codec, retry implementation, salt
  registry, recent-send lookup, automatic recovery, or network operation.
- Incorrect framing fails closed: `msgs_all_info` requires the boxed vector
  constructor, while `future_salts` requires its bare fixed-size vector. The
  boxed `future_salts` fixture is rejected rather than treated as a valid alternate
  encoding.
- Malformed input fails before clock, replay, ACK, or allocation state can be
  committed. The atomic snapshot is checked after every rejected service record.

## BAB 28.16.4 — static verification and remaining gates

`git diff --check`, delimiter review, fixture alignment review, and static API
review are editing checks only. No local native Rust build, Clippy, test, Android
cross-build, live Test DC, physical-device verification, tag, release, merge, G1
completion, or `core-wave1-ready` claim is made. CI results are recorded
separately below.

The complete source and documentation were reviewed before one consolidated
exact-head `ci-core`, `ci-android-ffi`, and `ci-android-apk` batch. Source
`9bf2ad5f81570c28fc7a7e98525cea30b519b6b4` has **SUCCESS** for core run
`53201884890`, FFI run `53201884738`, and APK run `53201884742`; job IDs and APK
annotations are recorded in ADR-0142. Results from earlier heads are not
inherited. A documentation-only `[skip ci]` follow-up does not receive inherited
CI evidence.

Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Full
constructor-by-constructor coverage, recovery integration, recursive wrapper and
application dispatch, durable production storage/key management, `stg-net`,
Lab/probe/core/FFI integration, and independent live/device/release gates remain
open. Any future PR merge requires a new explicit **Continue**.
