# ADR 0138 — G4.15: chat dialog filtering extracted and pinned

Status: Accepted (G4.15 batch). Refactor + tests; no behavior change.

## What

The chats-list rules (free-text query over name/preview,
case-insensitive; ALL/UNREAD/GHOST folder chip) lived inline inside
the `ChatsScreen` composable, untestable without a composition. They
are extracted verbatim to `ui/screens/ChatDialogFilter.kt`
(`ChatFilter` + `filterDialogs`, internal — the `AuthReducer`
convention), and `ChatsScreen` now calls the pure function.

## Semantics preserved, including the sharp edge

The query is matched **as typed**: only a fully blank query
short-circuits to match-all; `" alpha "` (padded) matches nothing.
A test pins this so a future trim "improvement" is a deliberate,
reviewed behavior change rather than an accident of refactoring.
Order is preserved; query and chip combine conjunctively.

## Scope note

`DriveScreen`/`GalleryScreen`/`LabScreen` contain no inline
`.filter {}` list rules to extract (checked); `CachePlanner` was
already extracted and pinned. `CacheScanner`'s filesystem walk stays
Context-bound by design.
