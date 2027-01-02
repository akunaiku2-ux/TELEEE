package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.LoginChallenge
import io.github.akunaiku2ux.teleee.core.LoginResultUi
import io.github.akunaiku2ux.teleee.core.QrChallenge
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.viewmodel.AuthReducer
import io.github.akunaiku2ux.teleee.viewmodel.AuthStep
import io.github.akunaiku2ux.teleee.viewmodel.AuthUi
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Pins the auth-wizard transitions extracted from TeleeeViewModel
 * (G4.3, ADR 0114). These are the exact rules the wired G1.1 gateway
 * results feed once the core implementation goes live.
 */
class AuthReducerTest {

    private val challenge = LoginChallenge("chal-1")

    @Test
    fun phoneEdited_setsPhoneAndClearsError() {
        val before = AuthUi(error = UiError.Network)
        val after = AuthReducer.phoneEdited(before, "+6281234567890")
        assertEquals("+6281234567890", after.phone)
        assertNull(after.error)
    }

    @Test
    fun reset_keepsPhoneClearsChallengeAndStep() {
        val before = AuthUi(
            step = AuthStep.CODE, phone = "+6281234567890", challenge = challenge, busy = true,
        )
        val after = AuthReducer.reset(before)
        assertEquals(AuthUi(phone = "+6281234567890"), after)
    }

    @Test
    fun codeSent_movesToCodeStepWithChallenge() {
        val after = AuthReducer.codeSent(AuthReducer.beginBusy(AuthUi()), challenge)
        assertEquals(AuthStep.CODE, after.step)
        assertEquals(challenge, after.challenge)
        assertFalse(after.busy)
    }

    @Test
    fun codeSent_countsSuccessfulSendsOnly() {
        // G1.4: the resend countdown is keyed to this counter — it must
        // advance on confirmed sends (initial + resends) and only there.
        var state = AuthReducer.codeSent(AuthUi(), challenge)
        assertEquals(1, state.loginCodeSends)
        state = AuthReducer.codeSent(AuthReducer.beginBusy(state), challenge)
        assertEquals(2, state.loginCodeSends)
        // A failed send goes through failed(), which must not advance it.
        val failedState = AuthReducer.failed(
            AuthReducer.beginBusy(state),
            UiError.NotImplemented("start_phone_login", "G1"),
        )
        assertEquals(2, failedState.loginCodeSends)
        // Reset (back to phone entry) returns the counter to zero.
        assertEquals(0, AuthReducer.reset(failedState).loginCodeSends)
    }

    @Test
    fun failed_clearsBusyAndSetsError() {
        val after = AuthReducer.failed(AuthUi(busy = true), UiError.Authentication)
        assertFalse(after.busy)
        assertEquals(UiError.Authentication, after.error)
    }

    @Test
    fun noChallenge_isInvalidArgument() {
        val after = AuthReducer.noChallenge(AuthUi(step = AuthStep.CODE))
        assertEquals(UiError.InvalidArgument, after.error)
    }

    @Test
    fun codeVerified_passwordRequired_movesToPasswordStep() {
        val after = AuthReducer.codeVerified(
            AuthUi(step = AuthStep.CODE, challenge = challenge, busy = true),
            LoginResultUi.PasswordRequired,
        )
        assertEquals(AuthStep.PASSWORD, after.step)
        assertTrue(after.needsPassword)
        assertFalse(after.busy)
    }

    @Test
    fun codeVerified_authenticated_movesToDone() {
        val after = AuthReducer.codeVerified(
            AuthUi(step = AuthStep.CODE, challenge = challenge, busy = true),
            LoginResultUi.Authenticated(accountRef = "acct-1"),
        )
        assertEquals(AuthStep.DONE, after.step)
        assertFalse(after.busy)
    }

    @Test
    fun passwordSubmitted_secondPasswordRequired_isSequenceError() {
        val after = AuthReducer.passwordSubmitted(
            AuthUi(step = AuthStep.PASSWORD, challenge = challenge),
            LoginResultUi.PasswordRequired,
        )
        assertEquals(AuthStep.PASSWORD, after.step)
        assertEquals(UiError.Internal("LOGIN_SEQUENCE"), after.error)
    }

    @Test
    fun passwordSubmitted_authenticated_movesToDone() {
        val after = AuthReducer.passwordSubmitted(
            AuthUi(step = AuthStep.PASSWORD, challenge = challenge),
            LoginResultUi.Authenticated(accountRef = "acct-1"),
        )
        assertEquals(AuthStep.DONE, after.step)
        assertNull(after.error)
    }

    @Test
    fun qrStarted_clampsCountdownToAtLeastOne() {
        val zero = AuthReducer.qrStarted(AuthUi(busy = true), QrChallenge("tg://qr", 0))
        assertEquals(1, zero.qrCountdownSeconds)
        assertFalse(zero.busy)
        val normal = AuthReducer.qrStarted(AuthUi(), QrChallenge("tg://qr", 45))
        assertEquals(45, normal.qrCountdownSeconds)
    }

    @Test
    fun qrTick_holdsChallengeAtZeroWhileBusy() {
        // G1.3: while a token renewal is in flight (busy), ticks at zero
        // must not clear the on-screen code — the replacement swaps in
        // via qrStarted instead of flickering through the placeholder.
        val qr = QrChallenge("tg://qr", 30)
        val state = AuthUi(qrChallenge = qr, qrCountdownSeconds = 0, busy = true)
        assertEquals(qr, AuthReducer.qrTick(state).qrChallenge)
        // Once idle again, the next tick clears as before.
        assertNull(AuthReducer.qrTick(state.copy(busy = false)).qrChallenge)
    }

    @Test
    fun qrTick_decrementsThenClearsChallengeAtZero() {
        val qr = QrChallenge("tg://qr", 30)
        var state = AuthUi(qrChallenge = qr, qrCountdownSeconds = 1)
        state = AuthReducer.qrTick(state)
        assertEquals(0, state.qrCountdownSeconds)
        assertEquals(qr, state.qrChallenge)
        state = AuthReducer.qrTick(state)
        assertNull(state.qrChallenge)
    }
}
