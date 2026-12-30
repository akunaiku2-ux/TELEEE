package io.github.akunaiku2ux.teleee.platform

import android.content.Context
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

enum class CacheDirKind { CACHE, FILES, CODE_CACHE }

data class DirSize(val kind: CacheDirKind, val bytes: Long)

data class CacheChild(val name: String, val sizeBytes: Long, val protectedEntry: Boolean)

/** Pure planning for cache clearing; unit-tested without Android (BAB 17.4). */
object CachePlanner {
    fun reclaimableBytes(children: List<CacheChild>, includeProtected: Boolean): Long =
        children
            .filter { includeProtected || !it.protectedEntry }
            .sumOf { it.sizeBytes }
}

/**
 * Real filesystem accounting for Settings → Storage & cache (BAB 13).
 * Offline Pins live under filesDir/offline_pins and are protected from every
 * clear operation unless the user explicitly opts in.
 */
class CacheScanner(private val context: Context) {

    suspend fun scan(): List<DirSize> = withContext(Dispatchers.IO) {
        listOf(
            DirSize(CacheDirKind.CACHE, dirSize(context.cacheDir)),
            DirSize(CacheDirKind.FILES, dirSize(context.filesDir)),
            DirSize(CacheDirKind.CODE_CACHE, dirSize(context.codeCacheDir)),
        )
    }

    /** Deletes cacheDir + codeCacheDir contents except protected entries. */
    suspend fun clearCache(): Long = withContext(Dispatchers.IO) {
        var freed = 0L
        for (root in listOf(context.cacheDir, context.codeCacheDir)) {
            val children = root.listFiles() ?: continue
            for (child in children) {
                if (isProtectedName(child.name)) continue
                freed += dirSize(child)
                deleteRecursively(child)
            }
        }
        freed
    }

    private fun isProtectedName(name: String): Boolean =
        name == PROTECTED_DIR || name.startsWith("offline_pins")

    private fun dirSize(file: File?): Long {
        if (file == null || !file.exists()) return 0L
        if (file.isFile) return runCatching { file.length() }.getOrDefault(0L)
        var total = 0L
        file.walkTopDown().forEach { node ->
            if (node.isFile) total += runCatching { node.length() }.getOrDefault(0L)
        }
        return total
    }

    private fun deleteRecursively(file: File) {
        runCatching {
            if (file.isDirectory) {
                file.listFiles()?.forEach { deleteRecursively(it) }
            }
            file.delete()
        }
    }

    companion object {
        const val PROTECTED_DIR = "offline_pins"
    }
}
