package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.stg_ffi.StgEngine
import uniffi.stg_ffi.StgException

/**
 * Production gateway over the generated UniFFI 0.32.2 bindings.
 *
 * Contract baseline is docs/contracts at G0 0.1.0 on main: StgEngine exposes
 * new/initialize/shutdown/state/versionInfo/selfCheck, and StgError is mapped
 * without loss (including RateLimit.seconds and NotImplemented.operation).
 * When core-contract 0.3.0 (Issue #4, targetWave + FfiErrorInfo) is merged,
 * only this file changes: NotImplemented gains `targetWave` and the mapping
 * below keeps [UiError.NotImplemented.targetWave] populated.
 *
 * Everything beyond the G0 surface does not exist in the generated binding
 * yet, so it returns an explicit NotImplemented for its target wave instead
 * of being invented locally (UI-HC-30, BAB 2.3).
 */
class UniFFIGateway : SovereignGateway {

    private sealed interface EngineHandle {
        data class Ready(val engine: StgEngine) : EngineHandle
        data class Missing(val error: UiError.NativeLibraryMissing) : EngineHandle
    }

    @Volatile
    private var handle: EngineHandle = createHandle()

    private fun createHandle(): EngineHandle = try {
        EngineHandle.Ready(StgEngine())
    } catch (t: Throwable) {
        // UnsatisfiedLinkError / UnsatisfiedLinkError subclasses surface as
        // Error, not Exception. A clear engine-error screen replaces a
        // crash loop (BAB 7.7).
        EngineHandle.Missing(UiError.NativeLibraryMissing)
    }

    private suspend fun <T> call(block: (StgEngine) -> T): Result<T, UiError> =
        withContext(Dispatchers.Default) {
            when (val current = handle) {
                is EngineHandle.Missing -> Result.failure(current.error)
                is EngineHandle.Ready -> try {
                    Result.success(block(current.engine))
                } catch (e: StgException) {
                    Result.failure(e.toUiError())
                } catch (e: Exception) {
                    Result.failure(UiError.Internal("FFI_CALL"))
                }
            }
        }

    override suspend fun initialize(): Result<Unit, UiError> = call { it.initialize() }

    override suspend fun shutdown(): Result<Unit, UiError> = call { it.shutdown() }

    override suspend fun engineState(): Result<EngineUiState, UiError> =
        call { it.state() }.fold(
            onSuccess = { state ->
                Result.success(
                    when (state) {
                        "new" -> EngineUiState.NEW
                        "ready" -> EngineUiState.READY
                        "stopped" -> EngineUiState.STOPPED
                        else -> EngineUiState.UNKNOWN
                    },
                )
            },
            onFailure = { Result.failure(it) },
        )

    override suspend fun versionInfo(): Result<VersionUi, UiError> =
        call { it.versionInfo() }.fold(
            onSuccess = { info ->
                Result.success(
                    VersionUi(
                        coreVersion = info.coreVersion,
                        tlLayer = info.pinnedTlLayer.toInt(),
                        androidTarget = info.androidTarget,
                        rustToolchain = info.rustToolchain,
                    ),
                )
            },
            onFailure = { Result.failure(it) },
        )

    override suspend fun selfCheck(): Result<SelfCheckUi, UiError> =
        call { it.selfCheck() }.fold(
            onSuccess = { report ->
                Result.success(SelfCheckUi(storage = report.storage, pqc = report.pqc, tls = report.tls))
            },
            onFailure = { Result.failure(it) },
        )

    override suspend fun restartEngine(): Result<Unit, UiError> {
        shutdown()
        val old = handle
        if (old is EngineHandle.Ready) {
            runCatching { (old.engine as? AutoCloseable)?.close() }
        }
        handle = createHandle()
        return initialize()
    }

    // --- Operations not present in the G0 contract yet (BAB 2.2 waves). ---

    override suspend fun requestLoginCode(phoneE164: String): Result<Unit, UiError> =
        Result.failure(UiError.NotImplemented("request_login_code", "G1"))

    override suspend fun verifyLoginCode(phoneE164: String, code: String): Result<Unit, UiError> =
        Result.failure(UiError.NotImplemented("verify_login_code", "G1"))

    override suspend fun submitTwoFactorPassword(password: String): Result<Unit, UiError> =
        // The password argument is intentionally not stored, logged or sent
        // anywhere in this build; the operation simply does not exist yet.
        Result.failure(UiError.NotImplemented("submit_two_factor_password", "G1"))

    override suspend fun requestQrToken(): Result<String, UiError> =
        Result.failure(UiError.NotImplemented("request_qr_token", "G1"))

    override suspend fun dialogs(): Result<List<DialogUi>, UiError> =
        Result.failure(UiError.NotImplemented("dialogs", "G3"))

    override suspend fun driveSummary(): Result<DriveSummaryUi, UiError> =
        Result.failure(UiError.NotImplemented("drive_summary", "G2"))

    override suspend fun galleryItems(): Result<List<GalleryItemUi>, UiError> =
        Result.failure(UiError.NotImplemented("gallery_items", "G2"))

    override suspend fun jobs(): Result<List<JobUi>, UiError> =
        Result.failure(UiError.NotImplemented("jobs", "G2"))

    override suspend fun checkDownloadUrl(url: String): Result<Unit, UiError> = withContext(Dispatchers.Default) {
        if (Validators.isLocalOrPrivateHost(url)) {
            Result.failure(UiError.Permission)
        } else {
            Result.failure(UiError.NotImplemented("check_download_url", "G2"))
        }
    }

    private fun StgException.toUiError(): UiError = when (this) {
        is StgException.Network -> UiError.Network
        is StgException.RateLimit -> UiError.RateLimit(seconds.toLong())
        is StgException.Authentication -> UiError.Authentication
        is StgException.Permission -> UiError.Permission
        is StgException.NotFound -> UiError.NotFound
        is StgException.Conflict -> UiError.Conflict
        is StgException.Integrity -> UiError.Integrity
        is StgException.Crypto -> UiError.Crypto
        is StgException.StorageFull -> UiError.StorageFull
        is StgException.Database -> UiError.Database
        is StgException.ReadOnly -> UiError.ReadOnly
        is StgException.Cancelled -> UiError.Cancelled
        is StgException.InvalidArgument -> UiError.InvalidArgument
        is StgException.Unsupported -> UiError.Unsupported
        is StgException.NotImplemented -> UiError.NotImplemented(operation = operation, targetWave = null)
        is StgException.InvalidState -> UiError.InvalidState
        is StgException.Internal -> UiError.Internal("ENGINE_INTERNAL")
    }
}
