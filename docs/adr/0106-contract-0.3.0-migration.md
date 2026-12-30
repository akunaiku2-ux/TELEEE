# ADR 0106 — Contract 0.3.0 migration: preserve targetWave + FfiErrorInfo

Status: Accepted (G0.5 migration batch, after PR #5 merge of
`core-contract-v0.3.0`). Extends ADR 0100 (unidirectional state/gateway).

## Context

Contract 0.3.0 (PR #5, tag `core-contract-v0.3.0`) changed every
`StgError` variant to carry `FfiErrorInfo { code, retry, action }` and
gave `NotImplemented` a native `target_wave` (see
`docs/contracts/ui-handoff-map.md` §2, the CORE→UI handoff for Issue #4).
The G0 gateway (0.1.0) mapped `NotImplemented.targetWave = null` and
dropped error metadata on the floor.

## Decision

1. **Single mapping point stays in `core/UniFFIGateway.kt`**, now as
   testable top-level `internal` functions operating on the generated
   `StgException`:
   - `toUiError()` — variant mapping; `NotImplemented` reads **both**
     `operation` and native `targetWave` (never null from the production
     gateway, never inferred from the calling screen);
     `RateLimit` keeps `seconds`; `Internal` uses the native stable
     `info.code` instead of a locally invented tag.
   - `toMeta()` — exhaustive 17-variant extraction of `FfiErrorInfo`
     into the UI-owned mirror `ErrorMetaUi(code, retry, action)`.
2. **Metadata rides on the result type**: `GatewayResult.Failure` gains
   `meta: ErrorMetaUi?` (null only for non-native failures — preview
   gateway, local validation). `UiError` variants themselves are
   unchanged, so screens/ViewModel signatures are untouched this wave.
3. **Localization**: `ErrorLocalizer.codeFor(error, meta)` prefers the
   native stable code when present (handoff: "tampilkan kode asli");
   lab diagnostics log stable codes (redacted, no backend text, no
   secrets). Threading `meta` into error banners lands with the G1
   live-operation surfaces; the metadata is preserved and tested at
   the gateway boundary now.
4. **Operations beyond the 0.3.0 FFI surface stay explicit stubs** in
   `UniFFIGateway` returning local `NotImplemented{operation, targetWave}`
   for their waves (G1 login/QR, G2 drive/gallery/jobs, G3 dialogs).
   No production method exists for them in 0.3.0 (handoff §1), so no
   signature is invented; challenge-based auth signatures arrive with
   the G1 FFI surface.
5. Aliases without one-to-one core counterparts (`drive_summary`,
   `gallery_items`, core `clear_cache` vs local cache scanner) are
   tracked via `handoff:ui-to-core` issue(s), not papered over with
   invented endpoints (handoff §4, §5.4).

## Evidence

- Unit tests `ErrorMappingTest` construct generated `StgException`
  variants and assert operation/targetWave/seconds/meta preservation
  and localizer preference — run in the same CI batch as the migration.
- Issue #4 confirmation comment (items 1, 2, 5 with exact-head SHA +
  run ID; item 3 challenge flow pending the G1 FFI surface, item 4 via
  the handoff issue).

## Consequences

- The G0.5 batch touches only `core/` mapping + tests + docs; screens
  are unaffected. Future core waves change this one mapping point again.
- `UiError.NotImplemented.targetWave` remains nullable in type (local
  stubs/preview), but the production gateway never emits null anymore;
  a grep for `targetWave = null` in production mapping must stay empty.

## Addendum G0.5b — auth challenge alignment + no-wave removal (CORE G4 actions 1–3)

Responding to the CORE G4 checklist on Issue #4 (audit of UI head
`30f0a18`, predating the 0.3.0 migration above):

1. **No-wave fallback eliminated.** `UiError.NotImplemented.targetWave`
   is now non-nullable `String`; `NOT_IMPLEMENTED_NO_WAVE` key and its
   string resources (EN+ID) are deleted. The production gateway always
   fills `targetWave` from the native payload; local pre-wave stubs
   fill their explicit wave (`G1`/`G2`/`G3`).
2. **Challenge-based auth signatures (UI side).** `SovereignGateway`
   now uses `startPhoneLogin(PhoneInput) -> LoginChallenge`,
   `verifyLoginCode(LoginChallenge, CodeInput) -> LoginResultUi`,
   `submitLoginPassword(LoginChallenge, SecretInput) -> LoginResultUi`,
   `startQrLogin() -> QrChallenge` (ui-handoff-map §3). The ViewModel
   carries the opaque challenge in auth state (never logged/persisted);
   `SecretInput.toString()` is redacted. Production implementations
   remain typed `NotImplemented(NI-G1)` stubs because the 0.3.0 FFI
   surface exposes no auth methods yet — no endpoint is invented.
   The debug preview gateway exercises the full challenge flow
   (debug source set only).
3. **Ownership.** The gateway is the single owner of the `StgEngine`
   handle. `restartEngine()` swaps the handle before closing the old
   engine exactly once (`close()` = pointer release, distinct from
   `shutdown()` state transition). No FD/listener/stream APIs exist in
   UI scope until the G2 viewer waves; their ownership rules will be
   recorded then. Physical-device lifecycle verification remains on
   `docs/device-test-checklist.md`.
