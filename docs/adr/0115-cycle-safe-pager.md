# ADR 0115 — Cycle-safe catalogue pagination (G4.4)

Status: Accepted (G4.4 batch). Pure UI; contract unchanged.

## Context

`CatalogPager.collect` (ADR 0107) bounds work at 8 pages x 50 items
and stopped on an immediately stuck cursor (`next == cursor`). A
multi-hop cursor cycle (A->B->A) evaded that check: pages were
re-fetched until the work bound, duplicating items in the Drive
summary / gallery aggregate (inflated scanned counts and byte
totals), albeit still flagged `truncated`.

## Decision

Track every cursor already used (the initial `null` plus each
followed `nextCursor`) in a seen-set; stop with `truncated = true`
as soon as a `nextCursor` repeats — before any duplicate fetch.
This subsumes the immediate-repeat case. Normal forward paging,
work-bound truncation, and failure propagation are unchanged;
existing tests pin all three, two new tests pin cycle behavior and
exact fetch counts.

## Limits

A misbehaving engine returning fresh cursors forever is still
bounded by MAX_PAGES and reported truncated — honest, per ADR 0107.
Overflow of `totalBytes` would need ~400 items near Long.MAX_VALUE
sizes from real metadata; not a reachable concern at the bound.
