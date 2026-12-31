# Self-review BAB 28 — service body validation and atomic receive (non-live)

**Status: CODE + DETERMINISTIC TESTS + STATIC REVIEW; remote exact-head CI is required. Not G1 complete, live-verified, physical-device verified, released, merged, or `core-wave1-ready`.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.
This review covers `rust/stg-wire/src/service_body.rs`, the receive transaction in
`session.rs`, the small `Clone`/error additions in `mtproto.rs` and `service.rs`,
the module export, deterministic tests, ADR-0033 addendum, and progress notes.
It is not a local Rust build, test run, or live Test DC result.

## BAB 28.7.1 — scope and dependency review

Changed CORE inputs:

- `rust/stg-wire/src/service_body.rs`: new bounded, fail-closed service-body
  validator and its deterministic tests.
- `rust/stg-wire/src/session.rs`: service body validation before receive
  mutation and clone/commit receive transaction; valid service fixtures in the
  existing tests; malformed-body and replay-failure atomicity tests.
- `rust/stg-wire/src/mtproto.rs`: `Clone` for `ReplayTracker` only.
- `rust/stg-wire/src/service.rs`: `Clone` for `AckBatcher`, plus body/protocol
  error variants and conversions. Existing constructor policy, seq_no, ACK
  batching, bad-message planning, resend budget, and replay algorithms are not
  redefined.
- `rust/stg-wire/src/lib.rs`: exports the new module.
- `docs/adr/0033-sans-io-session-owner.md`, this review, and
  `docs/core-progress.md`: current decisions and honest status.

No dependency, lockfile, schema, workflow, Android, UI-owned, storage, or network
file is changed by this increment. The crate remains `#![no_std]`; production
code uses `core`/existing bounded codecs and does not add I/O, ambient time,
RNG, socket, DNS, async runtime, auth-key, PFS/SRP, Lab, probe, core/FFI login,
or live-probe behavior.

No local Cargo/Rustc compilation, Clippy, Android cross-compilation,
physical-device test, or live Test DC probe was run. WASM rustfmt was used only
as a parser/formatter editing aid; `git diff --check` is static evidence.
Remote exact-head CI is required before any CI PASSED claim for the relevant
SHA.

## BAB 28.7.2 — correctness review

- `validate_service_body` checks the body constructor against the constructor
  ID supplied by the caller, rejects short/unaligned/oversized bodies, decodes
  every constructor in the existing 27-entry service policy table, and requires
  complete consumption of fixed/service fields. Unknown constructors fail
  closed rather than being silently treated as opaque service messages.
- Existing manual decoders are reused for ID vectors, bad-message notifications,
  `rpc_result`, `msg_copy`, containers, and gzip. The new fixed-field readers
  cover the remaining service constructors. ID vectors and future-salt vectors
  have explicit element/count/feasibility bounds; no attacker-controlled vector
  capacity is preallocated by the new readers.
- Container and gzip paths use the existing MTProto bounded decoders and
  outer-header validators. Gzip decompression retains the existing 32 MiB
  incremental limit and container limits. Bad-message/salt validators reuse the
  existing action planners; calling `plan_bad_server_salt(..., false)` only
  validates the notification and does not authorize a salt update.
- `SessionOwner::receive_service_record` runs metadata validation, incoming
  ACK-policy validation, and service-body validation before observing the
  server clock. `receive` then performs clock observation, synchronized-window
  validation, replay observation, and ACK update on clones. The original owner
  is assigned only after every step succeeds. Thus malformed bodies, invalid
  windows, replay `TooOld`, and late ACK errors do not partially commit owner
  state.
- The successful receive order is unchanged: a verified first record can still
  bootstrap the clock, reordered unseen IDs are accepted once without global
  receipt monotonicity, and duplicates can repair lost ACKs. The deliberate
  behavior change is limited to error atomicity: a rejected record no longer
  leaves a clock observation behind. This supersedes the corresponding historical
  statement in the original BAB 28 review and is recorded in ADR-0033's addendum.
