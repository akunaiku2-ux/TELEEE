# Self-review BAB 28 — server msg_id and server time (non-live)

**Status: CI PASSED for code head `281fefeead17738a2e90b0b4cb27b4613d3cb5d3`; documentation-only checkpoint follows. Not G1 complete, live-verified, physical-device verified, released, or `core-wave1-ready`.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.
This review covers `rust/stg-wire/src/message_id.rs`, the small shared receive-time
change in `rust/stg-wire/src/record.rs`, the export in `rust/stg-wire/src/lib.rs`,
deterministic tests, ADR-0032, and the progress/spec notes. It is not a local Rust
build or a live Test DC result.

## Scope and evidence boundaries

Changed CORE source inputs:

- `rust/stg-wire/src/message_id.rs`: new no-std-compatible message type/yield,
  creation-time decoding, server monotonic allocator, `ServerTime`, and inclusive
  server receive-window policy.
- `rust/stg-wire/src/record.rs`: `validate_received_record` delegates server ID/time
  validation to the shared module and maps its typed errors. Existing replay and
  ACK code remains in place.
- `rust/stg-wire/src/lib.rs`: exports `message_id`.
- `docs/adr/0032-server-message-id-time.md`,
  `docs/self-review-g1-message-id-server-time.md`,
  `docs/adr/0024-mtproto-manual-objects.md`,
  `docs/adr/0025-mtproto-record-layer.md`, `docs/mtproto-spec-notes.md`, and
  `docs/core-progress.md`: decisions, historical-scope reconciliation, and status.

No `app-android/**`, workflow, schema registry, authorization-key handshake,
PFS/SRP, socket/DNS, Lab/probe, core/FFI login, or live-probe file is changed by the
new implementation. Existing client `MessageIdAllocator` in `service.rs` is not
modified. No dependency or lockfile change is needed.

No local Cargo/Rustc compilation, Clippy, Android cross-compilation, physical-device
test, or live Test DC probe was run. WASM rustfmt was used only as an editing aid;
the independent Python model and `git diff --check` are static evidence, not Rust
test evidence. Remote CI must verify the eventual exact code head.

## BAB 28.1 — module/dependency/trait review

- `message_id` is registered in `stg-wire/src/lib.rs`; the crate remains
  `#![no_std]` and the new module uses only `core::fmt`. It introduces no dependency,
  allocator, unsafe block, Android `cfg`, future, socket, or platform API.
- `MessageType`, `MessageIdError`, `ServerMessageIdAllocator`, and `ServerTime` have
  explicit owned/value semantics. The allocator and clock contain no borrowed
  buffers or hidden I/O. `Default` is consistent with `new` for both state types.
- `record` retains its public `SERVER_TIME_PAST_WINDOW_SECONDS` and
  `SERVER_TIME_FUTURE_WINDOW_SECONDS` names through a re-export from the shared
  module, avoiding a public API rename. `From<MessageIdError> for RecordError`
  covers every variant and maps failures to existing record error categories.
- `ServerMessageIdAllocator` is deliberately separate from the client allocator in
  `service.rs`; no shared mutable state or accidental counter reset is introduced.
- The new public functions are Sans-I/O and deterministic. Caller-provided time and
  jitter are the only inputs; no random source or clock trait is hidden.

**Compilation/formatting evidence:** WASM rustfmt successfully parsed and formatted
`message_id.rs`, `record.rs`, and `lib.rs`; `git diff --check` passed as static checks.
Remote exact-head CI on `281fefeead17738a2e90b0b4cb27b4613d3cb5d3` subsequently passed
host fmt/Clippy `-D warnings`/workspace tests, supply-chain checks, pure no_std builds,
Android FFI, and Android APK: core `52977304652`, FFI `52977304634`, APK `52977304564`.
The APK annotation caveat remains recorded; these are remote CI results, not a local
toolchain run.

## BAB 28.2 — correctness review

- Yield mapping follows the pinned gotd source: client `00`, server response `01`,
  from-server `11`; yield `2` is rejected. The gotd vector produces server response
  `0x5bbe8e4e0000e429` and from-server `0x5bbe8e4e0000e42b` from the same timestamp
  as the existing client vector `0x5bbe8e4e0000e428`.
- Creation-time decoding uses the upper 32 bits as seconds and the lower 32 bits as
  a fraction in units of `2^-32` seconds, with integer nanosecond conversion. The
  nonzero-low-word guard is retained for client IDs; server yield bits make the low
  word nonzero by construction.
