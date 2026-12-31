# Self-review G1 — Lab session store (non-live)

**Status: source checkpoint; exact-head CI pending. This is a Lab-only adapter, not G1 completion, a production vault, or live-verified authentication.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.

## Scope and evidence boundaries

This increment adds `stg_lab::LabSessionStore`, an implementation of the existing
`stg_store_api::SessionStore` trait. It does not redefine the trait, change the
core/FFI auth contract, open a socket, implement login, or contact a Test DC.
`docs/adr/0026-lab-session-store.md` records the Lab-only semantics and limits.

Changed inputs are limited to `rust/stg-lab/**`, the corresponding direct
dependencies in `rust/Cargo.lock`, ADR-0026, this review, and `docs/core-progress.md`.
No `app-android/**`, workflow, pinned schema, or UI handoff file is changed.

No local `cargo`, `rustc`, Android cross-compilation, or live probe was run. TOML
parsing, dependency/lockfile inspection, `git diff --check`, and the CORE contract
static audit are static checks only. Exact-head host fmt/clippy/tests,
supply-chain/no_std, Android FFI, and Android APK results must come from CI; no
result is inferred from this source checkpoint.

## BAB review — API and correctness

- `LabSessionStore` stores opaque caller-supplied encrypted bytes in a mutex-protected
  bounded `Vec`; it uses no randomness, clock, socket, or persistence.
- `load_session` returns an owned copy or `Ok(None)` for an absent scope. The existing
  trait returns `Vec<u8>`, so the caller owns and is responsible for zeroizing that
  returned copy. The store does not retain it.
- `save_session` rejects empty and over-`MAX_SESSION_BYTES` inputs with
  `InvalidArgument`, copies with checked reservation, and replaces an existing scope
  without increasing the entry count. A new scope beyond 64 entries is rejected;
  replacement at capacity remains valid. Allocation and poisoned-mutex failures are
  mapped to `StoreError::Backend` without exposing backend strings.
- `delete_session` returns `NotFound` for an absent scope and succeeds once for an
  existing scope. `clear`, replacement, deletion, and store drop release entries.
- Tests beside the implementation cover owned round trips, scope isolation, replace,
  delete/clear, empty/oversized input, entry capacity, replacement at capacity, and
  Debug redaction. They are deterministic and require no network.

## Security review

Stored buffers use `Zeroizing<Vec<u8>>`; replaced, deleted, cleared, and dropped
buffers are zeroized. Debug output contains only an entry count or `REDACTED`, never
session bytes. This is not encryption: callers must encrypt before `save_session`.
The in-memory adapter is explicitly not a persistent or production secret store.
The returned owned `Vec<u8>` limitation is documented rather than hidden by a trait
change.

## Verification queue

Write all source/tests/docs first, then run one consolidated exact-head CI batch.
Do not claim `core-wave1-ready`, release, physical-device verification, or live Test
DC success from this increment. Live Test DC still requires `STG_TEST_DC_ONLY=1`
and explicit approval.
