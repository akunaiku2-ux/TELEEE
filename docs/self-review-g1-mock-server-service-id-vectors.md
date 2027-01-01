# Self-review BAB 28.15 — mock-server service ID vectors

**Status: test-only implementation and ADR-0137 were reviewed before CI. Exact-source
CI succeeded for `8e9c229d7b0431632b369509891a7ec8f4bb758e`; this documentation-only
follow-up does not inherit CI. Not G1 complete, live-verified, physical-device
verified, released, merged, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.15.1 — scope and ownership review

Changed inputs for this increment:

- `rust/stg-wire/tests/mock_server.rs`: two deterministic tests for the existing
  `msgs_state_req` and `msg_resend_req` ID-vector codecs and receive policies;
- `docs/adr/0137-mock-server-service-id-vectors.md`: scope and verification
  boundary;
- `docs/self-review-g1-mock-server-service-id-vectors.md`: this BAB 28.15 static
  review;
- `docs/core-progress.md`: the bounded wave-boundary entry.

No production Rust module, public API, dependency, lockfile, schema, workflow,
generated registry, credential, live endpoint, or UI-owned source file is changed.
The seven preserved local UI/docs worktree entries remain separate and unstaged.
ADR-0134, ADR-0135, and the merged PR #70 evidence are historical and are not
rewritten. This increment uses ADR-0137.

## BAB 28.15.2 — correctness review

- The valid test checks the exact outer constructor, boxed
  `TL_VECTOR_CONSTRUCTOR_ID`, vector count, little-endian positive IDs, and
  decoder round-trip equality for both constructors.
- The existing outgoing policy assertions distinguish `NonContentRelated` for
  `msgs_state_req` from explicit `Either` for `msg_resend_req`. Incoming parity
  checks require even seq_no without ACK and odd seq_no with ACK; negative seq_no
  is rejected. The mock-record receive checks repeat those observations through
  `SessionOwner::receive_service_record` with a fresh owner per constructor.
- The rejection test checks a truncated three-byte direct decode, zero-ID and
  excessive-count encoder errors, and record-compatible missing-field, truncated,
  bare-vector, trailing, excessive-count, and nonpositive-ID fixtures. Both the
  standalone decoder and service-validation path assert the expected error.
- Every invalid service fixture goes through encryption/decryption and
  `receive_service_record`. The before/after snapshot includes session ID, replay
  length, pending ACK length, clock offset/observed state, client/server message
  IDs, and outgoing content count, so a partial receive commit cannot pass
  unnoticed.

## BAB 28.15.3 — security and failure review

- The fixed key, padding, IDs, and clock are deterministic test fixtures only.
  No credential, OS RNG, socket, DNS, real DC, authentication handshake, storage,
  or production key management is used or claimed.
- The tests reuse the existing bounded codecs and service policies. They do not
  introduce a second production error, retry implementation, salt registry,
  recent-send lookup, automatic recovery, or network operation.
- Malformed input fails before clock, replay, ACK, or allocation state can be
  committed. The atomic snapshot is checked after every rejected service record,
  rather than inferred from a single error result.
- Record-compatible fixtures are used for the service path because the existing
  record codec rejects bodies that are not aligned to four bytes. A three-byte
  malformed header is covered directly at the decoder boundary.

## BAB 28.15.4 — static verification and remaining gates

`git diff --check`, delimiter review, and static API/layout review are editing
checks only. No local native Rust build, Clippy, test, Android cross-build, live
Test DC, physical-device verification, tag, release, merge, G1 completion, or
`core-wave1-ready` claim is made.

The complete source and documentation were reviewed before one consolidated
exact-head `ci-core`, `ci-android-ffi`, and `ci-android-apk` batch. Read-back
confirmed that source SHA `8e9c229d7b0431632b369509891a7ec8f4bb758e` had SUCCESS
for core run `53129992080` (jobs `164524107934`, `164524107703`, and
`164524107893`), FFI run `53129992033` (job `164524104114`), and APK run
`53129992125` (job `164524104065`). The APK watch read-back included `CI-EVIDENCE`,
`VERIFY PASS`, `CI-SIGN PASS`, and `MERGED-GATE PASS`.

The earlier `ad5a2f1…` core run `53129316783` failed at rustfmt; the formatting-only
fix produced `8e9c229…`. Earlier-head results are not inherited, and this
documentation-only `[skip ci]` follow-up does not receive inherited CI evidence.

Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit approval. Full
constructor-by-constructor coverage, recovery integration, recursive wrapper and
application dispatch, durable production storage/key management, `stg-net`,
Lab/probe/core/FFI integration, and independent live/device/release gates remain
open. Any future PR merge requires a new explicit **Continue**.
