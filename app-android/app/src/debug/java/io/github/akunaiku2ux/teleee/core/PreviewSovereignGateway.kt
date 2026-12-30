package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.delay

/**
 * Debug-only preview gateway (source set `debug/` — UI-HC-08).
 *
 * This class must never be reachable from the release source set. The CI
 * static gate fails the build if the name appears under src/main or
 * src/release. It exists so Compose previews and debug builds can show
 * populated states before core waves G1–G3 land. These values are preview
 * data only and never represent a live account or Test DC connection.
 */
class PreviewSovereignGateway : SovereignGateway {

    private var ready = false

    override suspend fun initialize(): GatewayResult<Unit> {
        delay(150)
        ready = true
        return GatewayResult.Success(Unit)
    }

    override suspend fun shutdown(): GatewayResult<Unit> {
        ready = false
        return GatewayResult.Success(Unit)
    }

    override suspend fun engineState(): GatewayResult<EngineUiState> =
        GatewayResult.Success(if (ready) EngineUiState.READY else EngineUiState.NEW)

    override suspend fun versionInfo(): GatewayResult<VersionUi> = GatewayResult.Success(
        VersionUi(
            coreVersion = "0.3.0-preview",
            tlLayer = 237,
            androidTarget = "aarch64-linux-android",
            rustToolchain = "1.89.0",
        ),
    )

    override suspend fun selfCheck(): GatewayResult<SelfCheckUi> {
        delay(200)
        return GatewayResult.Success(SelfCheckUi(storage = true, pqc = true, tls = true))
    }

    override suspend fun startPhoneLogin(phone: PhoneInput): GatewayResult<LoginChallenge> {
        delay(250)
        return GatewayResult.Success(LoginChallenge("preview-phone-challenge"))
    }

    override suspend fun verifyLoginCode(
        challenge: LoginChallenge,
        code: CodeInput,
    ): GatewayResult<LoginResult> {
        delay(250)
        if (challenge.handle != "preview-phone-challenge") {
            return GatewayResult.Failure(UiError.InvalidArgument())
        }
        return if (code.code == "00000") {
            GatewayResult.Failure(UiError.Authentication())
        } else {
            GatewayResult.Success(LoginResult.PasswordRequired)
        }
    }

    override suspend fun resendLoginCode(challenge: LoginChallenge): GatewayResult<Unit> {
        delay(200)
        return GatewayResult.Success(Unit)
    }

    override suspend fun submitLoginPassword(
        challenge: LoginChallenge,
        password: SecretInput,
    ): GatewayResult<AccountRef> {
        delay(250)
        if (challenge.handle != "preview-phone-challenge") {
            return GatewayResult.Failure(UiError.InvalidArgument())
        }
        return if (password.value.isEmpty()) {
            GatewayResult.Failure(UiError.InvalidArgument())
        } else {
            GatewayResult.Success(AccountRef("preview-account"))
        }
    }

    override suspend fun startQrLogin(): GatewayResult<QrChallenge> {
        delay(200)
        return GatewayResult.Success(previewQrChallenge())
    }

    override suspend fun refreshQrLogin(challenge: QrChallenge): GatewayResult<QrChallenge> {
        delay(200)
        return GatewayResult.Success(previewQrChallenge())
    }

    override suspend fun cancelQrLogin(challenge: QrChallenge): GatewayResult<Unit> =
        GatewayResult.Success(Unit)

    private fun previewQrChallenge(): QrChallenge = QrChallenge(
        loginUrl = "https://example.invalid/teleee-preview-login",
        expiresAtUnix = System.currentTimeMillis() / 1_000 + 120,
    )

    override suspend fun dialogs(): GatewayResult<List<DialogUi>> = GatewayResult.Success(
        listOf(
            DialogUi("d1", "Saved Messages", "Preview message", 0, "09:30", ghost = false),
            DialogUi("d2", "Project group", "Preview: build green", 3, "10:12", ghost = false),
            DialogUi("d3", "Ghost contact", "Encrypted preview", 1, "11:05", ghost = true),
        ),
    )

    override suspend fun driveSummary(): GatewayResult<DriveSummaryUi> = GatewayResult.Success(
        DriveSummaryUi(
            totalBytes = 1_234_567_890L,
            fileCount = 42,
            syncLabel = "Preview catalog",
            readOnly = false,
        ),
    )

    override suspend fun galleryItems(): GatewayResult<List<GalleryItemUi>> = GatewayResult.Success(
        listOf(
            GalleryItemUi("g1", "IMG_preview_001.jpg", null),
            GalleryItemUi("g2", "VID_preview_002.mp4", "0:42"),
        ),
    )

    override suspend fun jobs(): GatewayResult<List<JobUi>> = GatewayResult.Success(
        listOf(
            JobUi("j1", "upload.bin", "Queued (preview)", null),
        ),
    )

    override suspend fun checkDownloadUrl(url: String): GatewayResult<Unit> =
        if (Validators.isLocalOrPrivateHost(url)) {
            GatewayResult.Failure(UiError.Permission())
        } else {
            GatewayResult.Success(Unit)
        }

    override suspend fun restartEngine(): GatewayResult<Unit> {
        shutdown()
        return initialize()
    }
}
