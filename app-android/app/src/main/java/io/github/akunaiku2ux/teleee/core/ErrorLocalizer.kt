package io.github.akunaiku2ux.teleee.core

/** Message keys resolved to localized strings by the UI layer (BAB 22). */
enum class ErrorMessageKey {
    NETWORK,
    RATE_LIMIT,
    AUTHENTICATION,
    PERMISSION,
    NOT_FOUND,
    CONFLICT,
    INTEGRITY,
    CRYPTO,
    STORAGE_FULL,
    DATABASE,
    READ_ONLY,
    CANCELLED,
    INVALID_ARGUMENT,
    UNSUPPORTED,
    NOT_IMPLEMENTED,
    NOT_IMPLEMENTED_NO_WAVE,
    INVALID_STATE,
    INTERNAL,
    NATIVE_MISSING,
}

/**
 * Pure mapping from engine errors to localized message keys.
 * Unknown future variants must land here explicitly; the UI shows a generic
 * message with the stable code instead of guessing (BAB 22.1).
 */
object ErrorLocalizer {
    fun keyFor(error: UiError): ErrorMessageKey = when (error) {
        UiError.Network -> ErrorMessageKey.NETWORK
        is UiError.RateLimit -> ErrorMessageKey.RATE_LIMIT
        UiError.Authentication -> ErrorMessageKey.AUTHENTICATION
        UiError.Permission -> ErrorMessageKey.PERMISSION
        UiError.NotFound -> ErrorMessageKey.NOT_FOUND
        UiError.Conflict -> ErrorMessageKey.CONFLICT
        UiError.Integrity -> ErrorMessageKey.INTEGRITY
        UiError.Crypto -> ErrorMessageKey.CRYPTO
        UiError.StorageFull -> ErrorMessageKey.STORAGE_FULL
        UiError.Database -> ErrorMessageKey.DATABASE
        UiError.ReadOnly -> ErrorMessageKey.READ_ONLY
        UiError.Cancelled -> ErrorMessageKey.CANCELLED
        UiError.InvalidArgument -> ErrorMessageKey.INVALID_ARGUMENT
        UiError.Unsupported -> ErrorMessageKey.UNSUPPORTED
        is UiError.NotImplemented ->
            if (error.targetWave.isNullOrBlank()) {
                ErrorMessageKey.NOT_IMPLEMENTED_NO_WAVE
            } else {
                ErrorMessageKey.NOT_IMPLEMENTED
            }
        UiError.InvalidState -> ErrorMessageKey.INVALID_STATE
        is UiError.Internal -> ErrorMessageKey.INTERNAL
        UiError.NativeLibraryMissing -> ErrorMessageKey.NATIVE_MISSING
    }

    /**
     * Stable machine code for display/diagnostics. Native metadata code
     * (contract 0.3.0) wins when present; the variant-derived code is the
     * fallback for non-native failures (preview/local validation).
     */
    fun codeFor(error: UiError, meta: ErrorMetaUi?): String = meta?.code ?: codeFor(error)

    /** Stable machine code shown with internal errors (never a raw message). */
    fun codeFor(error: UiError): String = when (error) {
        UiError.Network -> "NETWORK"
        is UiError.RateLimit -> "RATE_LIMIT"
        UiError.Authentication -> "AUTHENTICATION"
        UiError.Permission -> "PERMISSION"
        UiError.NotFound -> "NOT_FOUND"
        UiError.Conflict -> "CONFLICT"
        UiError.Integrity -> "INTEGRITY"
        UiError.Crypto -> "CRYPTO"
        UiError.StorageFull -> "STORAGE_FULL"
        UiError.Database -> "DATABASE"
        UiError.ReadOnly -> "READ_ONLY"
        UiError.Cancelled -> "CANCELLED"
        UiError.InvalidArgument -> "INVALID_ARGUMENT"
        UiError.Unsupported -> "UNSUPPORTED"
        is UiError.NotImplemented -> "NOT_IMPLEMENTED"
        UiError.InvalidState -> "INVALID_STATE"
        is UiError.Internal -> error.code
        UiError.NativeLibraryMissing -> "NATIVE_LIBRARY_MISSING"
    }
}
