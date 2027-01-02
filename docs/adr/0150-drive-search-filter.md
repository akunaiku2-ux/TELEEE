# ADR 0150 — G1.8: Drive item search filter

Status: Accepted (G1.8 batch). UI-local filtering over the G1.7
item list; no contract change.

## What

The Drive item list (ADR 0149) gains a local search field, shown
only when the catalog has items:

- Pure `filterCatalogItems(items, query)` in CatalogComposer.kt:
  blank query (incl. whitespace-only) matches all; otherwise
  case-insensitive substring on the item name with the query used
  exactly as typed (spaces significant). Identical semantics to
  the chats filter (ADR 0138); engine order is never re-sorted.
- DriveScreen holds the query in `rememberSaveable` state, renders
  an `OutlinedTextField` above the list, and shows an honest
  no-match line when the filter yields nothing (vs. the section
  simply vanishing).
- Pinned by `CatalogComposerTest.filterCatalogItemsBlankQueryMatchesAllAsTypedOtherwise`
  (blank, case-insensitive, as-typed space, no-match cases).

Filtering is over the already-scanned bounded collection — the
search never claims to scan beyond what the pager fetched, and
the truncated note from G1.7 still applies verbatim.
