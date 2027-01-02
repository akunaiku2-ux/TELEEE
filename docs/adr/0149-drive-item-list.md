# ADR 0149 — G1.7: Drive catalog item list

Status: Accepted (G1.7 batch). Feature code on the existing catalog
contract (ADR 0107 composition unchanged).

## What

The Drive screen composed a summary (counts + total bytes) from the
bounded catalog scan and then discarded the items themselves. G1.7
renders them:

- `DriveUi` (summary + items verbatim, engine order, folders
  included) replaces `DriveSummaryUi` as the `_drive` state payload.
  `DriveSummaryComposer.composeDrive` builds it from the same
  `CatalogCollection`; summary rules are untouched.
- DriveScreen shows a sectioned LazyColumn under the summary: kind
  icon (folder/image/video/audio/document), name (single line,
  ellipsis), and size via `Formatters.formatBytes` — or `—` when the
  engine reported no size (typical for folders).
- Rows are display-only. Opening or downloading items belongs to
  the G2 engine surface (Issue #9); nothing here pretends otherwise.

## Pin

`CatalogComposerTest.composeDriveKeepsEveryItemIncludingFoldersInOrder`
pins verbatim, in-order item retention (folders included) alongside
the unchanged summary arithmetic and truncation flag.
