package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.ErrorLocalizer
import io.github.akunaiku2ux.teleee.core.ErrorMessageKey
import io.github.akunaiku2ux.teleee.core.ErrorMetaUi
import io.github.akunaiku2ux.teleee.core.LoginResultUi
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.core.toGatewayFailure
import io.github.akunaiku2ux.teleee.core.toLoginResultUi
import io.github.akunaiku2ux.teleee.core.toUiError
import io.github.akunaiku2ux.teleee.core.toUiLoginChallenge
import io.github.akunaiku2ux.teleee.core.toUiQrChallenge
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.stg_ffi.Authenticated as FfiAuthenticated
import uniffi.stg_ffi.FfiErrorInfo
import uniffi.stg_ffi.LoginChallenge as FfiLoginChallenge
import uniffi.stg_ffi.LoginOutcome
import uniffi.stg_ffi.QrChallenge as FfiQrChallenge
import uniffi.stg_ffi.StgException

/**
 * Contract 0.3.0 native-error mapping (ADR 0106): native payload fields
 * (operation/targetWave/seconds) and FfiErrorInfo metadata are preserved
 * into the UI model; nothing is inferred from the calling screen.
 *
 * Recreated in the G0.6 batch: the original write (commit dd1b4d8 message)
 * was lost in a sandbox recovery before it ever reached git, so the run
 * #26 batch did NOT actually execute these assertions. They run for real
 * from this batch on.
 */
class ErrorMappingTest {

    private fun info(code: String, retry: String = "never", action: String = "none") =
        FfiErrorInfo(code = code, retry = retry, action = action)

    @Test
    fun notImplementedMapsNativePayloadAndMeta() {
        val native = StgException.NotImplemented(
            operation = "catalog_page_list",
            targetWave = "G2",
            info = info(code = "NOT_IMPLEMENTED", retry = "never", action = "none"),
        )
        assertEquals(UiError.NotImplemented("catalog_page_list", "G2"), native.toUiError())
        val failure = native.toGatewayFailure()
        assertEquals(ErrorMetaUi("NOT_IMPLEMENTED", "never", "none"), failure.meta)
        assertEquals("NOT_IMPLEMENTED", ErrorLocalizer.codeFor(failure.error, failure.meta))
        assertEquals(
            ErrorMessageKey.NOT_IMPLEMENTED,
            ErrorLocalizer.keyFor(failure.error),
        )
    }

    @Test
    fun rateLimitPreservesSecondsAndMeta() {
        val native = StgException.RateLimit(
            seconds = 42uL,
            info = info(code = "RATE_LIMITED", retry = "after_delay", action = "wait"),
        )
        assertEquals(UiError.RateLimit(seconds = 42L), native.toUiError())
        val failure = native.toGatewayFailure()
        assertEquals(ErrorMetaUi("RATE_LIMITED", "after_delay", "wait"), failure.meta)
        // Native metadata code wins over the variant-derived fallback.
        assertEquals("RATE_LIMITED", ErrorLocalizer.codeFor(failure.error, failure.meta))
        assertEquals("RATE_LIMIT", ErrorLocalizer.codeFor(failure.error))
    }

    @Test
    fun networkMapsVariantAndMetaCodeWins() {
        val native = StgException.Network(info = info(code = "NETWORK_UNREACHABLE"))
        assertEquals(UiError.Network, native.toUiError())
        val failure = native.toGatewayFailure()
        assertEquals("NETWORK_UNREACHABLE", failure.meta?.code)
        assertEquals("NETWORK_UNREACHABLE", ErrorLocalizer.codeFor(failure.error, failure.meta))
    }

    @Test
    fun internalUsesNativeCode() {
        val native = StgException.Internal(info = info(code = "FFI_INTERNAL_7"))
        assertEquals(UiError.Internal(code = "FFI_INTERNAL_7"), native.toUiError())
        assertEquals(
            "FFI_INTERNAL_7",
            ErrorLocalizer.codeFor(native.toUiError(), native.toGatewayFailure().meta),
        )
    }

