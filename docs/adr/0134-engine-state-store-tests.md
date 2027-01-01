# ADR 0134 — G4.13: EngineStateStore regression tests (G4.9 atomicity pin)

Status: Accepted (G4.13 batch). Test-only; no production change.

## Why

G4.9 converted every `EngineStateStore` setter to CAS-atomic
`MutableStateFlow.update {}` to remove a latent lost-update race
before a second writer (the future UniFFI listener) exists. Nothing
pinned that contract: a regression to read-modify-write
(`_snapshot.value = _snapshot.value.copy(...)`) would compile and
pass every existing test while silently reintroducing the race.

## What

`EngineStateStoreTest` (new) pins, on a fresh store instance:

- the default snapshot (`UNKNOWN`, empty fields);
- `setState` clearing `lastError`;
- field preservation across setters, `clearSelfCheck` and
  `clearError` touching only their own field;
- the G4.9 contract under contention: 200 concurrent writers on
  `Dispatchers.Default`, each setting all five fields — every field
  must survive. `lastError` is deliberately not pinned in the
  concurrent case (its final value legitimately depends on the last
  writer interleaving because `setState` clears it).

The store is a plain class, so tests need no singleton reset and no
new test dependencies (`runBlocking`/`async` come from the already
declared coroutines-core on the unit-test classpath).

## Negative audit accompanying this batch

No `!!`, `GlobalScope` or `runBlocking` hazards exist in app
sources; `collectAsState` sites remain the plain variant by
deliberate choice (single-activity UI, StateFlow values — the
lifecycle-aware variant changes collection windows for no measured
gain here). Recorded so the next audit does not re-derive it.
