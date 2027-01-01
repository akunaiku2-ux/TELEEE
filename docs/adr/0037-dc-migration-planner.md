# ADR 0037 — Bounded DC migration planner

Status: G1 source checkpoint. The exact-head CI evidence and merge state are
maintained in the corresponding PR and Status Board; this ADR does not assert a
CI result before that evidence exists. No live Test DC, physical-device, release,
G1-completion, or `core-wave1-ready` claim is made.

Date: 2026-12-29 UTC.

## Context

BAB 10.1 of `docs/prompts/PROMPT-AGENT-CORE.md` requires migration handling for
`PHONE_MIGRATE_X`, `NETWORK_MIGRATE_X`, `USER_MIGRATE_X`, `FILE_MIGRATE_X`, and
`auth.loginTokenMigrateTo(dc_id, token)`. It also requires the first request on a
new connection/key to be wrapped in `invokeWithLayer(TL_LAYER, initConnection(...))`,
separate user/bot session handling, and a bounded migration chain.

`stg-net` already owns logical `DcId` values and signed `DcWireId` transformations.
`stg-wire::rpc` already classifies an RPC error into a base name and numeric
parameter. The missing piece was a deterministic planner between those layers;
there was no socket, DNS, migration state machine, or QR-token migration policy.

## Decision

Add `rust/stg-net/src/migration.rs` and export it from `stg-net` without changing
dependencies, the lockfile, schemas, workflows, or UI-owned paths.

1. `MigrationPlanner` stores only the current logical DC, a fixed-size visited
   chain, and a caller-supplied nonzero init-connection layer. `MAX_MIGRATION_HOPS`
   is **3**, an explicit local anti-livelock bound rather than a Telegram constant.
   A longer recovery requires a new reviewed planner; it is not silently allowed.
2. `plan_rpc_migration` accepts the already-classified base name (`PHONE`,
   `NETWORK`, `USER`, or `FILE`) and numeric parameter. It does not parse raw error
   strings again. The target must be logical DC 1 through 5 and inherits the
   current production/Test profile. Unknown names, invalid targets, same-DC
   responses, profile mixing, repeated targets, and exhausted chains fail closed
   without advancing the planner.
3. Each `MigrationPlan` is an immutable snapshot containing the kind, owner, source
   and target DC, hop number, session policy, init-connection layer, signed
   Obfuscated2 wire ID, and separate key-exchange ID. The test offset is applied
   exactly once by `DcWireId::plain_obfuscated_handshake`; callers must not apply
   it a second time. `requires_init_connection()` is always true, but this is only
   a requirement marker, not a claim that an RPC was encoded or sent.
4. User RPC migrations produce `ExportImportAuthorization`; bot RPC migrations
   produce `SeparateBotSession`. QR login-token migration is user-only and produces
   `ImportLoginToken`. Bot use of a user login token is rejected.
5. `plan_login_token_migration` borrows the token instead of copying it. The local
   resource bound is 1024 bytes, explicitly not a claimed server limit. Empty and
   oversized tokens are rejected. `LoginTokenMigration` has no `Clone` implementation
   and its `Debug` output redacts the token. The caller retains ownership and
   zeroization responsibilities after TL encoding.
6. The planner does not invent `initConnection` device, OS, application, language,
   proxy, or query fields. Those values must be supplied honestly by the
   application owner. Actual export/import authorization, bot session creation,
   QR token encoding, and the `invokeWithLayer` RPC wrapper remain transport/RPC
   integration work; this increment supplies their deterministic planning inputs.

## Alternatives and trade-offs

- Parsing raw migration strings again in `stg-net` was rejected because it would
  duplicate `stg-wire` classification and create divergent acceptance behavior.
- Automatic socket reconnection or migration was rejected because this module has
  no network or session owner and must not perform side effects.
- A fixed-size visited array was chosen over an unbounded queue. It bounds memory
  and makes loop/exhaustion tests deterministic, at the cost of requiring a new
  planner for a longer chain.
- A borrowed token avoids secret copies and allocation. The trade-off is that the
  caller must keep the buffer alive and zeroize it; the type deliberately does not
  pretend to own that responsibility.

## Deterministic verification written with the code

Unit tests cover all four RPC families; production and Test DC values; one-offset
wire/key-exchange transformations; user and bot session policies; user-only QR
migration; borrowed token access and redaction; empty/oversized tokens; unknown
names; zero, excessive, and overflowing targets; same-DC responses; profile mixing;
invalid layers; repeated-target loops; hop exhaustion; and before/after planner
snapshots proving rejected steps do not partially advance state.

## Verification boundary and remaining gates

Static source review, delimiter review, and `git diff --check` are editing checks
only. No local native Rust build, Clippy, test, Android cross-build, socket, DNS,
live Test DC, physical-device verification, tag, release, or G1 completion is
claimed by this ADR. Exact-head `ci-core`, `ci-android-ffi`, and `ci-android-apk`
results must be recorded in the PR/Status Board before merge.

Actual RPC encoding and transport integration, auth-key/PFS/SRP, durable session
state, live socket/DC/DNS behavior, Lab/probe/core/FFI integration, and independently
approved live/device/release gates remain open. Live Test DC requires
`STG_TEST_DC_ONLY=1` plus separate explicit approval.
