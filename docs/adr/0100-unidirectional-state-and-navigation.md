# ADR-0100: Unidirectional state, manual DI, single-activity navigation

- Status: **ACCEPTED for G0** (2026-12-30). Review trigger: core-wave1-ready.
- Owner: AGENT-UI.

## Context

The app must keep heavy lists smooth (hundreds of thousands of catalog
entries in later waves), survive process death, and keep every screen's
state explicit (Loading/Empty/Populated/Error…). The engine owns domain
data; the UI owns only display preferences and transient form state.

## Decision

- **Unidirectional flow:** intent → `TeleeeViewModel` → `SovereignGateway` →
  immutable `StateFlow` snapshots → Compose. ViewModels never hold an
  Activity `Context`. One-shot effects (switch result) are consumed state,
  not replayed events.
- **Manual DI:** `TeleeeApplication` is the single container (gateway, store,
  prefs, keystore, cache scanner, pending-intent slot). No Hilt/Koin in G0 —
  keeps build time and the R8 surface minimal; revisit only with build-time
  evidence (BAB 32).
- **Navigation:** `navigation-compose` 2.9 string routes in one
  `NavHost` inside a single `MainActivity`. Five tab roots share the graph;
  tab switches use `popUpTo(startDestination){saveState=true}` +
  `restoreState` + `launchSingleTop`. Onboarding is pushed over the chats
  start destination until `onboardingDone` persists. Route arguments carry
  IDs only, never objects or secrets. Navigation 3 remains an explicit
  future option (separate ADR if adopted).
- **State machines:** Auth (Phone→Code→Password→Done), onboarding completion,
  and account switch (restart → optional auto-clear → ready) are explicit
  enums/flows in the ViewModel (BAB 37). Secrets are never in saved state;
  non-secret form state (api_id, query, filter, scroll via LazyList state)
  survives via DataStore / `rememberSaveable` / NavController.

## Consequences

- [+] Zero DI-framework startup/R8 risk; every dependency is inspectable.
- [+] Process-death behavior is testable per screen without a nav library.
- [−] Single graph grows large by G3; nested graphs may be introduced then
  with an ADR amendment (no behavior change expected).
- [−] String routes lack compile-time argument safety; mitigated by keeping
  arguments to IDs and by the static gates.
