# ADR 0118 — G4.7: redact Authenticated.toString; privatize isGranted

Status: Accepted (G4.7 batch). Pure UI hardening/hygiene.

## Context

Two leftovers from earlier sweeps: (1) `LoginResultUi.Authenticated`
was the only auth carrier without a redacted `toString()` — its
`accountRef` (opaque but identifying) would print in any accidental
log, while the native Rust type redacts Debug since PR #18 and
G0.7 redacted the four input carriers. (2) A member-level audit
(G4.6 method extended to all objects) found
`PermissionsHelper.isGranted` public yet used only inside its own
object; all other flags were private helpers alive intra-file.

## Decision

- `Authenticated` overrides `toString()` → `"Authenticated(REDACTED)"`;
  equality/copy unchanged; new test pins non-leakage. No UI reads
  `accountRef` for display today, so nothing visual changes.
- `isGranted` becomes `private`; SettingsScreen's eleven uses of the
  named status queries/intents are unaffected.

## Not changed

Validators' private helpers stay as-is (alive, intra-file tested via
the public guard). No behavior change anywhere.
