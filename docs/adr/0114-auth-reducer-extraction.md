# ADR 0114 — Extract pure AuthReducer from TeleeeViewModel (G4.3)

Status: Accepted (G4.3 batch). Behavior-identical refactor + tests.

## Context

The G1 auth wizard transitions lived inline in `TeleeeViewModel`
(AndroidViewModel bound to `TeleeeApplication`), so the
PasswordRequired→PASSWORD, Authenticated→DONE, LOGIN_SEQUENCE guard
and QR countdown rules had no unit coverage — only the gateway
mappers below them were tested (`ErrorMappingTest`, G1.1).

## Decision

Move every `AuthUi` mutation into `AuthReducer` (pure functions in
the viewmodel package); the ViewModel keeps launching gateway calls,
lab-log side effects, and — critically — the original choice of base
state at each site (snapshot `current` for busy-set in
send/verify vs live `_auth.value` elsewhere), so observable behavior
is unchanged. `AuthReducerTest` pins all transitions. The redundant
`it as UiError` casts in touched blocks were dropped (`onFailure`
already yields `UiError`); the now-unused `LoginResultUi` import
went with the removed `when` branches.

## Not changed

No screen, contract, or gateway changes. Robolectric/instrumented
ViewModel tests remain unnecessary; Android-coupled state (prefs,
storage) is untouched.
