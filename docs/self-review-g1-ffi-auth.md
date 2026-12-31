# Self-review G1 — FFI auth surface (non-live)

**Status: source checkpoint; exact-head CI pending. Typed `NotImplemented(G1)` stubs only; not a live login, G1 completion, or release claim.**

Date: 2026-12-29 UTC. Branch: `arena/1214e927-teleee`.

## Scope and evidence boundaries

This increment implements the four auth operations requested in Issue #9 comment
`8238641814`: `start_phone_login`, `verify_login_code`, `submit_login_password`, and
`start_qr_login`. Core owns the typed operation stubs; `stg-ffi` owns the UniFFI records,
enum, error mapping, panic boundary, and engine handle. No socket, login protocol,
state transition, fake session, or live Test DC operation is implemented.

Changed inputs are limited to `rust/stg-core/**`, `rust/stg-ffi/**`, direct `zeroize`
dependencies/lockfile entries, ADR-0027, this review, and CORE contract/progress docs.
No `app-android/**`, UI-owned workflow, pinned schema, or release file is changed.

No local `cargo`, `rustc`, Android cross-compilation, or live probe was run. TOML
parsing, dependency inspection, `git diff --check`, and the CORE contract static audit
are static checks only. Exact-head host fmt/clippy/tests, supply-chain/no_std, Android
FFI, and Android APK results must come from CI; none is inferred here.

## API and correctness review

- `start_phone_login(phone_e164: String)` returns `LoginChallenge` in the FFI type
  system. `LoginChallenge` is an opaque record containing only `id: String`.
- `verify_login_code(challenge: String, code: String)` returns `LoginOutcome` with
  `PasswordRequired` and `Authenticated { account_ref: String }` variants.
- `submit_login_password(challenge: String, password: String)` returns the separate
  `Authenticated { account_ref: String }` record; UI maps it to the authenticated
  `LoginOutcome` variant. This explicit mapping reconciles the UI comment with the
  older target-only `AccountRef`/`SecretInput` contract.
- `start_qr_login()` returns `QrChallenge { login_url: String, expires_in_seconds: u32 }`.
  The lifetime is relative, not the older absolute `expires_at_unix` target.
- Every operation currently returns `CoreError::NotImplemented` with the exact operation
  name and `target_wave = "G1"`; the existing `StgError::from(CoreError)` mapping preserves
  `operation`, `target_wave`, and `FfiErrorInfo` (`NOT_IMPLEMENTED`,
  `do_not_assume_success`). No method returns success or changes engine state.
- Core/FFI tests cover all four operations, metadata, unchanged state, owned values,
  and redacted Debug output. Conversions between core and FFI auth types are explicit.

## Security review

Phone, challenge, OTP, and password inputs are wrapped in `Zeroizing<String>` at the
FFI boundary before engine locking. The guards are moved through the core call, so
return, mutex-error, and panic-unwind paths drop and zeroize them. Auth Debug
implementations redact challenge/account/QR values. No secret is included in an error,
log, event, or persisted value. This is not a claim that generated Kotlin records have
custom redaction; UI must continue using its redacted wrappers and must not log native
challenge/QR values.

## Contract and verification queue

ADR-0027 records the deliberate UI-spec reconciliation. The `core-contract-v0.3.0` tag
is not moved; the four methods are additive to the previously actual lifecycle surface.
Write all source/tests/docs first, then run one consolidated exact-head CI batch.
Do not claim `core-wave1-ready`, release, physical-device verification, or live Test DC
success. Live Test DC still requires `STG_TEST_DC_ONLY=1` and explicit approval.
