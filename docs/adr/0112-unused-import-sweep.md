# ADR 0112 — G4.1 unused-import sweep (manually verified)

Status: Accepted (G4.1 batch). Pure UI hygiene; no behavior change.

## Context

A static scan flagged apparently-unused imports across main Kotlin
sources. Most flags were false positives: `getValue`/`setValue`
runtime imports serve delegated properties (`var x by remember`)
and never appear textually in bodies — they are load-bearing and
stay. Manifest/security config was re-audited in the same pass and
needs no change (`allowBackup=false`, no global cleartext,
loopback-only streaming exception, full backup exclusion rules).

## Decision

Remove only imports verified unused by reading each file:
`fillMaxWidth` (DriveScreen), `motion icons Filled.Settings`
(SettingsScreen), `androidx.compose.ui.unit.sp` (Theme),
`android.app.Application` (TeleeeViewModel — code names its
`TeleeeApplication` subclass), `androidx.compose.runtime.remember`
(ChatsScreen — `rememberSaveable` is the one used). Kotlin treats
unused imports as warnings, so this is hygiene + zero-warning
progress for the G4 polish wave, not a behavior fix.
