package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.CatalogBounds
import io.github.akunaiku2ux.teleee.core.CatalogCollection
import io.github.akunaiku2ux.teleee.core.CatalogItemUi
import io.github.akunaiku2ux.teleee.core.CatalogKind
import io.github.akunaiku2ux.teleee.core.CatalogPageUi
import io.github.akunaiku2ux.teleee.core.CatalogPager
import io.github.akunaiku2ux.teleee.core.DriveSummaryComposer
import io.github.akunaiku2ux.teleee.core.filterCatalogItems
import io.github.akunaiku2ux.teleee.core.findCatalogItemById
import io.github.akunaiku2ux.teleee.core.GalleryComposer
import io.github.akunaiku2ux.teleee.core.GatewayResult
import io.github.akunaiku2ux.teleee.core.UiError
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Issue #8 local composition (ADR 0107): bounded pagination, honest
 * truncation, failure propagation (no partial fake aggregates), and
 * media filtering — all over a fake page source, no engine involved.
 */
class CatalogComposerTest {

    private fun item(id: String, kind: CatalogKind, size: Long? = null) =
        CatalogItemUi(id = id, name = "$id.bin", kind = kind, sizeBytes = size)

    private fun pager(pages: Map<String?, CatalogPageUi>) =
        { cursor: String?, _: Int ->
            pages[cursor]?.let { GatewayResult.Success(it) }
                ?: GatewayResult.Failure(UiError.NotFound)
        }

    @Test
    fun collectSinglePageComplete() = runBlocking {
        val result = CatalogPager.collect(
            pager(mapOf(null to CatalogPageUi(listOf(item("a", CatalogKind.FILE, 10L)), null))),
        )
        val collection = (result as GatewayResult.Success).value
        assertEquals(1, collection.items.size)
        assertFalse(collection.truncated)
    }

    @Test
    fun collectFollowsCursorsUntilLastPage() = runBlocking {
        val result = CatalogPager.collect(
            pager(
                mapOf(
                    null to CatalogPageUi(listOf(item("a", CatalogKind.FILE)), "c2"),
                    "c2" to CatalogPageUi(listOf(item("b", CatalogKind.PHOTO)), null),
                ),
            ),
        )
        val collection = (result as GatewayResult.Success).value
        assertEquals(listOf("a", "b"), collection.items.map { it.id })
        assertFalse(collection.truncated)
    }

    @Test
    fun collectTruncatesAtWorkBound() = runBlocking {
        val result = CatalogPager.collect(
            pager(
                mapOf(
                    null to CatalogPageUi(listOf(item("a", CatalogKind.FILE)), "c2"),
                    "c2" to CatalogPageUi(listOf(item("b", CatalogKind.FILE)), "c3"),
                    "c3" to CatalogPageUi(listOf(item("c", CatalogKind.FILE)), null),
                ),
            ),
            maxPages = 2,
        )
        val collection = (result as GatewayResult.Success).value
        assertEquals(listOf("a", "b"), collection.items.map { it.id })
        assertTrue(collection.truncated)
    }

    @Test
    fun collectStopsOnStuckCursor() = runBlocking {
        val result = CatalogPager.collect(
            pager(
                mapOf(
                    null to CatalogPageUi(listOf(item("a", CatalogKind.FILE)), "x"),
                    "x" to CatalogPageUi(listOf(item("b", CatalogKind.FILE)), "x"),
                ),
            ),
        )
        val collection = (result as GatewayResult.Success).value
        assertEquals(listOf("a", "b"), collection.items.map { it.id })
        assertTrue(collection.truncated)
    }

    @Test
    fun collectStopsOnCursorCycleWithoutDuplicatingPages() = runBlocking {
        var fetches = 0
        val scripted = pager(
            mapOf(
                null to CatalogPageUi(listOf(item("p0", CatalogKind.FILE)), "a"),
                "a" to CatalogPageUi(listOf(item("p1", CatalogKind.FILE)), "b"),
                "b" to CatalogPageUi(listOf(item("p2", CatalogKind.FILE)), "a"),
            ),
        )
        val counting = { cursor: String?, limit: Int ->
            fetches++
            scripted(cursor, limit)
        }
        val result = CatalogPager.collect(counting)
        val collection = (result as GatewayResult.Success).value
        // Cycle a->b->a must stop at the repeat: each page counted once,
        // no fourth fetch, and the partial scan is honestly truncated.
        assertEquals(listOf("p0", "p1", "p2"), collection.items.map { it.id })
        assertTrue(collection.truncated)
        assertEquals(3, fetches)
    }

    @Test
    fun collectStopsWhenCursorReturnsToFirstHop() = runBlocking {
        val result = CatalogPager.collect(
            pager(
                mapOf(
                    null to CatalogPageUi(listOf(item("p0", CatalogKind.FILE)), "a"),
                    "a" to CatalogPageUi(listOf(item("p1", CatalogKind.FILE)), "a"),
                ),
            ),
        )
        val collection = (result as GatewayResult.Success).value
        assertEquals(listOf("p0", "p1"), collection.items.map { it.id })
        assertTrue(collection.truncated)
    }

