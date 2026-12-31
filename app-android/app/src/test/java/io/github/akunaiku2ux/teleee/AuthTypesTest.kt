package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.CodeInput
import io.github.akunaiku2ux.teleee.core.LoginChallenge
import io.github.akunaiku2ux.teleee.core.LoginResultUi
import io.github.akunaiku2ux.teleee.core.PhoneInput
import io.github.akunaiku2ux.teleee.core.QrChallenge
import io.github.akunaiku2ux.teleee.core.SecretInput
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Challenge-based auth boundary shapes (contract 0.3.0 handoff §3):
 * secrets are redacted in string form and never logged; challenge
 * values are opaque carriers between engine calls.
 *
 * Recreated in the G0.7 batch: the G0.5b original never reached git
 * (same lost-before-commit cause as ErrorMappingTest; see ADR 0108),
 * so earlier green runs did NOT execute these assertions.
 */
class AuthTypesTest {

    @Test
    fun secretInputNeverLeaksViaToString() {
        val secret = SecretInput("hunter2-do-not-print")
        assertFalse(secret.toString().contains("hunter2"))
        assertEquals("SecretInput(REDACTED)", secret.toString())
        assertEquals("hunter2-do-not-print", secret.reveal())
    }

    @Test
    fun authToStringsNeverLeakPayloads() {
        assertFalse(PhoneInput("+621234567890").toString().contains("621234567890"))
        assertFalse(LoginChallenge("opaque-challenge-42").toString().contains("opaque-challenge-42"))
        assertFalse(CodeInput("987654").toString().contains("987654"))
        assertFalse(
            QrChallenge("https://t.me/login?token=abc123", 90).toString().contains("abc123"),
        )
    }

    @Test
    fun authenticatedResultNeverLeaksAccountRef() {
        val done = LoginResultUi.Authenticated(accountRef = "acct-secret-99")
        assertFalse(done.toString().contains("acct-secret-99"))
        assertEquals("Authenticated(REDACTED)", done.toString())
    }

    @Test
    fun challengeTypesCarryOpaqueValues() {
        assertEquals("+62123", PhoneInput("+62123").e164)
        assertEquals("12345", CodeInput("12345").code)
        assertEquals("chal-1", LoginChallenge("chal-1").id)
        val qr = QrChallenge(loginUrl = "https://t.me/example", expiresInSeconds = 90)
        assertEquals("https://t.me/example", qr.loginUrl)
        assertEquals(90, qr.expiresInSeconds)
    }

    @Test
    fun loginResultVariantsAreDistinct() {
        val needsPw: LoginResultUi = LoginResultUi.PasswordRequired
        val done: LoginResultUi = LoginResultUi.Authenticated("acct-1")
        assertTrue(needsPw is LoginResultUi.PasswordRequired)
        assertEquals("acct-1", (done as LoginResultUi.Authenticated).accountRef)
    }
}
