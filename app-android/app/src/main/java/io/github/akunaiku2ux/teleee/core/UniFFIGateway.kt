package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.stg_ffi.Authenticated as FfiAuthenticated
import uniffi.stg_ffi.FfiConnectionStatus
import uniffi.stg_ffi.FfiConnectionSubstate
import uniffi.stg_ffi.FfiErrorInfo
import uniffi.stg_ffi.LoginChallenge as FfiLoginChallenge
import uniffi.stg_ffi.LoginOutcome
import uniffi.stg_ffi.QrChallenge as FfiQrChallenge
import uniffi.stg_ffi.StgEngine
import uniffi.stg_ffi.StgException

/**
 * Production gateway over the generated UniFFI 0.32.2 bindings.
 *
 * Contract baseline is docs/contracts at 0.3.0 (tag `core-contract-v0.3.0`,
 * merged PR #5): StgEngine exposes new/initialize/shutdown/state/versionInfo/
 * selfCheck, and every StgException variant carries stable FfiErrorInfo
 * metadata (code/retry/action) plus its payload (RateLimit.seconds,
 * NotImplemented.operation + targetWave). The mapping below preserves all of
 * it: targetWave always comes from the native payload (never null, never
 * inferred from the calling screen — ui-handoff-map §2), and metadata rides
 * along in [GatewayResult.Failure.meta]. Migrated in the G0.5 batch; see
 * docs/adr/0106-contract-0.3.0-migration.md.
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

    private suspend fun <T> call(block: (StgEngine) -> T): GatewayResult<T> =
        withContext(Dispatchers.Default) {
            when (val current = handle) {
                is EngineHandle.Missing -> GatewayResult.Failure(current.error)
                is EngineHandle.Ready -> try {
                    GatewayResult.Success(block(current.engine))
                } catch (e: StgException) {
                    e.toGatewayFailure()
                } catch (e: Exception) {
                    GatewayResult.Failure(UiError.Internal("FFI_CALL"))
                }
            }
        }

    override suspend fun initialize(): GatewayResult<Unit> = call { it.initialize() }

    override suspend fun shutdown(): GatewayResult<Unit> = call { it.shutdown() }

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

    override suspend fun connectionStatus(): GatewayResult<ConnectionStatusUi> =
        call { it.connectionStatus() }.fold(
            onSuccess = { info -> GatewayResult.Success(info.toUiConnectionStatus()) },
            onFailure = { error -> GatewayResult.Failure(error) },
        )

    override suspend fun selfCheck(): GatewayResult<SelfCheckUi> =
        call { it.selfCheck() }.fold(
            onSuccess = { report ->
                GatewayResult.Success(SelfCheckUi(storage = report.storage, pqc = report.pqc, tls = report.tls))
            },
            onFailure = { GatewayResult.Failure(it) },
        )

    /**
     * Engine ownership: this gateway is the single owner of the [StgEngine]
     * handle. Restart swaps [handle] FIRST (concurrent callers immediately
     * see the fresh engine, never the closing one), then closes the old
     * engine exactly once — the old reference is dropped right after, so no
     * second close path exists. `shutdown()` (state transition) and
     * `close()` (pointer release) are deliberately distinct calls.
     */
    override suspend fun restartEngine(): GatewayResult<Unit> {
        shutdown()
        val old = handle
        handle = createHandle()
        if (old is EngineHandle.Ready) {
            runCatching { old.engine.close() }
        }
        return initialize()
    }

    // --- Operations not present in the G0 contract yet (BAB 2.2 waves). ---

    // Auth is wired to the G1 FFI surface merged in PR #18 (main
    // 483de64). The core implementation behind it is still an honest
    // NotImplemented stub, so today these calls surface typed NI-G1
    // failures (with native metadata preserved by call{}) exactly like
    // before — through the real boundary, ready to go live when core
    // fills in. Secrets/code are passed only for the duration of the
    // call and never retained or logged by the gateway.
    override suspend fun startPhoneLogin(phone: PhoneInput): GatewayResult<LoginChallenge> =
        call { it.startPhoneLogin(phone.e164).toUiLoginChallenge() }

    override suspend fun verifyLoginCode(challenge: LoginChallenge, code: CodeInput): GatewayResult<LoginResultUi> =
        call { it.verifyLoginCode(challenge.id, code.code).toLoginResultUi() }

    override suspend fun submitLoginPassword(challenge: LoginChallenge, password: SecretInput): GatewayResult<LoginResultUi> =
        call { it.submitLoginPassword(challenge.id, password.reveal()).toLoginResultUi() }

    override suspend fun startQrLogin(): GatewayResult<QrChallenge> =
        call { it.startQrLogin().toUiQrChallenge() }

    override suspend fun dialogs(): GatewayResult<List<DialogUi>> =
        GatewayResult.Failure(UiError.NotImplemented("dialogs", "G3"))

    // No such G2 catalog FFI methods exist in the 0.3.0 surface yet:
    // typed NotImplemented(G2) is the honest result (ADR 0107).
    override suspend fun catalogPage(cursor: String?, limit: Int): GatewayResult<CatalogPageUi> =
        GatewayResult.Failure(UiError.NotImplemented("catalog_page_list", "G2"))

    override suspend fun clearEngineCache(): GatewayResult<Unit> =
        // Engine cache is CORE-owned; the UI app-cache scanner never
        // claims to clear it. Category taxonomy arrives with G2.
        GatewayResult.Failure(UiError.NotImplemented("clear_engine_cache", "G2"))

    override suspend fun jobs(): GatewayResult<List<JobUi>> =
        GatewayResult.Failure(UiError.NotImplemented("jobs", "G2"))

    override suspend fun checkDownloadUrl(url: String): GatewayResult<Unit> = withContext(Dispatchers.Default) {
        if (Validators.isLocalOrPrivateHost(url)) {
            GatewayResult.Failure(UiError.Permission)
        } else {
            GatewayResult.Failure(UiError.NotImplemented("check_download_url", "G2"))
        }
    }

}

