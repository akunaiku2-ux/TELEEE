# ADR 0140 — G4.17: share-intent acceptance extracted and pinned

Status: Accepted (G4.17 batch). Refactor + tests; no behavior change.

## What

`MainActivity.handleIncomingIntent` held the acceptance rules for
untrusted share intents (BAB 24) inline against Android `Intent`
objects, so they could not be unit-tested. The decision is extracted
verbatim to the pure `sharedTextFromIntent(action, extraText,
dataString)`; the activity now only unpacks the intent and forwards
a non-null result to `offerSharedText`.

## Rules pinned

- **SEND**: any non-blank `EXTRA_TEXT` (trimmed) is offered. There is
  deliberately no scheme restriction: manifest limits SEND to
  `text/plain`, the dialog only previews and copies on explicit tap,
  and length is capped downstream (`offerSharedText`,
  code-point-safe since G4.10). The test pins this so any future
  tightening is a conscious change, not a refactor side effect.
- **VIEW**: only `magnet:` URIs (trimmed first, scheme matched
  case-insensitively; `magnetx:` does not pass).
- **Everything else** — null/unknown actions, missing or blank
  payloads — is ignored. Each action reads only its own channel
  (SEND ignores `dataString`, VIEW ignores `EXTRA_TEXT`), as before.

Action parameters are plain `String?`s compared against the
`Intent.ACTION_*` compile-time constants, so tests exercise the
decision with literal action strings and no Android runtime.