    @Test
    fun collectPropagatesPageFailureWithoutPartialResult() = runBlocking {
        val fetch = { cursor: String?, _: Int ->
            if (cursor == null) {
                GatewayResult.Success(CatalogPageUi(listOf(item("a", CatalogKind.FILE)), "c2"))
            } else {
                GatewayResult.Failure(UiError.Network)
            }
        }
        val result = CatalogPager.collect(fetch)
        val failure = result as GatewayResult.Failure
        assertEquals(UiError.Network, failure.error)
    }

    @Test
    fun driveSummaryExcludesFoldersAndSumsKnownSizes() {
        val summary = DriveSummaryComposer.compose(
            CatalogCollection(
                items = listOf(
                    item("dir", CatalogKind.FOLDER, 1_000L),
                    item("p", CatalogKind.PHOTO, 200L),
                    item("v", CatalogKind.VIDEO, null),
                    item("d", CatalogKind.DOCUMENT, 300L),
                    item("f", CatalogKind.FILE, 50L),
                ),
                truncated = true,
            ),
        )
        assertEquals(5, summary.itemsScanned)
        assertEquals(4, summary.fileCount)
        assertEquals(550L, summary.totalBytes)
        assertTrue(summary.truncated)
    }

    @Test
    fun galleryComposerKeepsOnlyPhotoAndVideoInOrder() {
        val media = GalleryComposer.mediaItems(
            listOf(
                item("a", CatalogKind.FILE),
                item("p", CatalogKind.PHOTO),
                item("au", CatalogKind.AUDIO),
                item("v", CatalogKind.VIDEO),
                item("d", CatalogKind.DOCUMENT),
            ),
        )
        assertEquals(listOf("p", "v"), media.map { it.id })
        assertTrue(media.all { it.durationLabel == null })
    }

    @Test
    fun boundsAreExplicitAndFinite() {
        assertEquals(8, CatalogBounds.MAX_PAGES)
        assertEquals(50, CatalogBounds.PAGE_SIZE)
        assertEquals(400, CatalogBounds.MAX_PAGES * CatalogBounds.PAGE_SIZE)
    }

    @Test
    fun composeDriveKeepsEveryItemIncludingFoldersInOrder() {
        val collection = CatalogCollection(
            items = listOf(
                item("f1", CatalogKind.FOLDER),
                item("a", CatalogKind.FILE, 10L),
                item("p", CatalogKind.PHOTO, 20L),
            ),
            truncated = true,
        )
        val drive = DriveSummaryComposer.composeDrive(collection)
        // Items verbatim (folders included), engine order preserved.
        assertEquals(listOf("f1", "a", "p"), drive.items.map { it.id })
        // Summary still follows the established rules.
        assertEquals(3, drive.summary.itemsScanned)
        assertEquals(2, drive.summary.fileCount)
        assertEquals(30L, drive.summary.totalBytes)
        assertTrue(drive.summary.truncated)
    }

    @Test
    fun filterCatalogItemsBlankQueryMatchesAllAsTypedOtherwise() {
        val items = listOf(
            item("1", CatalogKind.FILE).copy(name = "Alpha Report.pdf"),
            item("2", CatalogKind.FILE).copy(name = "beta notes.txt"),
            item("3", CatalogKind.FILE).copy(name = "x a.bin"),
        )
        // Blank (incl. whitespace-only) matches everything, in order.
        assertEquals(items, filterCatalogItems(items, ""))
        assertEquals(items, filterCatalogItems(items, "   "))
        // Case-insensitive substring on the name.
        assertEquals(listOf("1"), filterCatalogItems(items, "ALPHA").map { it.id })
        assertEquals(listOf("2"), filterCatalogItems(items, "Notes").map { it.id })
        // As typed: a leading space is significant, not trimmed away.
        assertEquals(listOf("3"), filterCatalogItems(items, " a").map { it.id })
        // No match -> empty (the screen shows its no-match text).
        assertEquals(emptyList<CatalogItemUi>(), filterCatalogItems(items, "zzz"))
    }

    @Test
    fun mediaItemsCarryKindAndSizeFromCatalog() {
        val media = GalleryComposer.mediaItems(
            listOf(
                item("p", CatalogKind.PHOTO, 42L),
                item("v", CatalogKind.VIDEO, null),
                item("f", CatalogKind.FILE, 7L),
            ),
        )
        assertEquals(listOf("p", "v"), media.map { it.id })
        assertEquals(CatalogKind.PHOTO, media[0].kind)
        assertEquals(42L, media[0].sizeBytes)
        assertEquals(CatalogKind.VIDEO, media[1].kind)
        assertEquals(null, media[1].sizeBytes)
    }

    @Test
    fun findCatalogItemByIdResolvesFirstExactMatchOrNull() {
        val items = listOf(
            item("f", CatalogKind.FOLDER),
            item("a", CatalogKind.FILE, 10L),
            item("a2", CatalogKind.FILE, 10L).copy(id = "a"),
        )
        assertEquals("a.bin", findCatalogItemById(items, "a")?.name)
        assertEquals(CatalogKind.FOLDER, findCatalogItemById(items, "f")?.kind)
        assertEquals(null, findCatalogItemById(items, "missing"))
        assertEquals(null, findCatalogItemById(emptyList(), "a"))
    }
}
