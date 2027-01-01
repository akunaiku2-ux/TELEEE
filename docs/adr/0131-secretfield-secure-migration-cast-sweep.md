# ADR 0131 — G4.12: SecretField migrates to OutlinedSecureTextField; redundant cast sweep

Status: Accepted (G4.12 batch). Closes the deferral recorded in ADR 0116.

## SecretField migration

`SecretField` previously used `OutlinedTextField` with
`PasswordVisualTransformation` — deprecated in favor of the secure
text-field APIs (compiler warnings at every build). It now uses
Material3 `OutlinedSecureTextField` (state-based `TextFieldState`),
verified against the upstream androidx source for this BOM:

- **Caller contract unchanged** (`value`/`onValueChange`/label/
  show/hide/errorText/modifier), so AuthScreen and OnboardingScreen
  call sites are untouched.
- **Bridging:** the state is created once from the initial value;
  committed text changes are forwarded to the caller through
  `snapshotFlow` delegating via `rememberUpdatedState` (the
  `onTextChanged` constructor seen on androidx `main` is not yet in
  this BOM's release — first CI batch confirmed), and caller-side
  programmatic changes (the clear-after-submit path) are mirrored in
  via `LaunchedEffect` behind an equality guard, so ordinary
  keystroke round-trips never reset the cursor and the two directions
  cannot echo-loop.
- **Obfuscation:** `TextObfuscationMode.Hidden` when not revealed
  (the upstream-documented toggle use case), `Visible` when revealed
  — and `KeyboardType.PasswordVisible` in the revealed state, per
  upstream guidance. `Hidden` (not `System`) preserves the previous
  always-masked semantics regardless of platform settings.
- **Secrets hygiene:** the field state is plain `remember`, never
  saveable — nothing secret enters saved-instance-state. On
  recreation the state re-initializes from the caller-owned value,
  as before.

Not device-verified here (standing caveat): focus retention on
show/hide toggle and IME behavior should be confirmed on hardware;
the toggle keeps a single composable instance, which is the
property the old visual-transformation swap relied on.

## Redundant cast sweep

Seven `as UiError` casts in `TeleeeViewModel` removed. The compiler
already flagged five ("No cast needed"); all seven share the same
shape — `GatewayResult.Failure.error` is typed `UiError` and both
`onFailure`/`fold` deliver it directly, so every cast was a no-op
left over from an earlier broader error type. The remaining casts
in the app (`application as TeleeeApplication`, smart-casts after
`is` checks in the error presenter) are load-bearing and remain.
