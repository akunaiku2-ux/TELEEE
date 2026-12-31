# ADR 0113 — G4.2 audit trio: icon accessibility, format parity, preview parity

Status: Accepted (G4.2 batch). Two negative results, one alignment.

## Icon accessibility (negative result — no change)

Every `contentDescription = null` icon in main sources sits beside a
text label that carries the meaning (status Check/Close next to
PASS/FAIL text, chevron on labelled setting rows, gallery kind glyph
next to item label+duration, Add icon inside a labelled TextButton).
All three `IconButton`s (Auth/Lab/Settings back) carry descriptions,
and the Chats FAB Lock icon is described. Nothing to fix.

## String format parity (negative result — no change)

15 of 247 strings carry format specifiers; EN vs ID specifier
sequences (explicit indices and types) match on all keys. No runtime
format-crash risk found. (Key parity itself is pinned by
`StringsParityTest`.)

## Preview-gateway parity (one alignment)

`PreviewSovereignGateway` (debug source set) mirrors production
semantics closely: challenge auth flow, honest NI-G2 for
`clearEngineCache`. One divergence fixed here: preview `catalogPage`
only lower-clamped `limit`; it now clamps to
`CatalogBounds.PAGE_SIZE` (50) exactly like the production contract,
so previews cannot show paging behavior the composer would reject.

Deliberate, documented divergences retained: preview `dialogs()` and
non-local `checkDownloadUrl` return Success so debug builds can show
populated states (the class header states this purpose); production
returns NI-G3/NI-G2. Preview version is labelled `0.1.0-preview`.
The static gate still blocks any release reachability of this class.
