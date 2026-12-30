package io.github.akunaiku2ux.teleee.core

/**
 * UI-owned boundary between Compose and the Rust engine (BAB 7.1).
 *
 * This interface deliberately uses only UI types. Generated UniFFI types stay
 * inside [UniFFIGateway]. Operations that the G0 contract (0.1.0 on main) does
 * not expose yet return [UiError.NotImplemented] with the target core wave
 * from BAB 2.2 — they are never faked as success (UI-HC-07/UI-HC-08).
 */
interface SovereignGateway {
    suspend fun initialize(): Result<Unit, UiError>
    suspend fun shutdown(): Result<Unit, UiError>
    suspend fun engineState(): Result<EngineUiState, UiError>
    suspend fun versionInfo(): Result<VersionUi, UiError>

    /** Blocking engine diagnostic; implementations must not call it on Main. */
    suspend fun selfCheck(): Result<SelfCheckUi, UiError>

    suspend fun requestLoginCode(phoneE164: String): Result<Unit, UiError>
    suspend fun verifyLoginCode(phoneE164: String, code: String): Result<Unit, UiError>

    /** The password is never retained by implementations beyond the call. */
    suspend fun submitTwoFactorPassword(password: String): Result<Unit, UiError>
    suspend fun requestQrToken(): Result<String, UiError>
    suspend fun dialogs(): Result<List<DialogUi>, UiError>
    suspend fun driveSummary(): Result<DriveSummaryUi, UiError>
    suspend fun galleryItems(): Result<List<GalleryItemUi>, UiError>
    suspend fun jobs(): Result<List<JobUi>, UiError>
    suspend fun checkDownloadUrl(url: String): Result<Unit, UiError>

    /** Full engine restart used by account switching (BAB 13.3 sequence). */
    suspend fun restartEngine(): Result<Unit, UiError>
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
    data class NotImplemented(val operation: String, val targetWave: String?) : UiError

    data object InvalidState : UiError
    data class Internal(val code: String) : UiError
    data object NativeLibraryMissing : UiError
}

/** Per-screen state (BAB 15.1). No fragile boolean combinations. */
sealed interface UiState<out T> {
    data object Loading : UiState<Nothing>
    data object Empty : UiState<Nothing>
    data class Populated<T>(val value: T) : UiState<T>
    data class Failed(val error: UiError) : UiState<Nothing>
}
