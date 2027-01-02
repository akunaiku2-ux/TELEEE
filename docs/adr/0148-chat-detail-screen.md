# ADR 0148 — G1.6: conversation detail screen + honesty fixes (About/Lab)

Status: Accepted (G1.6 batch). Feature code toward the G1 chat surface.

## What

Tapping a dialog row in the chats list previously did nothing — the
row had no click handler and no detail destination existed. G1.6 adds:

- `ChatDetailScreen` at route `chat_detail/{dialogId}` (Uri-encoded
  id via the pure `chatDetailRoute` helper in TeleeeRoot). Dialog
  rows are now clickable and navigate there.
- The detail body renders only `DialogUi` fields the engine already
  reported: code-point-safe avatar initial (ADR 0128 rule), name,
  GHOST PQC pill when ghost, last preview, unread count, last-activity
  label, peer id. Message history is explicitly deferred to the G2
  messages surface (Issue #9 spec) — the screen carries an honest
  note instead of inventing messages.
- Resolution goes through the pure `findDialogById` (first exact
  match, null when absent), pinned by `ChatDialogFilterTest`. Absent
  / empty / failed states reuse the shared Empty/Error states with
  refresh; the screen only refetches when nothing is rendered yet.
- The detail route is not a tab root, so the bottom bar hides there
  (existing isTabRoute rule, unchanged).

## Honesty fixes riding along

- `engineStateLabel` moves from LabScreen-private to
  `ui/components/Common.kt` so About reuses the localized label
  instead of the raw enum name (`snapshot.state.name.lowercase()`).
- Lab and About rendered TL layer `0` when the engine version was
  unknown — layer 0 does not exist. Both now render `…`; the two
  strings changed `%1$d` → `%1$s` (values passed as strings).

No contract, gateway, strings-parity, or navigation-rule changes
beyond the one new destination.
