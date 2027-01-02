package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.JobUi
import io.github.akunaiku2ux.teleee.ui.screens.findJobById
import io.github.akunaiku2ux.teleee.ui.screens.percentOf
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * G1.9: pins the transfer-detail resolution and percent display
 * (ADR 0152) — lookup is first-exact-match with an honest null,
 * percent is rounded and clamped to 0..100.
 */
class JobDetailTest {

    private fun job(id: String, title: String = "t-$id", progress: Float? = null) =
        JobUi(id = id, title = title, status = "running", progress = progress)

    private val jobs = listOf(job("1"), job("2", progress = 0.5f), job("3"))

    @Test
    fun findJobByIdResolvesPresentJob() {
        assertEquals("t-2", findJobById(jobs, "2")?.title)
    }

    @Test
    fun findJobByIdReturnsNullWhenAbsent() {
        assertEquals(null, findJobById(jobs, "missing"))
        assertEquals(null, findJobById(emptyList(), "1"))
    }

    @Test
    fun findJobByIdReturnsFirstMatchOnDuplicateIds() {
        val dup = listOf(job("9", title = "first"), job("9", title = "second"))
        assertEquals("first", findJobById(dup, "9")?.title)
    }

    @Test
    fun percentOfRoundsAndClamps() {
        assertEquals(0, percentOf(0f))
        assertEquals(50, percentOf(0.5f))
        assertEquals(100, percentOf(1f))
        assertEquals(100, percentOf(1.7f))
        assertEquals(0, percentOf(-0.2f))
        assertEquals(33, percentOf(0.334f))
    }
}
