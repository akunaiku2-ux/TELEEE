# ADR 0107 — Issue #8 composition mapping + workflow-inventory reconciliation

Status: Accepted (G0.6 batch). Contract baseline `core-contract-v0.3.0`.

## Context

Two CORE items remained after the G0.5b batch:

1. **Issue #8 decision (CORE, comment 8227375104):** no one-to-one
   `drive_summary` / `gallery_items` endpoint is added to the contract.
   UI composes locally from paginated catalog operations with explicit
   pagination/work bounds and never shows fake aggregates; gallery
   content flows through the G2 stream/transfer operations (still
   `NI-G2`). App cache (UI-owned) and engine cache (CORE-owned,
   `clear_cache(category)` target `NI-G2`) stay separate in label and
   action; the undefined category taxonomy must not be invented by UI.
2. **Workflow-inventory mismatch (CORE checkpoint on Issue #4):** the
   G0 contract audit on `main` expects exactly the three CORE
   workflows, so `ci-core` fails on the UI branch that legitimately
   adds `ci-android-apk.yml` + `release.yml`. CORE's fix (ownership-
   aware `workflow_inventory`) lives in PR #7, which under the agreed
   UI-first sequence cannot merge before PR #6. CORE assigned the
   reconciliation to AGENT-UI.

## Decision

1. **Catalog composition.** `SovereignGateway` replaces the invented
   `driveSummary()`/`galleryItems()` one-to-one ops with one bounded
   page op `catalogPage(cursor, limit)` (production: typed
   `NotImplemented(G2)` stub). `CatalogPager` walks cursors with a
   hard bound (8 pages × 50 items), stops on a stuck cursor, and
   propagates the first page failure — no partial aggregates.
   `DriveSummaryComposer` aggregates only scanned non-folder items and
   carries an explicit `truncated` flag; `GalleryComposer` filters
   PHOTO/VIDEO locally. The debug preview gateway serves a small
   in-memory catalog so both views are exercisable without an engine.
2. **Cache separation.** Two distinct actions with distinct labels:
   "Clear app cache" (`CacheScanner`, UI dirs only, existing honest
   behavior) and "Clear engine cache" (gateway op, typed
   `NotImplemented(G2)` stub; no category parameter is invented).
   Neither action claims to perform the other.
3. **Workflow inventory.** `.github/scripts/verify_g0_contract.py`
   receives CORE PR #7's ownership-aware inventory fix **verbatim**
   (CORE_WORKFLOWS required, the two UI-owned workflows recognized,
   anything else rejected; self-test included), ported by AGENT-UI per
   the Issue #4 checkpoint instruction. When PR #7 later merges, this
   hunk is identical on both sides and resolves as a no-op. No other
   CORE-owned file is touched by UI.

## Honesty record

The original `ErrorMappingTest` (claimed by commit `dd1b4d8` and by
earlier PR #6 comments) never reached git — the file was lost in a
sandbox recovery before commit. It is recreated in this batch from
the actual 0.3.0 mapping APIs and executes for real from this batch
on; earlier green runs did not include it. Correcting the record
here rather than letting the claim stand.

## Consequences / not claimed

- G1/G2 FFI surfaces unchanged; catalog/stream/engine-cache ops stay
  honest `NI-G2` stubs in production. G1 remains blocked on the
  `core-wave1-ready` tag. **Not verified on a physical device**
  (`docs/device-test-checklist.md`).
- If CORE wants a one-shot summary or a cache-category taxonomy, that
  is a new `contract-change` handoff with signature + rationale.
