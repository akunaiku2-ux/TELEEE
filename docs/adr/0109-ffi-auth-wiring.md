# ADR 0109 — Wire UniFFI auth surface (PR #18) into UniFFIGateway

Status: Accepted (G1.1 batch). Baseline: main `483de64…` (PR #18 merged).

## Context

PR #18 (CORE) merged the four G1 auth operations into `stg-ffi`:
`start_phone_login`, `verify_login_code`, `submit_login_password`,
`start_qr_login`, with records `LoginChallenge{id}`,
`QrChallenge{login_url, expires_in_seconds}` and enum
`LoginOutcome::{PasswordRequired, Authenticated{account_ref}}` plus
record `Authenticated{account_ref}`. The `stg-core` implementations
behind them are still honest `NotImplemented{G1}` stubs (CORE,
Issue #9 comment 8240530922); no live login is claimed.

## Decision

`UniFFIGateway` now calls the real FFI methods through the existing
`call{}` boundary (StgException → `GatewayResult.Failure` with
metadata preserved). Mapping helpers (`toUiLoginChallenge`,
`toLoginResultUi`, `toUiQrChallenge`) translate generated types to UI
types; generated-type name clashes are handled with import aliases.
Consequences today: auth screens surface typed NI-G1 failures from
the engine itself (identical UX, honest), and the moment `stg-core`
fills in the implementations, login works end-to-end with zero UI
code changes. Secrets are passed only for the duration of the call
(`SecretInput.reveal()` at the boundary), never retained or logged.

## Not claimed

No live login, session, network, Test DC, or device verification.
G1 remains open in Issue #9 (Obfuscated2/auth-key/session).
