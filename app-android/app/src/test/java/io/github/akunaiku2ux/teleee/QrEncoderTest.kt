package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.QrEncoder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * QR rendering is a pure-UI concern (works against the preview gateway
 * today and the real G1 challenge tomorrow). These tests pin the
 * encoder contract the composable relies on.
 */
class QrEncoderTest {

    @Test
    fun encodesLoginUrlToMatrix() {
        val matrix = QrEncoder.encode("https://t.me/preview-qr-do-not-use-in-production")
        assertNotNull(matrix)
        matrix!!
        assertTrue(matrix.width > 0)
        assertTrue(matrix.height > 0)
        var dark = 0
        for (y in 0 until matrix.height) {
            for (x in 0 until matrix.width) {
                if (matrix.get(x, y)) dark++
            }
        }
        assertTrue("expected dark modules", dark > 0)
        assertTrue("expected quiet/background modules too", dark < matrix.width * matrix.height)
    }

    @Test
    fun encodingIsDeterministic() {
        val a = QrEncoder.encode("https://t.me/example")
        val b = QrEncoder.encode("https://t.me/example")
        assertNotNull(a)
        assertEquals(a.toString(), b.toString())
    }

    @Test
    fun emptyAndOversizedPayloadsReturnNull() {
        assertNull(QrEncoder.encode(""))
        assertNull(QrEncoder.encode("x".repeat(10_000)))
    }
}
