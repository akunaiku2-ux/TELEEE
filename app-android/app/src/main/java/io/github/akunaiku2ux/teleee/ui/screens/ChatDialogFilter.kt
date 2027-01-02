package io.github.akunaiku2ux.teleee.ui.screens

import io.github.akunaiku2ux.teleee.core.DialogUi

internal enum class ChatFilter { ALL, UNREAD, GHOST }

/**
 * Local dialog filtering for the chats list (BAB 9.1): free-text query
 * over name/preview plus the folder chip. Extracted verbatim from
 * `ChatsScreen` in G4.15 (ADR 0138) so the rules are unit-pinnable
 * without a composition. Semantics preserved exactly: the query is
 * matched as typed (only blank queries short-circuit to match-all).
 */
internal fun filterDialogs(
    dialogs: List<DialogUi>,
    query: String,
    filter: ChatFilter,
): List<DialogUi> = dialogs.filter { dialog ->
    val matchesQuery = query.isBlank() ||
        dialog.name.contains(query, ignoreCase = true) ||
        dialog.preview.contains(query, ignoreCase = true)
    val matchesFilter = when (filter) {
        ChatFilter.ALL -> true
        ChatFilter.UNREAD -> dialog.unread > 0
        ChatFilter.GHOST -> dialog.ghost
    }
    matchesQuery && matchesFilter
}

/**
 * Resolves one dialog by id for the conversation detail screen
 * (G1.6, ADR 0148): first exact match wins; null when the engine's
 * current dialog list does not carry the id (deleted elsewhere, or
 * the list was refreshed without it) — the detail screen then shows
 * its honest not-found state instead of stale data.
 */
internal fun findDialogById(dialogs: List<DialogUi>, id: String): DialogUi? =
    dialogs.firstOrNull { it.id == id }
