package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.core.ErrorLocalizer
import io.github.akunaiku2ux.teleee.core.ErrorMessageKey
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.core.UiErrorInfo
import io.github.akunaiku2ux.teleee.core.mapStgException
import io.github.akunaiku2ux.teleee.platform.CacheChild
import io.github.akunaiku2ux.teleee.platform.CachePlanner
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.stg_ffi.FfiErrorInfo
import uniffi.stg_ffi.StgException

class ErrorAndCacheTest {

    @Test
    fun everyErrorVariantMapsToMessageKeyAndStableCode() {
        val cases: List<Pair<UiError, Pair<ErrorMessageKey, String>>> = listOf(
            UiError.Network() to (ErrorMessageKey.NETWORK to "NETWORK"),
            UiError.RateLimit(30) to (ErrorMessageKey.RATE_LIMIT to "RATE_LIMIT"),
            UiError.Authentication() to (ErrorMessageKey.AUTHENTICATION to "AUTHENTICATION"),
            UiError.Permission() to (ErrorMessageKey.PERMISSION to "PERMISSION"),
            UiError.NotFound() to (ErrorMessageKey.NOT_FOUND to "NOT_FOUND"),
            UiError.Conflict() to (ErrorMessageKey.CONFLICT to "CONFLICT"),
            UiError.Integrity() to (ErrorMessageKey.INTEGRITY to "INTEGRITY"),
            UiError.Crypto() to (ErrorMessageKey.CRYPTO to "CRYPTO"),
            UiError.StorageFull() to (ErrorMessageKey.STORAGE_FULL to "STORAGE_FULL"),
            UiError.Database() to (ErrorMessageKey.DATABASE to "DATABASE"),
            UiError.ReadOnly() to (ErrorMessageKey.READ_ONLY to "READ_ONLY"),
            UiError.Cancelled() to (ErrorMessageKey.CANCELLED to "CANCELLED"),
            UiError.InvalidArgument() to (ErrorMessageKey.INVALID_ARGUMENT to "INVALID_ARGUMENT"),
            UiError.Unsupported() to (ErrorMessageKey.UNSUPPORTED to "UNSUPPORTED"),
            UiError.NotImplemented("op", "G2") to (ErrorMessageKey.NOT_IMPLEMENTED to "NOT_IMPLEMENTED"),
            UiError.InvalidState() to (ErrorMessageKey.INVALID_STATE to "INVALID_STATE"),
            UiError.Internal("X1") to (ErrorMessageKey.INTERNAL to "X1"),
            UiError.NativeLibraryMissing() to (ErrorMessageKey.NATIVE_MISSING to "NATIVE_LIBRARY_MISSING"),
        )
        cases.forEach { (error, expected) ->
            assertEquals(expected.first, ErrorLocalizer.keyFor(error))
            assertEquals(expected.second, ErrorLocalizer.codeFor(error))
        }
    }

    @Test
    fun nativeNotImplementedRetainsOperationWaveAndMetadata() {
        val nativeInfo = FfiErrorInfo(
            code = "NOT_IMPLEMENTED",
            retry = "no",
            action = "do_not_assume_success",
        )
        val native = StgException.NotImplemented(
            operation = "list_jobs",
            targetWave = "G2",
            info = nativeInfo,
        )
        val error = mapStgException(native) as UiError.NotImplemented
        assertEquals("list_jobs", error.operation)
        assertEquals("G2", error.targetWave)
        assertEquals(
            UiErrorInfo("NOT_IMPLEMENTED", "no", "do_not_assume_success"),
            error.info,
        )
        assertEquals("NOT_IMPLEMENTED", ErrorLocalizer.codeFor(error))
    }

    @Test
    fun nativeRateLimitRetainsSecondsAndMetadata() {
        val nativeInfo = FfiErrorInfo(
            code = "RATE_LIMIT",
            retry = "after_delay",
            action = "wait_seconds",
        )
        val native = StgException.RateLimit(seconds = 45uL, info = nativeInfo)
        val error = mapStgException(native) as UiError.RateLimit
        assertEquals(45L, error.seconds)
        assertEquals(
            UiErrorInfo("RATE_LIMIT", "after_delay", "wait_seconds"),
            error.info,
        )
        assertEquals("RATE_LIMIT", ErrorLocalizer.codeFor(error))
    }

    @Test
    fun cachePlanner_protectsPinsByDefault() {
        val children = listOf(
            CacheChild("thumbs", 1_000, protectedEntry = false),
            CacheChild("offline_pins", 5_000, protectedEntry = true),
            CacheChild("spool", 500, protectedEntry = false),
        )
        assertEquals(1_500L, CachePlanner.reclaimableBytes(children, includeProtected = false))
        assertEquals(6_500L, CachePlanner.reclaimableBytes(children, includeProtected = true))
    }
}
