# ADR 0139 — G4.16: PrefsUi defaults single-sourced; mapping extracted and pinned

Status: Accepted (G4.16 batch). Refactor + tests; no behavior change.

## Hazard found

Every `PrefsUi` default was written twice: once in the data class
and again inline in `PrefsRepository.flow`'s `map` (`?: 512`,
`?: true`, `ThemeMode.SYSTEM.name`, …). The two copies agreed, but
nothing enforced that — changing a default in the data class alone
would silently make an empty DataStore behave differently from a
fresh `PrefsUi()` (e.g. different cache quota or flagSecure).

## Fix

The mapping is extracted to `Preferences.toPrefsUi()` and reads its
defaults from a single fresh `PrefsUi()` instance, making the data
class the only source of truth. `PrefsKeys` moved from a private
nested object to a top-level `internal object` so the mapper (and
tests) can use it; key names and setters are untouched.

`PrefsMappingTest` pins: empty preferences == `PrefsUi()`, a fully
populated store maps every field, unknown enum strings fall back to
defaults while sibling fields still map, and partial stores keep
the remaining defaults. `Preferences`/`preferencesOf` are pure JVM
types from datastore-preferences-core, so no Android instrumentation
or new dependencies are needed.
