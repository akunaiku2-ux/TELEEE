# ADR 0117 — Remove production-dead Formatters members (G4.6)

Status: Accepted (G4.6 batch). Pure UI cleanup; no behavior change.

## Context

Member-level occurrence audit of `Formatters`/`Validators`
(main+debug+test) found two helpers reachable only from tests:
`formatDurationMs` and `middleTruncate`. No production caller
exists: Drive currently renders a summary + honest wave note (no
per-file rows), the gallery composer emits `durationLabel = null`
(no duration source in the catalog contract yet), and filename
display uses plain Compose text. `formatBytes` and every
`Validators` member are production-used and stay.

## Decision

Delete both helpers and their tests, following the ConfirmDialog
precedent (ADR 0111): shared helpers return when a real caller
appears, not before. Reintroduction triggers are explicit:

- G2 Drive file rows -> extension-preserving truncation, but the
  reintroduced implementation must slice by Unicode code points,
  not `Char`s: the deleted version used `take`/`takeLast` on UTF-16
  units and could split a surrogate pair (emoji filenames), leaving
  lone surrogates in rendered text.
- Catalog media durations (when the G2 contract carries them) ->
  duration formatting at the composer/screen boundary.

## Limits

Occurrence audit over source sets, same method as ADR 0111;
no reflection-based callers exist in this Compose codebase.
