package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.stg_ffi.FfiErrorInfo
import uniffi.stg_ffi.StgEngine
import uniffi.stg_ffi.StgException

/**
 * Production gateway over the generated UniFFI 0.32.2 bindings.
 *
 * Only the lifecycle/version/self-check surface exposed by contract 0.3.0 is
 * called natively. Future auth/drive/chat operations return a typed
 * [UiError.NotImplemented] with an explicit target wave; they never return
 * fabricated success data.
 */
class UniFFIGateway : SovereignGateway {

    private sealed interface EngineHandle {
        data class Ready(val engine: StgEngine) : EngineHandle
        data class Missing(val error: UiError) : EngineHandle
    }

    @Volatile
    private var handle: EngineHandle = createHandle()

    private fun createHandle(): EngineHandle = try {
        EngineHandle.Ready(StgEngine())
    } catch (_: Throwable) {
        // Linkage failures are Errors, not Exceptions. Keep them off the crash
        // loop and surface a localized native-library error instead (BAB 7.7).
        EngineHandle.Missing(UiError.NativeLibraryMissing())
    }

    private suspend fun <T> call(
        dispatcher: CoroutineDispatcher = Dispatchers.Default,
        block: (StgEngine) -> T,
    ): GatewayResult<T> = withContext(dispatcher) {
        when (val current = handle) {
            is EngineHandle.Missing -> GatewayResult.Failure(current.error)
            is EngineHandle.Ready -> try {
                GatewayResult.Success(block(current.engine))
            } catch (e: StgException) {
                GatewayResult.Failure(mapStgException(e))
            } catch (_: LinkageError) {
                GatewayResult.Failure(UiError.NativeLibraryMissing())
            } catch (_: Exception) {
                GatewayResult.Failure(UiError.Internal("FFI_CALL"))
            }
        }
    }

    override suspend fun initialize(): GatewayResult<Unit> = call { it.initialize() }

    override suspend fun shutdown(): GatewayResult<Unit> {
        val current = handle
        val result = call { closeEngine(it) }
        if (current is EngineHandle.Ready) {
            // The cleanup path was attempted exactly once, even when native
            // shutdown reported an error; do not close the same handle again.
            handle = EngineHandle.Missing(UiError.InvalidState())
        }
        return result
    }

    override suspend fun engineState(): GatewayResult<EngineUiState> =
        call { it.state() }.fold(
            onSuccess = { state ->
                GatewayResult.Success(
                    when (state) {
                        "new" -> EngineUiState.NEW
                        "ready" -> EngineUiState.READY
                        "stopped" -> EngineUiState.STOPPED
                        else -> EngineUiState.UNKNOWN
                    },
                )
            },
            onFailure = { GatewayResult.Failure(it) },
        )

    override suspend fun versionInfo(): GatewayResult<VersionUi> =
        call { it.versionInfo() }.fold(
            onSuccess = { info ->
                GatewayResult.Success(
                    VersionUi(
                        coreVersion = info.coreVersion,
                        tlLayer = info.pinnedTlLayer.toInt(),
                        androidTarget = info.androidTarget,
                        rustToolchain = info.rustToolchain,
                    ),
                )
            },
            onFailure = { GatewayResult.Failure(it) },
        )

    override suspend fun selfCheck(): GatewayResult<SelfCheckUi> =
        // This native diagnostic is blocking; never run it on the main thread.
        call(Dispatchers.IO) { it.selfCheck() }.fold(
            onSuccess = { report ->
                GatewayResult.Success(
                    SelfCheckUi(storage = report.storage, pqc = report.pqc, tls = report.tls),
                )
            },
            onFailure = { GatewayResult.Failure(it) },
        )

    /**
     * Shut down the engine lifecycle once, then release the native handle once
     * when the generated binding exposes AutoCloseable. The finally block keeps
     * native handle cleanup from being skipped after a shutdown error.
     */
    private fun closeEngine(engine: StgEngine) {
        try {
            engine.shutdown()
        } finally {
            (engine as? AutoCloseable)?.close()
        }
    }

    override suspend fun restartEngine(): GatewayResult<Unit> {
        val stopped = shutdown()
        if (stopped is GatewayResult.Failure) return stopped
        handle = createHandle()
        return initialize()
    }

    // --- Operations not present in the contract 0.3.0 UniFFI surface. ---

    override suspend fun startPhoneLogin(phone: PhoneInput): GatewayResult<LoginChallenge> =
        unavailable("start_phone_login", "G1")

