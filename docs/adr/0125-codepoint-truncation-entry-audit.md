# ADR 0125 — G4.10: code-point-safe shared-text truncation; entry audit

Status: Accepted (G4.10 batch). One small fix, three negative audits.

## Fix: surrogate-safe truncation

`TeleeeApplication.offerSharedText` bounded incoming share text with
`String.take(4000)` — a UTF-16 Char slice that can split a surrogate
pair at the boundary (lone surrogate → replacement glyph in the
preview dialog; same defect class recorded for the deleted
`middleTruncate` in ADR 0117). It now uses the new pure helper
`Formatters.takeCodePoints` (bound: 4000 Unicode code points via
`codePointCount`/`offsetByCodePoints`), unit-tested for pair safety
and exact-fit passthrough.

## Entry-path audit (negative results — no change)

- **UniFFI dispatcher:** `UniFFIGateway.call` already runs every
  native call on `Dispatchers.Default`; nothing blocks Main.
- **Intent handling:** SEND accepts only `text/plain` (trimmed,
  length-bounded), VIEW accepts only `magnet:` URIs; the shared-text
  dialog only previews and copies on explicit tap — no scheme is
  executed or fetched from the UI today.
- **Manifest:** only INTERNET + ACCESS_NETWORK_STATE permissions;
  `allowBackup=false` + extraction rules; cleartext globally off
  with the documented loopback streaming exception; exported
  surface limited to MainActivity's launcher + the two filters
  above; `supportsRtl=true`.

## Deferred (unchanged)

G2 download flows will add URL-fetch validation in the engine;
the UI pre-checks already hardened in G2.0 remain the UI-side gate.
