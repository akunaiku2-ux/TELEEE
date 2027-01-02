# ADR 0153 — G1.10: media detail screen + enriched gallery model

Status: Accepted (G1.10 batch). Feature code completing the
tap-destination pattern (G1.6 chats, G1.9 transfers) for Gallery;
no contract change.

## What

- `GalleryItemUi` gains `kind: CatalogKind = OTHER` and
  `sizeBytes: Long? = null`. The catalog already carried both; the
  composer silently dropped them when mapping to the gallery model.
  Defaults keep existing constructions source-compatible.
- `GalleryComposer.mediaItems` now carries kind + size through.
- Gallery cells are clickable and show the size when reported;
  tapping opens `MediaDetailScreen` at `media_detail/{itemId}`
  (Uri-encoded id, pure `mediaDetailRoute` helper): icon, label,
  localized kind (Photo/Video when applicable), size, duration
  label when present, and an honest note that opening/playing
  media waits for the G2 media surface (Issue #9).
- Resolution via pure `findGalleryItemById` (first exact match,
  null when absent), pinned by `GalleryDetailTest`; the composer
  enrichment is pinned by
  `CatalogComposerTest.mediaItemsCarryKindAndSizeFromCatalog`.
  Absent/empty/failed states reuse the shared states with refresh,
  mirroring G1.6/G1.9. The detail route is not a tab root (bottom
  bar hidden there, unchanged rule).
