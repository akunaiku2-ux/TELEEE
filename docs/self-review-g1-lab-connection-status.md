# Self-review G1 — Lab connection-status contract

**Status: Lab source checkpoint merged as PR #112 (`2c8fd335f683fbc1a450ca663df87996ee83c74d`).
Exact-head CI passed; post-merge core CI passed. Post-merge FFI/APK runs were
cancelled and are not evidence. This is not live/device/release verification or
overall G1 completion.**

Date: 2027-01-02 UTC (corrected from the unverified source date using commit and CI
metadata). Branch: `arena/1214e927-teleee`.

## Scope and evidence boundaries

The increment changes only `rust/stg-core/src/lib.rs`,
`rust/stg-ffi/src/lib.rs`, ADR-0160, this review, the core/FFI contract documents,
the UI handoff contract, and `docs/core-progress.md`. It does not change
`app-android/**`, the pinned schema, workflows, dependencies, or lockfile.

No local Cargo/Rust compilation, Android cross-build, live Test DC, or physical
device test is claimed. Exact-head host fmt/clippy/tests, no-std/deny/audit,
Android FFI, and APK results must come from CI. The protected local UI/docs
worktree entries are excluded from the CORE commit.

## Correctness and API review

- `ConnectionStatus` is separate from `EngineState`: local initialization to
  `Ready` cannot be interpreted as a network connection being ready.
- The initial snapshot is `NotConnected` with `dc_id=None` and
  `clock_skew_ms=None`. `ConnectionSubstate::as_str` provides stable internal
  tokens; FFI uses a typed enum rather than parsing display strings.
- `ConnectionStatus::new` rejects logical DC outside 1..=5, a disconnected
  snapshot carrying stale DC/skew, and `Ready` without a DC. Optional skew remains
  explicitly unreported until a trusted server-time observation exists. Its sign
  is server-minus-SNTP/local-reference milliseconds; a producer must not silently
  substitute a differently signed offset.
- `Engine::update_connection_status` accepts only a `Ready` local engine for a
  non-disconnected snapshot and never performs I/O. Shutdown resets both local
  lifecycle and connection snapshot. These are validation rules, not evidence
  that a live producer exists.
- FFI maps the snapshot without string conversion or defaulting `None` to zero.
  `connection_status()` remains inside the existing mutex/panic boundary.

## Security and coordination review

No secret, socket, RNG, account data, or live endpoint is introduced. DC IDs are
logical values and cannot be confused with the Test DC key-exchange offset.
The UI handoff identifies `dc_id`, `clock_skew_ms`, and `substate` as the fields
to map; UI code remains UI-owned and must be wired by AGENT-UI after this contract
lands. No UI progress file is edited to imply that wiring is complete.

## Verification queue

Run one consolidated exact-head CI batch after the complete source/docs commit.
Do not claim `core-wave1-ready`, release, physical-device verification, or live
Test DC success from this increment. Live Test DC requires
`STG_TEST_DC_ONLY=1` and separate explicit approval.
