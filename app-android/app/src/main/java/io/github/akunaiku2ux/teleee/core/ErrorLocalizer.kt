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
        is UiError.Network -> ErrorMessageKey.NETWORK
        is UiError.RateLimit -> ErrorMessageKey.RATE_LIMIT
        is UiError.Authentication -> ErrorMessageKey.AUTHENTICATION
        is UiError.Permission -> ErrorMessageKey.PERMISSION
        is UiError.NotFound -> ErrorMessageKey.NOT_FOUND
        is UiError.Conflict -> ErrorMessageKey.CONFLICT
        is UiError.Integrity -> ErrorMessageKey.INTEGRITY
        is UiError.Crypto -> ErrorMessageKey.CRYPTO
        is UiError.StorageFull -> ErrorMessageKey.STORAGE_FULL
        is UiError.Database -> ErrorMessageKey.DATABASE
        is UiError.ReadOnly -> ErrorMessageKey.READ_ONLY
        is UiError.Cancelled -> ErrorMessageKey.CANCELLED
        is UiError.InvalidArgument -> ErrorMessageKey.INVALID_ARGUMENT
        is UiError.Unsupported -> ErrorMessageKey.UNSUPPORTED
        is UiError.NotImplemented -> ErrorMessageKey.NOT_IMPLEMENTED
        is UiError.InvalidState -> ErrorMessageKey.INVALID_STATE
        is UiError.Internal -> ErrorMessageKey.INTERNAL
        is UiError.NativeLibraryMissing -> ErrorMessageKey.NATIVE_MISSING
    }

    /** Stable machine code shown with internal errors (never a raw message). */
    fun codeFor(error: UiError): String = when (error) {
        // Keep the caller-supplied diagnostic code for locally generated
        // Internal errors; native errors use the code carried by FfiErrorInfo.
        is UiError.Internal -> error.code
        else -> error.info.code
    }
}
