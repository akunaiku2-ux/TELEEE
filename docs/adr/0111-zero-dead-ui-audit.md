# ADR 0111 — G4.0 zero-dead-UI audit (occurrence-based)

Status: Accepted (G4.0 batch). Pure UI cleanup; no behavior change.

## Method

Static occurrence analysis over `main` + `debug` + `test` Kotlin
sources and `res/`: every top-level symbol and string key counted;
tooling/manifest entry points explicitly excluded from "dead"
verdicts (`MainActivity`/`TeleeeApplication` via AndroidManifest,
`@Preview` functions via IDE tooling, launcher/theme/xml resources
via manifest references). A symbol is dead only with a single
occurrence (its declaration) across all source sets.

## Findings

- Strings: 247 EN = 247 ID, full parity, zero unused keys.
- Resources (`ic_launcher*`, `data_extraction_rules`,
  `network_security_config`, themes/colors): all manifest-referenced.
- Apparently-unreferenced symbols `AuthUi`/`LabEntry`/`OnboardingUi`/
  `StorageUi`/`EngineSnapshot`/`SemanticColors`/`toMeta` are alive
  (file-internal use).
- **Dead, removed:** `ConfirmDialog` (Common.kt) — a complete
  AlertDialog wrapper with zero callers; destructive-confirmation UX
  already exists screen-locally (Settings/Transfers). Re-extract a
  shared component when a second caller appears.
- **Dead, removed:** `cacheKinds` anchor (TeleeeViewModel) — a
  `@Suppress("unused")` reference added to keep `CacheDirKind`
  referenced; the enum is in fact used by `CacheScanner` (producer)
  and `SettingsScreen` (exhaustive `when`), so the anchor was
  redundant. Its import goes with it.

`R.string.common_cancel` remains used by Settings/Transfers screens
and is not orphaned by the ConfirmDialog removal.

## Limits (honest)

Occurrence analysis, not a reachability proof: reflection-free
codebase assumptions hold for Compose UI, but R8/minification
dead-code elimination in release builds was not evaluated here.
