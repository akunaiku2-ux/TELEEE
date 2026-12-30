package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.CodeInput
import io.github.akunaiku2ux.teleee.core.LoginChallenge
import io.github.akunaiku2ux.teleee.core.QrChallenge
import io.github.akunaiku2ux.teleee.core.SecretInput
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class AuthContractTest {

    @Test
    fun secretInputsAreRedactedAndCleared() {
        val code = CodeInput("123456")
        assertFalse(code.toString().contains("123456"))
        code.clear()
        assertEquals("", code.code)

        val password = SecretInput("preview-password")
        assertFalse(password.toString().contains("preview-password"))
        password.clear()
        assertEquals("", password.value)
    }

    @Test
    fun opaqueChallengesDoNotExposeTheirPayloadThroughToString() {
        val login = LoginChallenge("opaque-login-handle")
        assertFalse(login.toString().contains("opaque-login-handle"))

        val qr = QrChallenge("https://example.invalid/login?token=secret", 123L)
        assertFalse(qr.toString().contains("secret"))
        assertEquals(123L, qr.expiresAtUnix)
    }
}
