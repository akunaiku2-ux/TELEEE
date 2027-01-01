package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.viewmodel.prependCapped
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/**
 * G4.18: pins the lab-log list rule extracted for the atomic
 * `StateFlow.update` conversion (ADR 0141) — newest first, tail
 * beyond the cap dropped.
 */
class PrependCappedTest {

    @Test
    fun prependsNewestFirst() {
        assertEquals(listOf("a"), prependCapped(emptyList(), "a", 100))
        assertEquals(listOf("b", "a"), prependCapped(listOf("a"), "b", 100))
    }

    @Test
    fun capDropsOldestTailEntries() {
        val capped = prependCapped(listOf("c", "b", "a"), "d", 3)
        assertEquals(listOf("d", "c", "b"), capped)
    }

    @Test
    fun exactlyAtCapKeepsEverything() {
        assertEquals(listOf("c", "b", "a"), prependCapped(listOf("b", "a"), "c", 3))
    }

    @Test
    fun zeroCapYieldsEmpty() {
        assertEquals(emptyList<String>(), prependCapped(listOf("a"), "b", 0))
        assertEquals(emptyList<String>(), prependCapped(emptyList(), "b", 0))
    }

    @Test
    fun negativeCapIsRejected() {
        assertThrows(IllegalArgumentException::class.java) {
            prependCapped(emptyList(), "a", -1)
        }
    }

    @Test
    fun successivePrependsStayNewestFirstAndBounded() {
        var log = emptyList<Int>()
        repeat(250) { log = prependCapped(log, it, 100) }
        assertEquals(100, log.size)
        assertEquals(249, log.first())
        assertEquals(150, log.last())
    }
}