- Tests use valid `new_session_created` and `ping` bodies instead of the former
  dummy four-byte service body. Additional tests cover truncated fields,
  constructor mismatch, trailing bytes, vectors/future salts, container and
  gzip relationships, retry with the same ID after malformed body failure, and
  replay failure without partial state.

## BAB 28.7.3 — security and failure review

- The `DecryptedRecord` precondition remains explicit: only records produced by
  the verified decryption path may reach the owner. This increment does not
  claim to authenticate a caller-forged struct or replace msg_key/AES-KDF checks.
- Body validation is fail-closed for unknown constructors, constructor mismatch,
  truncation, trailing bytes, invalid fixed-field invariants, unsupported
  bad-message codes, and codec/limit errors. It does not silently skip a body
  because an ACK exception says `Never`.
- Nested application `Object` values in `rpc_result`, `msg_copy`, containers,
  and gzip remain opaque at this layer. Their constructor-aware validation and
  dispatch remain caller gates. This review does **not** claim end-to-end
  application constructor coverage.
- No secret, credential, authorization key, real DC value, or live endpoint is
  embedded. No socket disconnect, retry, cancellation, session reset, salt
  update, or resend is performed. Clone/commit is a state-transaction mechanism,
  not a network recovery mechanism.
- The new error variants retain structured causes (`Tl`, `MtprotoError`, invalid
  constructor/body/session) without logging plaintext or sensitive values.

## BAB 28.7.4 — cleanliness and ownership review

- No `todo!`, `unimplemented!`, `dbg!`, production `unwrap`/`expect`, commented-out
  implementation, or hidden I/O was added. Tests use typed results and assertions.
- The seven pre-existing UI/docs worktree entries remain preserved separately.
  No `app-android/**` or other UI-owned file is included in this CORE patch, and
  no staged UI change is represented as CORE work.
- No schema registry, workflow, dependency manifest, lockfile, release tag, or
  contract tag is changed. No merge is authorized by this review.

## BAB 28.7.5 — verification and remaining gates

Code, deterministic tests, ADR addendum, this BAB 28 review, and progress notes
were written before the consolidated remote CI batch. The final source was parsed/
formatted with WASM rustfmt and checked with `git diff --check`; these are not
Rust compilation or test evidence.

The initial `5070cfe` core run `53033677099` failed because the new module omitted
the `MSGS_ACK_CONSTRUCTOR_ID` import; the resulting unreachable-match warnings and
E0425 errors are repair history, not a passing result. Repair `10e863f` imported it
from `service`, but core run `53034278382` then correctly reported E0603 because the
constant is defined in `mtproto` and is not publicly re-exported by `service`.
The next repair imports it from `mtproto`; both failed runs remain history. FFI
`53033676937` and `53034278368` succeeded on their respective earlier heads, while
APK `53033676961` was cancelled by the later batch. None is inherited as evidence
for the next repair SHA. Core run `53034678968` then compiled, but two session
tests failed with `Record(InvalidPadding)` because their service fixtures reused
12-byte padding for different body lengths. The fixture helper now derives padding
with `padding_len_for(body.len(), 0)`; record validation was not relaxed. The
following compile check also caught four missing `?` operators at the new
`service_record` call sites; those are now propagated explicitly. Core run
`53035174413` and all earlier failed/cancelled runs remain repair history, not
evidence for the next SHA.

The exact-head remote CI batch and its actual job/run conclusions must be recorded
in PR #47 and Status Board #2 after dispatch. A green run for another SHA is not
evidence for this head. APK `CI-EVIDENCE` annotation-level and existing UI/Node.js
warning caveats must be preserved rather than described as a clean evidence review.

Still open: application/nested Object dispatch, durable production pending-request/
body storage and encryption/key management, session traits, `stg-net` connection/
multiplexer/pool/migration/login/retry/proxy paths, Lab/probe/core/FFI surfaces,
deterministic mock-server end-to-end tests, and independent physical-device/live/
release gates. Live Test DC requires `STG_TEST_DC_ONLY=1` plus separate explicit
approval. No local native build/test, live Test DC, physical-device verification,
tag, release, merge, G1-completion, or `core-wave1-ready` claim is authorized.
