package io.github.akunaiku2ux.teleee.core

/**
 * Local composition of the Drive/Gallery views from bounded catalog
 * pages (Issue #8 AGENT-CORE decision, ADR 0107). CORE provides no
 * one-to-one `drive_summary` / `gallery_items` endpoint on contract
 * 0.3.0, and the UI must not invent one: it paginates `catalogPage`
 * with an explicit work bound and aggregates/filters locally. A page
 * failure aborts the composition (no partial fake aggregate); hitting
 * the bound marks the result truncated instead of presenting partial
 * counts as totals.
 */
object CatalogBounds {
    /** Maximum catalog pages one composition may fetch. */
    const val MAX_PAGES = 8

    /** Items requested per page. */
    const val PAGE_SIZE = 50
}

data class CatalogCollection(
    val items: List<CatalogItemUi>,
    /** True when the bounded scan stopped before the last page. */
    val truncated: Boolean,
)

object CatalogPager {
    suspend fun collect(
        fetch: suspend (cursor: String?, limit: Int) -> GatewayResult<CatalogPageUi>,
        maxPages: Int = CatalogBounds.MAX_PAGES,
        pageSize: Int = CatalogBounds.PAGE_SIZE,
    ): GatewayResult<CatalogCollection> {
        require(maxPages >= 1) { "maxPages must be >= 1" }
        require(pageSize >= 1) { "pageSize must be >= 1" }
        val items = mutableListOf<CatalogItemUi>()
        val seenCursors = mutableSetOf<String?>(null)
        var cursor: String? = null
        var pagesFetched = 0
        while (true) {
            val page = when (val result = fetch(cursor, pageSize)) {
                is GatewayResult.Success -> result.value
                is GatewayResult.Failure -> return result
            }
            items += page.items
            pagesFetched++
            val next = page.nextCursor
                ?: return GatewayResult.Success(CatalogCollection(items, truncated = false))
            if (pagesFetched >= maxPages || next in seenCursors) {
                // Work bound reached, or a stuck/cycling cursor: stop
                // honestly instead of looping, fetching a page twice,
                // or claiming completeness (the seen-set also covers
                // the immediate-repeat case next == cursor).
                return GatewayResult.Success(CatalogCollection(items, truncated = true))
            }
            seenCursors += next
            cursor = next
        }
    }
}

/**
 * Full Drive model (G1.7, ADR 0149): the summary counts plus every
 * scanned item verbatim, in engine order. Folders stay in [items]
 * (the summary's file count excludes them); nothing is re-sorted or
 * dropped between the pager and the list.
 */
data class DriveUi(
    val summary: DriveSummaryUi,
    val items: List<CatalogItemUi>,
)

/**
 * Local name filter for the Drive item list (G1.8, ADR 0150): a
 * blank query matches everything; otherwise a case-insensitive
 * substring match on the item name, with the query used exactly as
 * typed (spaces are significant — same semantics as the chats
 * filter, ADR 0138). Filtering never re-sorts: engine order stands.
 */
fun filterCatalogItems(items: List<CatalogItemUi>, query: String): List<CatalogItemUi> =
    if (query.isBlank()) items
    else items.filter { it.name.contains(query, ignoreCase = true) }

/**
 * Resolves one catalog item by id for the Drive item detail screen
 * (G1.11, ADR 0154): first exact match wins; null when the scanned
 * collection does not carry the id.
 */
fun findCatalogItemById(items: List<CatalogItemUi>, id: String): CatalogItemUi? =
    items.firstOrNull { it.id == id }

object DriveSummaryComposer {
    fun compose(collection: CatalogCollection): DriveSummaryUi {
        val files = collection.items.filter { it.kind != CatalogKind.FOLDER }
        return DriveSummaryUi(
            itemsScanned = collection.items.size,
            fileCount = files.size,
            totalBytes = files.sumOf { it.sizeBytes ?: 0L },
            truncated = collection.truncated,
        )
    }

    /** Summary + items for the Drive screen (G1.7, ADR 0149). */
    fun composeDrive(collection: CatalogCollection): DriveUi =
        DriveUi(summary = compose(collection), items = collection.items)
}

object GalleryComposer {
    /** Media-only view over a catalog collection (photos and videos). */
    fun mediaItems(items: List<CatalogItemUi>): List<GalleryItemUi> =
        items.filter { it.kind == CatalogKind.PHOTO || it.kind == CatalogKind.VIDEO }
            .map { GalleryItemUi(id = it.id, label = it.name, durationLabel = null, kind = it.kind, sizeBytes = it.sizeBytes) }
}