    override suspend fun verifyLoginCode(challenge: LoginChallenge, code: CodeInput): GatewayResult<LoginResult> =
        unavailable("verify_login_code", "G1")

    override suspend fun resendLoginCode(challenge: LoginChallenge): GatewayResult<Unit> =
        unavailable("resend_login_code", "G1")

    override suspend fun submitLoginPassword(challenge: LoginChallenge, password: SecretInput): GatewayResult<AccountRef> =
        unavailable("submit_login_password", "G1")

    override suspend fun startQrLogin(): GatewayResult<QrChallenge> =
        unavailable("start_qr_login", "G1")

    override suspend fun refreshQrLogin(challenge: QrChallenge): GatewayResult<QrChallenge> =
        unavailable("refresh_qr_login", "G1")

    override suspend fun cancelQrLogin(challenge: QrChallenge): GatewayResult<Unit> =
        unavailable("cancel_qr_login", "G1")

    override suspend fun dialogs(): GatewayResult<List<DialogUi>> =
        unavailable("list_dialogs", "G3")

    override suspend fun driveSummary(): GatewayResult<DriveSummaryUi> =
        // The UI summary is a composition target, not a native one-to-one API.
        unavailable("list_folder", "G2")

    override suspend fun galleryItems(): GatewayResult<List<GalleryItemUi>> =
        unavailable("list_folder", "G2")

    override suspend fun jobs(): GatewayResult<List<JobUi>> =
        unavailable("list_jobs", "G2")

    override suspend fun checkDownloadUrl(url: String): GatewayResult<Unit> = withContext(Dispatchers.Default) {
        if (Validators.isLocalOrPrivateHost(url)) {
            GatewayResult.Failure(UiError.Permission())
        } else {
            GatewayResult.Failure(UiError.NotImplemented("add_http_url", "G2"))
        }
    }

    private suspend fun <T> unavailable(operation: String, targetWave: String): GatewayResult<T> =
        GatewayResult.Failure(UiError.NotImplemented(operation, targetWave))

}

/** Map a generated native error without dropping its stable metadata. */
internal fun mapStgException(error: StgException): UiError {
    val metadata = error.nativeInfo().toUiErrorInfo()
    return when (error) {
        is StgException.Network -> UiError.Network(metadata)
        is StgException.RateLimit -> UiError.RateLimit(error.seconds.toLong(), metadata)
        is StgException.Authentication -> UiError.Authentication(metadata)
        is StgException.Permission -> UiError.Permission(metadata)
        is StgException.NotFound -> UiError.NotFound(metadata)
        is StgException.Conflict -> UiError.Conflict(metadata)
        is StgException.Integrity -> UiError.Integrity(metadata)
        is StgException.Crypto -> UiError.Crypto(metadata)
        is StgException.StorageFull -> UiError.StorageFull(metadata)
        is StgException.Database -> UiError.Database(metadata)
        is StgException.ReadOnly -> UiError.ReadOnly(metadata)
        is StgException.Cancelled -> UiError.Cancelled(metadata)
        is StgException.InvalidArgument -> UiError.InvalidArgument(metadata)
        is StgException.Unsupported -> UiError.Unsupported(metadata)
        is StgException.NotImplemented -> UiError.NotImplemented(
            operation = error.operation,
            targetWave = error.targetWave,
            info = metadata,
        )
        is StgException.InvalidState -> UiError.InvalidState(metadata)
        is StgException.Internal -> UiError.Internal(metadata.code, metadata)
    }
}

/** Read the actual record property on each generated error variant. */
private fun StgException.nativeInfo(): FfiErrorInfo = when (this) {
    is StgException.Network -> info
    is StgException.RateLimit -> info
    is StgException.Authentication -> info
    is StgException.Permission -> info
    is StgException.NotFound -> info
    is StgException.Conflict -> info
    is StgException.Integrity -> info
    is StgException.Crypto -> info
    is StgException.StorageFull -> info
    is StgException.Database -> info
    is StgException.ReadOnly -> info
    is StgException.Cancelled -> info
    is StgException.InvalidArgument -> info
    is StgException.Unsupported -> info
    is StgException.NotImplemented -> info
    is StgException.InvalidState -> info
    is StgException.Internal -> info
}

private fun FfiErrorInfo.toUiErrorInfo(): UiErrorInfo = UiErrorInfo(
    code = code,
    retry = retry,
    action = action,
)
