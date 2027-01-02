package io.github.akunaiku2ux.teleee.viewmodel

import io.github.akunaiku2ux.teleee.core.LoginChallenge
import io.github.akunaiku2ux.teleee.core.LoginResultUi
import io.github.akunaiku2ux.teleee.core.QrChallenge
import io.github.akunaiku2ux.teleee.core.UiError

/**
 * Pure auth-wizard state transitions extracted from TeleeeViewModel
 * (G4.3, behavior-identical). The ViewModel owns launching gateway
 * calls and lab-log side effects; every AuthUi mutation goes through
 * here so the G1 login flow is unit-testable without Android. The
 * base state chosen at each call site preserves the original
 * snapshot-vs-current semantics exactly.
 */
internal object AuthReducer {

    fun phoneEdited(state: AuthUi, value: String): AuthUi =
        state.copy(phone = value, error = null)

    fun reset(state: AuthUi): AuthUi = AuthUi(phone = state.phone)

    fun beginBusy(state: AuthUi): AuthUi = state.copy(busy = true, error = null)

    fun codeSent(state: AuthUi, challenge: LoginChallenge): AuthUi =
        state.copy(
            step = AuthStep.CODE,
            challenge = challenge,
            busy = false,
            loginCodeSends = state.loginCodeSends + 1,
        )

    fun failed(state: AuthUi, error: UiError): AuthUi =
        state.copy(busy = false, error = error)

    fun noChallenge(state: AuthUi): AuthUi =
        state.copy(error = UiError.InvalidArgument)

    fun codeVerified(state: AuthUi, result: LoginResultUi): AuthUi = when (result) {
        LoginResultUi.PasswordRequired ->
            state.copy(step = AuthStep.PASSWORD, needsPassword = true, busy = false)
        is LoginResultUi.Authenticated ->
            state.copy(step = AuthStep.DONE, busy = false)
    }

    fun passwordSubmitted(state: AuthUi, result: LoginResultUi): AuthUi = when (result) {
        // A second PasswordRequired after password submission is a
        // sequence bug; surface it honestly instead of looping the
        // wizard (preserved original behavior, code LOGIN_SEQUENCE).
        LoginResultUi.PasswordRequired ->
            state.copy(step = AuthStep.PASSWORD, busy = false, error = UiError.Internal("LOGIN_SEQUENCE"))
        is LoginResultUi.Authenticated ->
            state.copy(step = AuthStep.DONE, busy = false)
    }

    fun qrStarted(state: AuthUi, qr: QrChallenge): AuthUi =
        state.copy(
            qrChallenge = qr,
            qrCountdownSeconds = qr.expiresInSeconds.coerceAtLeast(1),
            busy = false,
        )

    fun qrTick(state: AuthUi): AuthUi = when {
        state.qrCountdownSeconds > 0 ->
            state.copy(qrCountdownSeconds = state.qrCountdownSeconds - 1)
        // Renewal in flight (G1.3): keep the expiring code on screen
        // instead of flickering through the placeholder while the
        // replacement token is being fetched.
        state.busy -> state
        else -> state.copy(qrChallenge = null)
    }
}
