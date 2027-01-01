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

    @Test
    fun localOrPrivateHost_encodedAndEdgeForms() {
        // Cloud-metadata link-local and other non-public IPv4 ranges.
        assertTrue(Validators.isLocalOrPrivateHost("http://169.254.169.254/latest/meta-data/"))
        assertTrue(Validators.isLocalOrPrivateHost("http://100.64.0.1/file"))
        assertFalse(Validators.isLocalOrPrivateHost("http://100.128.0.1/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://0.1.2.3/file"))
        // inet_aton encodings of 127.0.0.1 / 192.168.0.1.
        assertTrue(Validators.isLocalOrPrivateHost("http://2130706433/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://0x7f000001/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://0177.0.0.1/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://127.1/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://3232235521/file"))
        // Encoded PUBLIC address stays allowed by this guard.
        assertFalse(Validators.isLocalOrPrivateHost("http://134744072/file")) // 8.8.8.8
        // Trailing dot, case, mDNS/localhost suffixes, userinfo trick.
        assertTrue(Validators.isLocalOrPrivateHost("http://localhost./file"))
        assertTrue(Validators.isLocalOrPrivateHost("HTTP://LOCALHOST/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://printer.local/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://app.localhost/file"))
        assertTrue(Validators.isLocalOrPrivateHost("https://example.com@127.0.0.1/file"))
        // IPv6 literal forms.
        assertTrue(Validators.isLocalOrPrivateHost("http://[::1]/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://[0:0:0:0:0:0:0:1]/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://[fd00::1]/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://[fc12:3456::1]/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://[fe80::1]/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://[::ffff:127.0.0.1]/file"))
        assertTrue(Validators.isLocalOrPrivateHost("http://[::ffff:7f00:1]/file"))
        assertFalse(Validators.isLocalOrPrivateHost("http://[::ffff:8.8.8.8]/file"))
        assertFalse(Validators.isLocalOrPrivateHost("http://[2606:4700:4700::1111]/file"))
    }

    @Test
    fun takeCodePoints_neverSplitsSurrogatePairs() {
        val fire = "\uD83D\uDD25" // 🔥 as surrogate pair
        val text = fire.repeat(5)
        val cut = Formatters.takeCodePoints(text, 3)
        assertEquals(fire.repeat(3), cut)
        // Every code point in the result is well-formed (no lone surrogates):
        // re-encoding the code points must reproduce the string exactly.
        val rebuilt = StringBuilder()
        var i = 0
        while (i < cut.length) {
            val cp = cut.codePointAt(i)
            rebuilt.appendCodePoint(cp)
            i += Character.charCount(cp)
        }
        assertEquals(cut, rebuilt.toString())
    }

    @Test
    fun takeCodePoints_firstCodePointOfEmojiName() {
        // G4.11 avatar-initial use case: an emoji-led dialog name must
        // yield the whole emoji, never a lone high surrogate.
        val fire = "\uD83D\uDD25"
        assertEquals(fire, Formatters.takeCodePoints(fire + " огня", 1))
        assertEquals("Д", Formatters.takeCodePoints("дом", 1))
        assertEquals("", Formatters.takeCodePoints("", 1))
    }

    @Test
    fun takeCodePoints_shortAndExactInputsUnchanged() {
        assertEquals("abc", Formatters.takeCodePoints("abc", 3))
        assertEquals("abc", Formatters.takeCodePoints("abc", 10))
        assertEquals("", Formatters.takeCodePoints("abc", 0))
        assertEquals("ab", Formatters.takeCodePoints("abcd", 2))
    }
}
