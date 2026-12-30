package io.github.akunaiku2ux.teleee.core

/**
 * UI-owned boundary between Compose and the Rust engine.
 *
 * Generated UniFFI types stay inside [UniFFIGateway]. Operations that are not
 * exposed by contract 0.3.0 return a typed [UiError.NotImplemented] with an
 * explicit target wave; they never return fabricated success data.
 */
interface SovereignGateway {
    suspend fun initialize(): GatewayResult<Unit>
    suspend fun shutdown(): GatewayResult<Unit>
    suspend fun engineState(): GatewayResult<EngineUiState>
    suspend fun versionInfo(): GatewayResult<VersionUi>

    /** Blocking engine diagnostic; implementations must not call it on Main. */
    suspend fun selfCheck(): GatewayResult<SelfCheckUi>

    suspend fun startPhoneLogin(phone: PhoneInput): GatewayResult<LoginChallenge>
    suspend fun verifyLoginCode(challenge: LoginChallenge, code: CodeInput): GatewayResult<LoginResult>
    suspend fun resendLoginCode(challenge: LoginChallenge): GatewayResult<Unit>
    suspend fun submitLoginPassword(challenge: LoginChallenge, password: SecretInput): GatewayResult<AccountRef>
    suspend fun startQrLogin(): GatewayResult<QrChallenge>
    suspend fun refreshQrLogin(challenge: QrChallenge): GatewayResult<QrChallenge>
    suspend fun cancelQrLogin(challenge: QrChallenge): GatewayResult<Unit>

    suspend fun dialogs(): GatewayResult<List<DialogUi>>
    suspend fun driveSummary(): GatewayResult<DriveSummaryUi>
    suspend fun galleryItems(): GatewayResult<List<GalleryItemUi>>
    suspend fun jobs(): GatewayResult<List<JobUi>>
    suspend fun checkDownloadUrl(url: String): GatewayResult<Unit>

    /** Full engine restart used by account switching. */
    suspend fun restartEngine(): GatewayResult<Unit>
}

enum class EngineUiState { NEW, READY, STOPPED, UNKNOWN }

data class VersionUi(
    val coreVersion: String,
    val tlLayer: Int,
    val androidTarget: String,
    val rustToolchain: String,
)

data class SelfCheckUi(val storage: Boolean, val pqc: Boolean, val tls: Boolean)

data class DialogUi(
    val id: String,
    val name: String,
    val preview: String,
    val unread: Int,
    val timeLabel: String,
    val ghost: Boolean,
)

data class DriveSummaryUi(
    val totalBytes: Long?,
    val fileCount: Int?,
    val syncLabel: String,
    val readOnly: Boolean,
)

data class GalleryItemUi(val id: String, val label: String, val durationLabel: String?)

data class JobUi(
    val id: String,
    val title: String,
    val status: String,
    val progress: Float?,
)

/** Target-only authentication values; these are not claimed as native UniFFI records. */
enum class AuthEnvironment { PRODUCTION, TEST }

class PhoneInput(
    val phone: String,
    val environment: AuthEnvironment = AuthEnvironment.PRODUCTION,
) {
    override fun toString(): String = "PhoneInput(<redacted>)"
}

class LoginChallenge(val handle: String) {
    override fun toString(): String = "LoginChallenge(<opaque>)"
}

class CodeInput(code: String) {
    var code: String = code
        private set

    /** Best-effort in-memory clearing after the gateway call; never persisted. */
    fun clear() {
        code = ""
    }

    override fun toString(): String = "CodeInput(<redacted>)"
}

class SecretInput(value: String) {
    var value: String = value
        private set

    /** Best-effort in-memory clearing after the gateway call; never persisted. */
    fun clear() {
        value = ""
    }

    override fun toString(): String = "SecretInput(<redacted>)"
}

class QrChallenge(
    val loginUrl: String,
    val expiresAtUnix: Long,
) {
    override fun toString(): String = "QrChallenge(<redacted>)"
}

data class AccountRef(val id: String)

sealed interface LoginResult {
    data object PasswordRequired : LoginResult
    data class Authenticated(val account: AccountRef) : LoginResult
}

/** Stable, secret-free metadata copied from native FfiErrorInfo. */
data class UiErrorInfo(
    val code: String,
    val retry: String,
    val action: String,
)

/**
 * Stable UI error taxonomy. Every variant retains native metadata when it
 * comes from FFI; defaults make locally created typed stubs explicit as well.
 */
