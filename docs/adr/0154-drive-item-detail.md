# ADR 0154 — G1.11: Drive item detail screen

Status: Accepted (G1.11 batch). Completes the tap-destination
pattern for the fourth list surface; no contract change.

## What

Drive item rows (G1.7) were the last display-only rows. They now
open `DriveItemDetailScreen` at `drive_item/{itemId}`:

- Body from the already-scanned `CatalogItemUi`: large kind icon
  (the G1.7 `kindIcon` mapping, now `internal` so the detail can
  reuse it), name, localized kind label for every `CatalogKind`
  (Photo/Video reuse the G1.10 media strings), size when reported,
  and the item id.
- Opening/downloading does not exist in the contract; an honest
  note points at the G2 file surface (Issue #9) instead of fake
  actions.
- Resolution via pure core `findCatalogItemById` next to
  `filterCatalogItems`, pinned in `CatalogComposerTest`
  (first-exact-match including duplicate ids, folder kind carried,
  honest nulls). Absent/empty/failed states reuse the shared
  states with refresh, mirroring G1.6/G1.9/G1.10.

With this, every list surface (chats, transfers, gallery, drive)
has an honest tap destination that renders only what the engine
already reported, and lights up with real actions when the
respective G2 surfaces land.
