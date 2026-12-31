# Self-review BAB 28 — Sans-I/O session owner (non-live)

**Status: static review complete; CI PASSED on repair code head `cf47ce549c5eed061dfdd85527a2484735f2fc60`. Documentation-only checkpoint follows. Not G1 complete, live-verified, physical-device verified, released, or `core-wave1-ready`.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.
This review covers `rust/stg-wire/src/session.rs`, the metadata/nanosecond additions in
`record.rs` and `message_id.rs`, the export, deterministic tests, ADR-0033, and progress
notes. It is not a local Rust build, test run, or live Test DC result.

## BAB 28.1 — scope and dependency review

Changed CORE inputs:

- `rust/stg-wire/src/session.rs`: new single-session Sans-I/O owner composing existing
  allocators, `ServerTime`, outgoing sequence numbers, replay, and ACK batching.
- `rust/stg-wire/src/record.rs`: `validate_received_record_metadata` separates
  non-mutating metadata checks; `validate_received_record_at_nanos` adds a
  nanosecond receive path while the seconds API remains present.
- `rust/stg-wire/src/message_id.rs`: `validate_server_message_id_nanos` adds the
  corresponding nanosecond window validator; the existing seconds validator keeps
  its original validation order.
- `rust/stg-wire/src/lib.rs`: exports `session`.
- `docs/adr/0033-sans-io-session-owner.md`, this review, `docs/core-progress.md`, and
  `docs/mtproto-spec-notes.md`: decisions and honest status.

No dependency or lockfile change is needed. The crate remains `#![no_std]`; production
code uses `core::fmt` and existing crate types. Tests use `alloc::vec`. No socket, DNS,
future, async runtime, Android `cfg`, auth-key, PFS/SRP, `SessionStore`, Lab, probe,
core/FFI login, or live-probe code is added. The existing `stg-lab` storage adapter is
unchanged, and no `stg-wire` dependency was added to Lab.

No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device
test, or live Test DC probe was run. WASM rustfmt was used only as a parser/formatter
editing aid; `git diff --check` is static evidence. Remote exact-head CI is required
before any CI PASSED claim for the relevant SHA.

## BAB 28.2 — correctness review

- `SessionOwner` owns one session and does not implicitly reset counters, replay, or
  pending ACKs. A new session requires caller reconciliation and a new owner. The
  existing client allocator and constructor policy table are reused, not redefined.
- Client outgoing allocation uses `ServerTime::server_now(local_now)`, matching the
  pinned gotd default ID source. Local time is an input to offset calculation, not an
  uninitialized-clock fallback. The two small outgoing counters are cloned and committed
  only after both msg_id and seq_no allocation succeed; unknown, ambiguous, unverified,
  wrong-parity, invalid-time, and overflow failures leave the original counters intact.
- The server allocator remains separate and is explicitly documented for deterministic
  mock-server use. It cannot allocate a client-kind ID and does not alter client seq_no
  or client msg_id state.
- Receive metadata is checked before clock observation. The owner then follows the
  pinned gotd order: observe server time, check the synchronized window, observe replay,
  and queue ACK. A first verified record can bootstrap an uninitialized clock; this is
  deliberately not represented as authentication of an arbitrary packet.
- The new nanosecond APIs avoid truncating `ServerTime` to whole seconds. The old seconds
  APIs remain available and retain their prior behavior. Window arithmetic remains
  checked and inclusive at `[-300s,+30s]`; invalid types/times and overflow fail closed.
- Replay duplicates are not dispatched again, while parity-based ACK remains independent
  so a lost ACK can be repaired. Service `Always`/`Never`/`Parity` exceptions are applied
  through `AckBatcher::push_service`; unknown and unverified policies fail before clock
  or replay mutation. Reordered unseen IDs are accepted once without global receipt
  monotonicity, and the bounded replay window is exercised beyond 500 retained IDs.
- ACK count/time thresholds and session-tagged batches are composed through the existing
  `AckBatcher`. The caller must send or explicitly discard returned batches and must
  provide a monotonic local clock for flush intervals.

## BAB 28.3 — security and failure review

- The `DecryptedRecord` precondition is explicit: only records produced by the verified
  decryption path may reach the owner. Metadata validation does not authenticate a
  caller-forged struct, and the owner does not claim to replace auth-key/msg_key checks.
- Session, direction, message ID, sequence number, body length, and padding are checked
  before any owner mutation. Unknown/unverified service constructors are rejected before
  clock/replay changes. No plaintext, downgrade, ambient RNG, or silent local-time path
  is introduced.
- Clock observation can commit before window/replay rejection, matching the reference
  order; an error still means no dispatch authorization. Existing replay/ACK primitive
  error behavior is not represented as a transactional rollback of the whole owner.
  Callers must fail closed on every returned error.
- Body constructors are not decoded or dispatched by this increment. The service receive
  API composes metadata/ACK policy only; body validation remains a caller gate and is not
  claimed as end-to-end unknown-constructor coverage.
- No secret, credential, authorization key, real DC value, or live endpoint is embedded.
  No socket disconnect, retry, cancellation, session reset, salt update, or resend is
  performed. Those remain Issue #9 gates.

## BAB 28.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, commented-out
  implementation, or hidden I/O was added. Tests use typed results and assertions.
- The seven pre-existing UI/docs worktree entries remain preserved separately. No
  `app-android/**` or other UI-owned file is included in this CORE patch, and no staged
  UI change is represented as CORE work.
- No schema registry, workflow, dependency manifest, lockfile, release tag, or contract
  tag is changed. No merge is authorized by this review.

## Repair-head static review — initial CI diagnostics

The first exact-head batch (`52980088186`) failed on core host aggregation and pure
`no_std`; FFI `52980088180` and APK `52980088320` succeeded. The remote annotations
identified three source defects: a test-only `NANOS_PER_SECOND` import in production,
an invalid `Copy` derive on `SessionReceive` (its ACK batch contains a `Vec`), and a
`seqno` shadowing error in outgoing state assignment. The repair moves the test import,
removes only the invalid derive, and keeps separate `seqno_state`/`seqno` bindings.
No protocol behavior was changed by these compile repairs. The repair head then received
one consolidated remote CI batch; its results are recorded in BAB 28.5. The failed initial
run is history, not success evidence.

## BAB 28.5 — process and next batch

Code, deterministic tests, ADR, this BAB 28 static review, and progress/spec notes were
written before the consolidated remote CI batch. The final source was parsed/formatted
with WASM rustfmt and checked with `git diff --check`; these are not Rust compilation or
test evidence.

Repair code head `cf47ce549c5eed061dfdd85527a2484735f2fc60` has this remote evidence:

| workflow | run | result |
|---|---:|---|
| `ci-core` | `52980686891` | SUCCESS (host `164038835531`, supply-chain `164038835071`, no_std `164038835633`) |
| `ci-android-ffi` | `52980690266` | SUCCESS (job `164038845961`) |
| `ci-android-apk` | `52980759993` | SUCCESS (job `164039077790`; `CI-EVIDENCE` annotation caveat retained) |

The initial head `26b0048…` failed core compilation; its failed run is repair history.
APK runs `52980694219` and `52980711264` were cancelled dispatch attempts and are not
evidence. The following documentation-only `[skip ci]` checkpoint does not inherit a
result for its own SHA; final documentation-head evidence is tracked in PR #36 and
Status Board #2.

Live Test DC still requires `STG_TEST_DC_ONLY=1` plus separate explicit approval.
Physical-device, release, G1 completion, and `core-wave1-ready` remain unestablished.
Any future active-session PR merge requires a new explicit **Continue**.