    @Test
    fun authChallengeAndQrMapToUiTypes() {
        assertEquals(
            io.github.akunaiku2ux.teleee.core.LoginChallenge(id = "chal-9"),
            FfiLoginChallenge(id = "chal-9").toUiLoginChallenge(),
        )
        assertEquals(
            io.github.akunaiku2ux.teleee.core.QrChallenge(
                loginUrl = "https://t.me/example",
                expiresInSeconds = 120,
            ),
            FfiQrChallenge(loginUrl = "https://t.me/example", expiresInSeconds = 120u)
                .toUiQrChallenge(),
        )
    }

    @Test
    fun authOutcomesMapToLoginResultUi() {
        assertEquals(
            LoginResultUi.PasswordRequired,
            LoginOutcome.PasswordRequired.toLoginResultUi(),
        )
        assertEquals(
            LoginResultUi.Authenticated(accountRef = "acct-7"),
            LoginOutcome.Authenticated(accountRef = "acct-7").toLoginResultUi(),
        )
        assertEquals(
            LoginResultUi.Authenticated(accountRef = "acct-8"),
            FfiAuthenticated(accountRef = "acct-8").toLoginResultUi(),
        )
    }

    @Test
    fun everyRemainingNativeVariantMapsToUiVariantAndPreservesMeta() {
        // G4.14: completes the ADR 0106 variant pin. The four payload
        // variants (Network / RateLimit / NotImplemented / Internal) are
        // pinned by the dedicated tests above; these thirteen info-only
        // variants must each map to their exact UiError counterpart and
        // preserve the FfiErrorInfo metadata verbatim — a swapped or
        // dropped branch here would otherwise pass every test while
        // showing users the wrong recovery guidance.
        val cases: List<Triple<StgException, UiError, String>> = listOf(
            Triple(StgException.Authentication(info = info(code = "AUTH")), UiError.Authentication, "AUTH"),
            Triple(StgException.Permission(info = info(code = "PERM")), UiError.Permission, "PERM"),
            Triple(StgException.NotFound(info = info(code = "NOT_FOUND")), UiError.NotFound, "NOT_FOUND"),
            Triple(StgException.Conflict(info = info(code = "CONFLICT")), UiError.Conflict, "CONFLICT"),
            Triple(StgException.Integrity(info = info(code = "INTEGRITY")), UiError.Integrity, "INTEGRITY"),
            Triple(StgException.Crypto(info = info(code = "CRYPTO")), UiError.Crypto, "CRYPTO"),
            Triple(StgException.StorageFull(info = info(code = "STORAGE_FULL")), UiError.StorageFull, "STORAGE_FULL"),
            Triple(StgException.Database(info = info(code = "DATABASE")), UiError.Database, "DATABASE"),
            Triple(StgException.ReadOnly(info = info(code = "READ_ONLY")), UiError.ReadOnly, "READ_ONLY"),
            Triple(StgException.Cancelled(info = info(code = "CANCELLED")), UiError.Cancelled, "CANCELLED"),
            Triple(StgException.InvalidArgument(info = info(code = "INVALID_ARGUMENT")), UiError.InvalidArgument, "INVALID_ARGUMENT"),
            Triple(StgException.Unsupported(info = info(code = "UNSUPPORTED")), UiError.Unsupported, "UNSUPPORTED"),
            Triple(StgException.InvalidState(info = info(code = "INVALID_STATE")), UiError.InvalidState, "INVALID_STATE"),
        )
        assertEquals(13, cases.size)
        for ((native, expected, code) in cases) {
            assertEquals(expected, native.toUiError())
            val failure = native.toGatewayFailure()
            assertEquals(expected, failure.error)
            assertEquals(ErrorMetaUi(code = code, retry = "never", action = "none"), failure.meta)
        }
    }

    @Test
    fun localizerMetaWinsOverVariantCode() {
        val meta = ErrorMetaUi(code = "NATIVE_SPECIFIC", retry = "later", action = "retry")
        assertEquals("NATIVE_SPECIFIC", ErrorLocalizer.codeFor(UiError.Network, meta))
        assertEquals("NETWORK", ErrorLocalizer.codeFor(UiError.Network))
    }
}
