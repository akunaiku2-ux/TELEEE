package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.Validators
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class FormattersTest {

    @Test
    fun formatBytes_usesBinaryUnits() {
        assertEquals("0 B", Formatters.formatBytes(0))
        assertEquals("512 B", Formatters.formatBytes(512))
        assertEquals("1.0 KiB", Formatters.formatBytes(1024))
        assertEquals("1.5 MiB", Formatters.formatBytes((1.5 * 1024 * 1024).toLong()))
        assertEquals("2.0 GiB", Formatters.formatBytes(2L * 1024 * 1024 * 1024))
    }

    @Test
    fun formatDurationMs_hoursAndMinutes() {
        assertEquals("0:00", Formatters.formatDurationMs(0))
        assertEquals("0:05", Formatters.formatDurationMs(5_000))
        assertEquals("12:34", Formatters.formatDurationMs(754_000))
        assertEquals("1:02:03", Formatters.formatDurationMs(3_723_000))
    }

    @Test
    fun middleTruncate_keepsExtensionVisible() {
        val result = Formatters.middleTruncate("very-long-report-final-name.pdf", 16)
        assertTrue(result.endsWith(".pdf"))
        assertTrue("length was ${result.length}", result.length <= 16)
        assertEquals("short.pdf", Formatters.middleTruncate("short.pdf", 16))
    }

    @Test
    fun validators_acceptAndRejectExpectedShapes() {
        assertTrue(Validators.isValidApiId("1234567"))
        assertFalse(Validators.isValidApiId("1234a"))
        assertFalse(Validators.isValidApiId("123"))
        assertTrue(Validators.isValidApiHash("0123456789abcdef0123456789abcdef"))
        assertFalse(Validators.isValidApiHash("xyz"))
        assertTrue(Validators.isValidPhone("+62 812-3456-7890"))
        assertEquals("+6281234567890", Validators.normalizePhone("+62 812-3456-7890"))
        assertFalse(Validators.isValidPhone("08123456789"))
        assertTrue(Validators.isValidLoginCode("12345"))
        assertFalse(Validators.isValidLoginCode("12a45"))
    }

    @Test
    fun localOrPrivateHost_detection() {
        assertTrue(Validators.isLocalOrPrivateHost("http://127.0.0.1:8080/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://192.168.1.10/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://10.0.0.2/file"))
        assertTrue(Validators.isLocalOrPrivateHost("https://172.20.1.1/file"))
        assertFalse(Validators.isLocalOrPrivateHost("https://172.32.1.1/file"))
        assertFalse(Validators.isLocalOrPrivateHost("https://example.com/file.bin"))
    }
}
