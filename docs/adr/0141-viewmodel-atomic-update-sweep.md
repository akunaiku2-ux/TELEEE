# ADR 0141 — G4.18: last read-modify-write writers swept to atomic update

Status: Accepted (G4.18 batch). Behavior-preserving concurrency hardening.

## Finding

G4.9 made `EngineStateStore` CAS-atomic, but `TeleeeViewModel` still
held 24 read-modify-write sites: `_x.value = _x.value.copy(...)`,
`_auth.value = AuthReducer.foo(_auth.value, ...)` (12 sites),
current-capture variants (`beginBusy(current)` across a
`viewModelScope.launch` boundary), onboarding setters, storage
copies, and the lab-log prepend. Today every writer is confined to
the Main dispatcher via `viewModelScope`, so the race is latent —
but the pattern silently breaks the moment any writer moves
dispatchers (the exact future G4.9 hardened EngineStore against),
and reducer-over-stale-capture could additionally discard an
intervening edit.

## Fix

All 24 sites now use `MutableStateFlow.update {}`:
- full-value assignments (`_dialogs.value = UiState.Loading`, log
  clear) were already atomic sets and are unchanged;
- reducer writes apply the reducer to the *latest* state inside the
  CAS lambda — for the two `beginBusy(current)` sites this also
  drops the stale-capture overwrite across the launch boundary;
  `current` is still read for the gateway call arguments;
- at the four `AuthReducer.failed` sites the update lambda names its
  parameter `state` explicitly, because the outer `onFailure` lambda's
  implicit `it` (the `UiError`) would otherwise be shadowed by the
  update lambda's own `it`. (First compile of this batch would have
  caught a wrong binding only by type luck — the explicit name makes
  it structurally obvious.)

The lab-log rule is extracted as the pure
`prependCapped(list, entry, max)` helper and pinned by
`PrependCappedTest` (newest-first order, tail truncation at cap,
zero cap, negative cap rejected, 250 prepends bounded at 100).

Verified by sweep: no `.value = … .value` read-modify-write remains
anywhere in app sources.
