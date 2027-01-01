# ADR 0142 — G4.19: navigation gate decisions extracted and pinned

Status: Accepted (G4.19 batch). Refactor + tests; no behavior change.

## What

Two inline decisions in `TeleeeRoot` are extracted verbatim to pure
functions: `shouldRedirectToOnboarding` (the onboarding gate in the
`LaunchedEffect`) and `isTabRoute` (bottom-bar visibility).

## Rules pinned

- The gate fires **only** when setup is incomplete *and* the current
  route is `chats` — never from onboarding itself, auth, settings,
  lab, or an unknown/null route, so it can never hijack the user's
  current destination. Setup completion silences it everywhere.
- The bottom bar shows on exactly the five tab roots
  ({chats, drive, gallery, transfers, settings}); onboarding/auth
  flows, settings sub-screens, and lab hide it. The test pins the
  tab-root set itself, so adding a tab becomes a deliberate change
  to both `Routes.tabRoots` and this expectation.

## Negative audit accompanying this batch

`DriveScreen`/`GalleryScreen` hold no inline grouping/sorting rules
to extract; `LabScreen`'s timestamp rendering is display-only
`DateFormat` in a `remember` (locale-dependent by design) with no
decision to pin.
