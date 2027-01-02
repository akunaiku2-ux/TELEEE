package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.CatalogKind
import io.github.akunaiku2ux.teleee.core.GalleryItemUi
import io.github.akunaiku2ux.teleee.ui.screens.findGalleryItemById
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * G1.10: pins the media-detail resolution (ADR 0153) — first exact
 * match with an honest null when absent.
 */
class GalleryDetailTest {

    private fun item(id: String, label: String = "m-$id") =
        GalleryItemUi(id = id, label = label, durationLabel = null, kind = CatalogKind.PHOTO, sizeBytes = 10L)

    private val items = listOf(item("1"), item("2"), item("3"))

    @Test
    fun findGalleryItemByIdResolvesPresentItem() {
        assertEquals("m-2", findGalleryItemById(items, "2")?.label)
    }

    @Test
    fun findGalleryItemByIdReturnsNullWhenAbsent() {
        assertEquals(null, findGalleryItemById(items, "missing"))
        assertEquals(null, findGalleryItemById(emptyList(), "1"))
    }

    @Test
    fun findGalleryItemByIdReturnsFirstMatchOnDuplicateIds() {
        val dup = listOf(item("9", label = "first"), item("9", label = "second"))
        assertEquals("first", findGalleryItemById(dup, "9")?.label)
    }
}
