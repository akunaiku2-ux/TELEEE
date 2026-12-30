# ADR-0102: PdfRenderer mutex, Coil thumbnail pipeline, no-big-download rule

- Status: **ACCEPTED as design decision; implementation in G2** (2026-12-30).
- Owner: AGENT-UI.

## Context

PDFs up to hundreds of pages must scroll/zoom without OOM or crashes, and
thumbnails must appear everywhere (Drive, Gallery, Chat, DocumentsProvider)
without ever downloading whole large files (UI-HC-12).

## Decision

- **PDF:** a single `PdfRenderer` guarded by one `Mutex` (only one page
  rendered at a time), `page.close()` in `finally`, renderer/FD closed on
  exit, LRU bitmap recycling with a total-bytes budget, cancel-stale-render
  on fast page jumps. Continuous vertical scroll + per-page toggle, pinch to
  3× with sharp re-render, page scrubber, last-page resume. Password PDFs:
  support only where the platform API allows; otherwise friendly message +
  external option. Corrupt PDFs never crash the viewer.
- **Thumbnails (Coil 3):** three-tier `Fetcher` — (1) disk cache
  `cache/thumbs/`, (2) local offline file, (3) small Telegram
  `Document.thumbs`/`strippedThumb` only. Video files are never downloaded
  for thumbnails. Requests cancel when items leave the screen; failures are
  negatively cached briefly. Encrypted-drive thumbnails are never stored as
  plaintext without the stated policy (locked drive ⇒ placeholder).
- **Upload previews:** `PreviewGenerator` produces ≤512px thumbs
  (EXIF-corrected, `MediaMetadataRetriever.release()`, PDF page 1, Office/
  EPUB covers via the Rust extractor bridge) and sizes attachments to the
  contract's Telegram thumbnail limits.

## Consequences

- G2 owns: Coil 3 integration, `PdfPageCache`, `TelegramThumbFetcher`,
  `FullImageFetcher`, `PreviewGenerator`, and the 20-coroutine parallel-render
  safety test behind the mutex (BAB 17.4).
- PDF rendering from untrusted files runs in-process in G2; isolated-process
  rendering is reconsidered if the threat model (core `docs/security.md`)
  demands it.
