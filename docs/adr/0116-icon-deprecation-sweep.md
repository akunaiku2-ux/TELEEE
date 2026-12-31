# ADR 0116 — G4.5 icon deprecation sweep (AutoMirrored variants)

Status: Accepted (G4.5 batch). Pure UI hygiene; visuals unchanged
except correct RTL mirroring for directional icons.

## Context

Release assembly logs repeat Kotlin deprecation warnings for
`Icons.Filled.ArrowBack`, `Icons.Filled.ArrowForward`, and
`Icons.Filled.List`. The AutoMirrored counterparts are the
supported replacements and additionally mirror correctly in RTL
layouts (back/forward affordances), which the deprecated variants
do not.

## Decision

Migrate all six call sites (Auth/Lab/Settings back buttons,
Common setting-row chevron, Transfers tab + root tab) to
`Icons.AutoMirrored.Filled.*` with matching
`automirrored.filled.*` imports. Icons without directional meaning
(Home, Settings, Email, Info, Lock, Warning, Person, Star, Share,
PlayArrow, Check, Close, Add) stay on `filled`.

Also in this batch: the redundant second cast in the RATE_LIMIT
branch of `errorMessage()` (compiler: "No cast needed") becomes a
single cast bound to a local.

## Deferred explicitly

`PasswordVisualTransformation` (Common.kt SecretField) is also
deprecated in favor of secure-text-field APIs, but migrating means
redesigning SecretField around BasicSecureTextField (selection
handles, error display, keyboard options) — a behavior-sensitive
change that deserves its own batch with device checks, not a
warning sweep. The warning is harmless; functionality is intact.