- Server allocation rejects client kind, applies the low 22 jitter bits, and uses a
  bounded four-unit fallback when the candidate is not above `last`. The fallback
  preserves the requested yield and is checked for positivity, monotonicity, type,
  and nonzero low word before committing `last`. Tests cover type changes, clock
  regression, reset, and the three-step second-boundary sequence.
- `ServerTime` distinguishes an uninitialized clock from an explicitly seeded one.
  First observation replaces a seed even downward; later observations only raise it
  by more than 100 µs. Explicit reset can lower it. Errors are computed before state
  mutation, and `server_now` fails closed when no offset exists.
- The receive window is inclusive at nanosecond precision: `[-300s,+30s]`. Tests
  cover both accepted boundaries and both rejected neighbors, invalid yield/type,
  nonpositive ID, negative time, and overflow.
- Record integration calls the shared validator before `ReplayTracker::observe`.
  The existing order of session/direction checks, time validation, duplicate replay
  handling, and parity-based ACK decision is retained. The added record test accepts
  from-server yield `11`; existing duplicate/replay tests remain unchanged in
  intent. No global receipt monotonicity or constructor `seq_no` rule is added.
- Independent Python model `/tmp/teleee-message-id-model.py` passed the same vector,
  monotonic/fallback, yield, and window checks. Its initial harness empty-list error
  was corrected before the passing run; this was a model harness issue, not a Rust
  test result.

## BAB 28.3 — security review

- Unknown yield, client ID used as a server ID, nonpositive ID, zero client fraction,
  negative time, arithmetic overflow, and outside-window messages fail closed with
  typed errors. There is no plaintext/downgrade path.
- `ServerTime::new` cannot silently use the local clock. A seed is explicit trusted
  input, not an ambient clock fallback. First-observation and reset behavior follows
  the pinned gotd reference rather than inventing a new trust policy.
- Bootstrap is not presented as authentication. `observe_message`/`reset_message`
  callers must supply IDs from verified/authenticated records and must enforce time
  and replay validation before dispatch. The module does not claim that an
  unverified network packet is safe to trust.
- No secret, credential, authorization key, session identifier, real DC value, or
  live endpoint is embedded. Jitter is documented as non-secret caller input. No
  `unsafe`, debug print, logging of sensitive data, or hidden RNG is introduced.
- No socket disconnect, retry, cancellation, session failure, or resend is performed
  by this module. Those remain owner/integration gates. Record validation errors
  still require the connection owner to discard the packet/close as appropriate.

## BAB 28.4 — cleanliness/ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, or commented-out
  implementation was added in `message_id.rs`. Tests use typed results and assertions.
- The initial draft's parameter name could shadow the `message_type` function and a
  redundant test binding was removed before final formatting. The allocator fallback
  and time constants were simplified without changing the reviewed algorithm.
- No UI-owned edit is included in the CORE patch. The seven pre-existing worktree
  entries remain preserved separately; they are not staged or represented as CORE
  work. No contract tag, release, merge, or live-probe action is part of this review.
- No `SessionStore`, ACK batcher, resend budget, bad-message planner, constructor
  policy table, or replay window is redefined. Those gates remain open where Issue #9
  says they are open.

## BAB 28.5 — process and next batch

Code, tests, ADR, self-review, and progress/spec documentation were written before
the consolidated remote CI batch. The final source was formatted and statically
checked before commit. Exact code head `281fefeead17738a2e90b0b4cb27b4613d3cb5d3`
has this remote evidence:

| workflow | run | result |
|---|---:|---|
| `ci-core` | `52977304652` | SUCCESS (host `164027652238`, supply-chain `164027652218`, no_std `164027651953`) |
| `ci-android-ffi` | `52977304634` | SUCCESS (job `164027650202`) |
| `ci-android-apk` | `52977304564` | SUCCESS (job `164027652726`; annotation caveat retained) |

The following documentation-only checkpoint uses `[skip ci]`; it does not inherit
these results for its own SHA. Final documentation-head evidence is tracked in PR
#35 and Status Board #2. Any later merge requires explicit **Continue**. Live Test
DC still requires `STG_TEST_DC_ONLY=1` plus separate explicit approval;
physical-device, release, G1 completion, and `core-wave1-ready` remain unestablished.