/**
 * Production mapping from generated UniFFI exceptions (contract 0.3.0) to UI
 * errors. `NotImplemented.targetWave` is read from the native payload and
 * stable metadata is preserved into [GatewayResult.Failure.meta]; nothing is
 * guessed from the calling screen (ui-handoff-map §2, ADR 0106).
 */
internal fun FfiLoginChallenge.toUiLoginChallenge(): LoginChallenge =
    LoginChallenge(id = id)

internal fun FfiConnectionStatus.toUiConnectionStatus(): ConnectionStatusUi =
    ConnectionStatusUi(
        dcId = dcId,
        clockSkewMs = clockSkewMs,
        substate = substate.toUiConnectionSubstate(),
    )

internal fun FfiConnectionSubstate.toUiConnectionSubstate(): ConnectionSubstateUi = when (this) {
    FfiConnectionSubstate.NOT_CONNECTED -> ConnectionSubstateUi.NOT_CONNECTED
    FfiConnectionSubstate.HANDSHAKING -> ConnectionSubstateUi.HANDSHAKING
    FfiConnectionSubstate.INITIALIZING -> ConnectionSubstateUi.INITIALIZING
    FfiConnectionSubstate.READY -> ConnectionSubstateUi.READY
}

internal fun LoginOutcome.toLoginResultUi(): LoginResultUi = when (this) {
    is LoginOutcome.PasswordRequired -> LoginResultUi.PasswordRequired
    is LoginOutcome.Authenticated -> LoginResultUi.Authenticated(accountRef = accountRef)
}

internal fun FfiAuthenticated.toLoginResultUi(): LoginResultUi =
    LoginResultUi.Authenticated(accountRef = accountRef)

internal fun FfiQrChallenge.toUiQrChallenge(): QrChallenge =
    QrChallenge(loginUrl = loginUrl, expiresInSeconds = expiresInSeconds.toInt())

internal fun StgException.toGatewayFailure(): GatewayResult.Failure =
    GatewayResult.Failure(error = toUiError(), meta = toMeta())

internal fun StgException.toUiError(): UiError = when (this) {
    is StgException.Network -> UiError.Network
    is StgException.RateLimit -> UiError.RateLimit(seconds = seconds.toLong())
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
    is StgException.NotImplemented ->
        UiError.NotImplemented(operation = operation, targetWave = targetWave)
    is StgException.InvalidState -> UiError.InvalidState
    is StgException.Internal -> UiError.Internal(code = info.code)
}

internal fun StgException.toMeta(): ErrorMetaUi = when (this) {
    is StgException.Network -> info.toMetaUi()
    is StgException.RateLimit -> info.toMetaUi()
    is StgException.Authentication -> info.toMetaUi()
    is StgException.Permission -> info.toMetaUi()
    is StgException.NotFound -> info.toMetaUi()
    is StgException.Conflict -> info.toMetaUi()
    is StgException.Integrity -> info.toMetaUi()
    is StgException.Crypto -> info.toMetaUi()
    is StgException.StorageFull -> info.toMetaUi()
    is StgException.Database -> info.toMetaUi()
    is StgException.ReadOnly -> info.toMetaUi()
    is StgException.Cancelled -> info.toMetaUi()
    is StgException.InvalidArgument -> info.toMetaUi()
    is StgException.Unsupported -> info.toMetaUi()
    is StgException.NotImplemented -> info.toMetaUi()
    is StgException.InvalidState -> info.toMetaUi()
    is StgException.Internal -> info.toMetaUi()
}

private fun FfiErrorInfo.toMetaUi(): ErrorMetaUi =
    ErrorMetaUi(code = code, retry = retry, action = action)
