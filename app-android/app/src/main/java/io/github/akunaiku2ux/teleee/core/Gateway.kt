package io.github.akunaiku2ux.teleee.core

/**
 * UI-owned boundary between Compose and the Rust engine (BAB 7.1).
 *
 * This interface deliberately uses only UI types. Generated UniFFI types stay
 * inside [UniFFIGateway]. Operations that the 0.3.0 contract (`core-contract-v0.3.0`) does
 * not expose yet return [UiError.NotImplemented] with the target core wave
 * from BAB 2.2 — they are never faked as success (UI-HC-07/UI-HC-08).
 */
/** Phone number input for login start (normalized by the UI layer first). */
data class PhoneInput(val e164: String)

/**
 * Opaque login challenge issued by the engine for one login attempt.
 * Never logged and never persisted by the UI (handoff-map §3).
 */
data class LoginChallenge(val id: String)

/** One-time login code entered by the user. Never logged. */
data class CodeInput(val code: String)

/**
 * Login secret input. [toString] is redacted so accidental logging can
 * never leak the value; plaintext is reachable only via [reveal] at the
 * gateway boundary, and implementations must not retain it.
 */
class SecretInput(private val value: String) {
    internal fun reveal(): String = value
    override fun toString(): String = "SecretInput(REDACTED)"
}

/**
 * QR login challenge: render [loginUrl] (e.g. as QR code), count down
 * [expiresInSeconds], and restart the flow to refresh or cancel.
 */
data class QrChallenge(val loginUrl: String, val expiresInSeconds: Int)

sealed interface LoginResultUi {
    /** Engine requires the 2FA password next, on the SAME challenge. */
    data object PasswordRequired : LoginResultUi

    /** Authenticated; [accountRef] is the opaque engine account reference. */
    data class Authenticated(val accountRef: String) : LoginResultUi
}

interface SovereignGateway {
    suspend fun initialize(): GatewayResult<Unit>
    suspend fun shutdown(): GatewayResult<Unit>
    suspend fun engineState(): GatewayResult<EngineUiState>
    suspend fun versionInfo(): GatewayResult<VersionUi>

    /** Blocking engine diagnostic; implementations must not call it on Main. */
    suspend fun selfCheck(): GatewayResult<SelfCheckUi>

    suspend fun startPhoneLogin(phone: PhoneInput): GatewayResult<LoginChallenge>
    suspend fun verifyLoginCode(challenge: LoginChallenge, code: CodeInput): GatewayResult<LoginResultUi>

    /** The secret is never retained, logged or persisted beyond the call. */
    suspend fun submitLoginPassword(challenge: LoginChallenge, password: SecretInput): GatewayResult<LoginResultUi>
    suspend fun startQrLogin(): GatewayResult<QrChallenge>
    suspend fun dialogs(): GatewayResult<List<DialogUi>>
    suspend fun driveSummary(): GatewayResult<DriveSummaryUi>
    suspend fun galleryItems(): GatewayResult<List<GalleryItemUi>>
    suspend fun jobs(): GatewayResult<List<JobUi>>
    suspend fun checkDownloadUrl(url: String): GatewayResult<Unit>

    /** Full engine restart used by account switching (BAB 13.3 sequence). */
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

/**
 * Stable UI error taxonomy mirroring docs/contracts/events-and-errors.md.
 * Carries no secrets and no raw server text.
 */
sealed interface UiError {
    data object Network : UiError
    data class RateLimit(val seconds: Long) : UiError
    data object Authentication : UiError
    data object Permission : UiError
    data object NotFound : UiError
    data object Conflict : UiError
    data object Integrity : UiError
    data object Crypto : UiError
    data object StorageFull : UiError
    data object Database : UiError
    data object ReadOnly : UiError
    data object Cancelled : UiError
    data object InvalidArgument : UiError
    data object Unsupported : UiError

    /**
     * [operation] is the contract operation name. [targetWave] is the core
     * wave that will provide it ("G1", "G2", "G3") or null when the G0
     * contract does not carry it yet (0.3.0 adds targetWave, see Issue #4).
     */
    data class NotImplemented(val operation: String, val targetWave: String) : UiError

    data object InvalidState : UiError
    data class Internal(val code: String) : UiError
    data object NativeLibraryMissing : UiError
}

/**
 * Typed success/failure for gateway calls. Kotlin's stdlib `Result` only
 * carries `Throwable`, and [UiError] deliberately is not an exception
 * (it must never be thrown across the FFI boundary or logged raw).
 */
/**
 * Stable error metadata mirrored from the native `FfiErrorInfo` record
 * (contract 0.3.0): machine codes and recovery tokens only — never raw
 * backend text (ui-handoff-map §2). `null` only for non-native failures
 * (preview gateway, local validation).
 */
data class ErrorMetaUi(
    val code: String,
    val retry: String,
    val action: String,
)

sealed interface GatewayResult<out T> {
    data class Success<T>(val value: T) : GatewayResult<T>
    data class Failure(val error: UiError, val meta: ErrorMetaUi? = null) : GatewayResult<Nothing>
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

/** Per-screen state (BAB 15.1). No fragile boolean combinations. */
sealed interface UiState<out T> {
    data object Loading : UiState<Nothing>
    data object Empty : UiState<Nothing>
    data class Populated<T>(val value: T) : UiState<T>
    data class Failed(val error: UiError) : UiState<Nothing>
}
