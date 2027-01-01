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