sealed interface UiError {
    val info: UiErrorInfo

    data class Network(
        override val info: UiErrorInfo = UiErrorInfo("NETWORK", "yes", "check_network"),
    ) : UiError

    data class RateLimit(
        val seconds: Long,
        override val info: UiErrorInfo = UiErrorInfo("RATE_LIMIT", "after_delay", "wait_seconds"),
    ) : UiError

    data class Authentication(
        override val info: UiErrorInfo = UiErrorInfo("AUTHENTICATION", "no", "relogin"),
    ) : UiError

    data class Permission(
        override val info: UiErrorInfo = UiErrorInfo("PERMISSION", "no", "check_permission"),
    ) : UiError

    data class NotFound(
        override val info: UiErrorInfo = UiErrorInfo("NOT_FOUND", "no", "check_identity"),
    ) : UiError

    data class Conflict(
        override val info: UiErrorInfo = UiErrorInfo("CONFLICT", "yes", "reload_and_retry"),
    ) : UiError

    data class Integrity(
        override val info: UiErrorInfo = UiErrorInfo("INTEGRITY", "no", "recover_from_last_known_good"),
    ) : UiError

    data class Crypto(
        override val info: UiErrorInfo = UiErrorInfo("CRYPTO", "no", "do_not_fallback_plaintext"),
    ) : UiError

    data class StorageFull(
        override val info: UiErrorInfo = UiErrorInfo("STORAGE_FULL", "conditional", "free_space"),
    ) : UiError

    data class Database(
        override val info: UiErrorInfo = UiErrorInfo("DATABASE", "conditional", "inspect_redacted_cause"),
    ) : UiError

    data class ReadOnly(
        override val info: UiErrorInfo = UiErrorInfo("READ_ONLY", "no", "explicit_mode_change"),
    ) : UiError

    data class Cancelled(
        override val info: UiErrorInfo = UiErrorInfo("CANCELLED", "yes", "start_new_operation"),
    ) : UiError

    data class InvalidArgument(
        override val info: UiErrorInfo = UiErrorInfo("INVALID_ARGUMENT", "no", "fix_input"),
    ) : UiError

    data class Unsupported(
        override val info: UiErrorInfo = UiErrorInfo("UNSUPPORTED", "no", "use_another_feature"),
    ) : UiError

    data class NotImplemented(
        val operation: String,
        val targetWave: String,
        override val info: UiErrorInfo = UiErrorInfo("NOT_IMPLEMENTED", "no", "do_not_assume_success"),
    ) : UiError {
        init {
            require(operation.isNotBlank()) { "operation must be explicit" }
            require(targetWave.isNotBlank()) { "targetWave must be explicit" }
        }
    }

    data class InvalidState(
        override val info: UiErrorInfo = UiErrorInfo("INVALID_STATE", "no", "check_lifecycle"),
    ) : UiError

    data class Internal(
        val code: String,
        override val info: UiErrorInfo = UiErrorInfo(code, "conditional", "report_redacted_diagnostic"),
    ) : UiError

    data class NativeLibraryMissing(
        override val info: UiErrorInfo = UiErrorInfo("NATIVE_LIBRARY_MISSING", "no", "install_native_library"),
    ) : UiError
}

/**
 * Typed success/failure for gateway calls. Kotlin's stdlib `Result` only
 * carries [Throwable], and [UiError] is deliberately not an exception.
 */
sealed interface GatewayResult<out T> {
    data class Success<T>(val value: T) : GatewayResult<T>
    data class Failure(val error: UiError) : GatewayResult<Nothing>
}

inline fun <T> GatewayResult<T>.onSuccess(block: (T) -> Unit): GatewayResult<T> {
    if (this is GatewayResult.Success) block(value)
    return this
}

inline fun <T> GatewayResult<T>.onFailure(block: (UiError) -> Unit): GatewayResult<T> {
    if (this is GatewayResult.Failure) block(error)
    return this
}

inline fun <T, R> GatewayResult<T>.fold(
    onSuccess: (T) -> R,
    onFailure: (UiError) -> R,
): R = when (this) {
    is GatewayResult.Success -> onSuccess(value)
    is GatewayResult.Failure -> onFailure(error)
}

/** Per-screen state (BAB 15.1). */
sealed interface UiState<out T> {
    data object Loading : UiState<Nothing>
    data object Empty : UiState<Nothing>
    data class Populated<T>(val value: T) : UiState<T>
    data class Failed(val error: UiError) : UiState<Nothing>
}
