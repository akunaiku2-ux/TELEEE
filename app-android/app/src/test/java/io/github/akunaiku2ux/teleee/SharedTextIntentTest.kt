package io.github.akunaiku2ux.teleee

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * G4.17: pins the untrusted-input acceptance rules for share intents
 * extracted from `MainActivity.handleIncomingIntent` (ADR 0140, BAB 24).
 * Action strings are the literal Android constants (compile-time consts,
 * inlined — no Android runtime needed to test the pure decision).
 */
class SharedTextIntentTest {

    private val send = "android.intent.action.SEND"
    private val view = "android.intent.action.VIEW"

    @Test
    fun sendOffersTrimmedNonBlankText() {
        assertEquals(
            "magnet:?xt=urn:btih:abc",
            sharedTextFromIntent(send, "  magnet:?xt=urn:btih:abc  ", null),
        )
        assertEquals("hello", sharedTextFromIntent(send, "hello", null))
    }

    @Test
    fun sendAcceptsAnyTextPlainByDesign() {
        // The SEND branch has no scheme restriction: the shared-text
        // dialog only previews and copies on explicit tap, and length is
        // capped downstream. Pinned so tightening it stays deliberate.
        assertEquals(
            "https://example.invalid/x",
            sharedTextFromIntent(send, "https://example.invalid/x", null),
        )
    }

    @Test
    fun sendRejectsBlankOrMissingText() {
        assertNull(sharedTextFromIntent(send, null, null))
        assertNull(sharedTextFromIntent(send, "", null))
        assertNull(sharedTextFromIntent(send, "   ", null))
    }

    @Test
    fun viewOffersOnlyMagnetUrisCaseInsensitively() {
        assertEquals(
            "magnet:?xt=urn:btih:abc",
            sharedTextFromIntent(view, null, "magnet:?xt=urn:btih:abc"),
        )
        assertEquals(
            "MAGNET:?xt=urn:btih:abc",
            sharedTextFromIntent(view, null, "  MAGNET:?xt=urn:btih:abc "),
        )
        assertEquals(
            "Magnet:?xt=1",
            sharedTextFromIntent(view, null, "Magnet:?xt=1"),
        )
    }

    @Test
    fun viewRejectsOtherSchemesAndMissingData() {
        assertNull(sharedTextFromIntent(view, null, "https://example.invalid/x"))
        assertNull(sharedTextFromIntent(view, null, "tg://resolve?domain=x"))
        assertNull(sharedTextFromIntent(view, null, "magnetx:?xt=1"))
        assertNull(sharedTextFromIntent(view, null, null))
        assertNull(sharedTextFromIntent(view, null, "  "))
    }

    @Test
    fun unknownOrMissingActionsAreIgnored() {
        assertNull(sharedTextFromIntent(null, "hello", "magnet:?xt=1"))
        assertNull(sharedTextFromIntent("android.intent.action.MAIN", "hello", "magnet:?xt=1"))
        assertNull(sharedTextFromIntent("com.example.CUSTOM", "hello", "magnet:?xt=1"))
    }

    @Test
    fun sendIgnoresDataStringAndViewIgnoresExtraText() {
        // Each action reads only its own channel, as before extraction.
        assertNull(sharedTextFromIntent(send, null, "magnet:?xt=1"))
        assertNull(sharedTextFromIntent(view, "magnet:?xt=1", null))
    }
}
