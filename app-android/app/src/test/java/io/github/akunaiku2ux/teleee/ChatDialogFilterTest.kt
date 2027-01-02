package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.DialogUi
import io.github.akunaiku2ux.teleee.ui.screens.ChatFilter
import io.github.akunaiku2ux.teleee.ui.screens.filterDialogs
import io.github.akunaiku2ux.teleee.ui.screens.findDialogById
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * G4.15: pins the chats-list filtering rules extracted from
 * `ChatsScreen` (ADR 0138) — query over name/preview (case-insensitive,
 * matched as typed) combined with the ALL/UNREAD/GHOST chip.
 */
class ChatDialogFilterTest {

    private fun dialog(
        id: String = "1",
        name: String = "Alpha",
        preview: String = "hello",
        unread: Int = 0,
        ghost: Boolean = false,
    ) = DialogUi(id = id, name = name, preview = preview, unread = unread, timeLabel = "", ghost = ghost)

    private val dialogs = listOf(
        dialog(id = "1", name = "Alpha", preview = "see you", unread = 3),
        dialog(id = "2", name = "beta", preview = "ALPHA inside", unread = 0),
        dialog(id = "3", name = "Ghost chat", preview = "boo", unread = 1, ghost = true),
        dialog(id = "4", name = "Gamma", preview = "plain", unread = 0),
    )

    private fun ids(result: List<DialogUi>) = result.map { it.id }

    @Test
    fun blankQueryWithAllReturnsEverythingInOrder() {
        assertEquals(listOf("1", "2", "3", "4"), ids(filterDialogs(dialogs, "", ChatFilter.ALL)))
        assertEquals(listOf("1", "2", "3", "4"), ids(filterDialogs(dialogs, "   ", ChatFilter.ALL)))
    }

    @Test
    fun queryMatchesNameOrPreviewIgnoringCase() {
        // "alpha" hits dialog 1 by name and dialog 2 by preview.
        assertEquals(listOf("1", "2"), ids(filterDialogs(dialogs, "alpha", ChatFilter.ALL)))
        assertEquals(listOf("3"), ids(filterDialogs(dialogs, "BOO", ChatFilter.ALL)))
        assertEquals(emptyList<String>(), ids(filterDialogs(dialogs, "zzz", ChatFilter.ALL)))
    }

    @Test
    fun queryIsMatchedAsTypedNotTrimmed() {
        // Pins current semantics: surrounding spaces are literal, so a
        // padded query matches nothing (only fully-blank short-circuits).
        assertEquals(emptyList<String>(), ids(filterDialogs(dialogs, " alpha ", ChatFilter.ALL)))
    }

    @Test
    fun unreadAndGhostChipsFilterByFlag() {
        assertEquals(listOf("1", "3"), ids(filterDialogs(dialogs, "", ChatFilter.UNREAD)))
        assertEquals(listOf("3"), ids(filterDialogs(dialogs, "", ChatFilter.GHOST)))
    }

    @Test
    fun queryAndChipCombine() {
        // "a" appears in every name/preview; UNREAD keeps 1 and 3,
        // GHOST keeps only 3.
        assertEquals(listOf("1", "3"), ids(filterDialogs(dialogs, "a", ChatFilter.UNREAD)))
        assertEquals(listOf("3"), ids(filterDialogs(dialogs, "a", ChatFilter.GHOST)))
        assertEquals(emptyList<String>(), ids(filterDialogs(dialogs, "gamma", ChatFilter.UNREAD)))
    }

    @Test
    fun emptyInputStaysEmpty() {
        assertEquals(emptyList<DialogUi>(), filterDialogs(emptyList(), "x", ChatFilter.ALL))
    }

    @Test
    fun findDialogByIdResolvesPresentDialog() {
        assertEquals("3", findDialogById(dialogs, "3")?.id)
        assertEquals("Ghost chat", findDialogById(dialogs, "3")?.name)
    }

    @Test
    fun findDialogByIdReturnsNullWhenAbsent() {
        assertEquals(null, findDialogById(dialogs, "missing"))
        assertEquals(null, findDialogById(emptyList(), "1"))
    }

    @Test
    fun findDialogByIdReturnsFirstMatchOnDuplicateIds() {
        val dup = listOf(dialog(id = "9", name = "first"), dialog(id = "9", name = "second"))
        assertEquals("first", findDialogById(dup, "9")?.name)
    }
}
