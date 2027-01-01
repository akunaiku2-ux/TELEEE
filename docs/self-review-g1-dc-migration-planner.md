# Self-review BAB 28.17 — bounded DC migration planner

**Status: source checkpoint; static review completed before the consolidated CI
batch. Exact-head CI evidence is tracked in the corresponding PR and Status Board.
This review does not claim a local build, live verification, release, merge, G1
completion, or `core-wave1-ready`.**

Branch: `arena/1214e927-teleee`.

## BAB 28.17.1 — scope and ownership

Changed inputs for this increment:

- `rust/stg-net/src/migration.rs`: bounded Sans-I/O migration planner and unit tests;
- `rust/stg-net/src/lib.rs`: export of the new module;
- `docs/adr/0037-dc-migration-planner.md`: decisions, alternatives, trade-offs, and
  verification boundary;
- `docs/self-review-g1-dc-migration-planner.md`: this BAB 28 review;
- `docs/core-progress.md`: bounded checkpoint and remaining gates.

No dependency, lockfile, schema, workflow, generated registry, credential, live
endpoint, or UI-owned source file is changed. ADR-0037 is in the CORE-owned
`0001..0099` range and does not collide with UI ADR-0143 in open PR #86. The seven
preserved local UI/docs worktree entries remain separate and unstaged.

## BAB 28.17.2 — compilation and API review (static)

- The module uses only `core::fmt` and existing `crate::{DcId, DcWireError,
  DcWireId}` types; no new crate or feature flag is introduced.
- `MigrationPlanner` owns a fixed `[Option<DcId>; MAX_MIGRATION_HOPS + 1]` array.
  Its initial length is one and every successful step uses checked length addition;
  the hop bound prevents an out-of-bounds slot before mutation.
- All public plan fields are private and exposed through typed getters. `DcId` and
  `DcWireId` remain copyable value types; no secret is stored in `MigrationPlan`.
- `LoginTokenMigration` borrows a slice with an explicit lifetime, has no `Clone`
  implementation, and implements redacted `Debug`. Error assertions in tests use
  `matches!` where the successful type contains that borrowed token.
- Runtime code contains no `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`,
  `dbg!`, socket, RNG, or unchecked network-length allocation. Test-only `unwrap`
  calls construct valid fixed fixtures and do not constitute runtime error handling.
- The module is exported beside `dc` in `stg-net/src/lib.rs`; no circular crate
  dependency or FFI/UniFFI surface is added.

These are static checks only. `cargo fmt`, Clippy, host tests, no-std checks, and
Android cross-builds remain GitHub Actions gates and have not been run locally.

## BAB 28.17.3 — correctness and atomicity

- The four recognized RPC base names map to `Phone`, `Network`, `User`, and `File`.
  The numeric parameter is accepted only for logical DC 1 through 5 before conversion
  to `u8`; zero, six, and `u32::MAX` are rejection cases.
- Production/Test profile is inherited from the current planner and cannot be
  changed implicitly. Same-DC responses and any previously visited target are
  rejected. The local three-hop bound is checked before a new slot is committed.
- Wire and key-exchange IDs are computed before chain mutation. The Obfuscated2
  test offset is applied once through the existing `DcWireId` method; the separate
  key-exchange ID uses `DcId::key_exchange_id` without another offset.
- User and bot policies are distinct. QR migration rejects bots and produces a
  user-only `ImportLoginToken` policy. Empty and oversized tokens fail before the
  planner is advanced.
- Tests compare complete planner snapshots after rejected operations, including
  loop and hop-exhaustion cases. A rejected operation therefore cannot leave a
  partially advanced current DC or visited chain.

## BAB 28.17.4 — security and failure review

- No credential, auth key, password, login token copy, socket, DNS request, real DC,
  storage, or production key is used. The token test uses fixed public test bytes.
- `LoginTokenMigration` does not implement `Clone`; its `Debug` output contains
  `<redacted>` rather than token bytes. The caller remains responsible for keeping
  the borrowed buffer alive and zeroizing it after encoding.
- The 1024-byte token bound and three-hop bound are documented as local resource
  limits, not invented Telegram protocol guarantees.
- The planner has no send method and cannot bypass `initConnection`: every plan
  reports the requirement and carries the caller-supplied nonzero layer. Actual
  honest metadata and RPC encoding remain explicit integration work, not a hidden
  fabricated request.
- Unknown migration names and malformed targets fail closed. No retry loop, automatic
  reconnect, fallback to another profile, or silent session reuse is introduced.

## BAB 28.17.5 — hygiene and process

- `git diff --check` and source/delimiter review are the only local editing checks.
- Commit staging will be explicit and limited to the five CORE/docs paths above;
  protected UI/docs entries will not be staged or committed.
- The increment has no new dependency or advisory exception and does not weaken a
  lint, test, or security gate.
- Exact-head core/FFI/APK CI must be reviewed before merge. Results from earlier
  heads are not inherited. Any live Test DC requires `STG_TEST_DC_ONLY=1` plus
  separate explicit approval.

Remaining gates: actual RPC/transport integration, auth-key/PFS/SRP, durable session
state, live socket/DC/DNS behavior, Lab/probe/core/FFI integration, and independent
live/device/release verification.
