package io.github.akunaiku2ux.teleee.core

import kotlinx.coroutines.delay

/**
 * Debug-only preview gateway (source set `debug/` — UI-HC-08).
 *
 * This class must never be reachable from the release source set. The CI
 * static gate fails the build if the name appears under src/main or
 * src/release. It exists so Compose previews and debug builds can show
 * populated states before core waves G1–G3 land.
 */
class PreviewSovereignGateway : SovereignGateway {

    private var ready = false

    override suspend fun initialize(): Result<Unit, UiError> {
        delay(150)
        ready = true
        return Result.success(Unit)
    }

    override suspend fun shutdown(): Result<Unit, UiError> {
        ready = false
        return Result.success(Unit)
    }

    override suspend fun engineState(): Result<EngineUiState, UiError> =
        Result.success(if (ready) EngineUiState.READY else EngineUiState.NEW)

    override suspend fun versionInfo(): Result<VersionUi, UiError> = Result.success(
        VersionUi(
            coreVersion = "0.1.0-preview",
            tlLayer = 237,
            androidTarget = "aarch64-linux-android",
            rustToolchain = "1.89.0",
        ),
    )

    override suspend fun selfCheck(): Result<SelfCheckUi, UiError> {
        delay(200)
        return Result.success(SelfCheckUi(storage = true, pqc = true, tls = true))
    }

    override suspend fun requestLoginCode(phoneE164: String): Result<Unit, UiError> {
        delay(250)
        return Result.success(Unit)
    }

    override suspend fun verifyLoginCode(phoneE164: String, code: String): Result<Unit, UiError> {
        delay(250)
        return if (code == "00000") {
            Result.failure(UiError.Authentication)
        } else {
            Result.success(Unit)
        }
    }

    override suspend fun submitTwoFactorPassword(password: String): Result<Unit, UiError> {
        delay(250)
        return if (password.isEmpty()) {
            Result.failure(UiError.InvalidArgument)
        } else {
            Result.success(Unit)
        }
    }

    override suspend fun requestQrToken(): Result<String, UiError> {
        delay(200)
        return Result.success("tg-login-preview-token-do-not-use-in-production")
    }

    override suspend fun dialogs(): Result<List<DialogUi>, UiError> = Result.success(
        listOf(
            DialogUi("d1", "Saved Messages", "Preview message", 0, "09:30", ghost = false),
            DialogUi("d2", "Project group", "Preview: build green", 3, "10:12", ghost = false),
            DialogUi("d3", "Ghost contact", "Encrypted preview", 1, "11:05", ghost = true),
        ),
    )

    override suspend fun driveSummary(): Result<DriveSummaryUi, UiError> = Result.success(
        DriveSummaryUi(
            totalBytes = 1_234_567_890L,
            fileCount = 42,
            syncLabel = "Preview catalog",
            readOnly = false,
        ),
    )

    override suspend fun galleryItems(): Result<List<GalleryItemUi>, UiError> = Result.success(
        listOf(
            GalleryItemUi("g1", "IMG_preview_001.jpg", null),
            GalleryItemUi("g2", "VID_preview_002.mp4", "0:42"),
        ),
    )

    override suspend fun jobs(): Result<List<JobUi>, UiError> = Result.success(
        listOf(
            JobUi("j1", "upload.bin", "Queued (preview)", null),
        ),
    )

    override suspend fun checkDownloadUrl(url: String): Result<Unit, UiError> =
        if (Validators.isLocalOrPrivateHost(url)) {
            Result.failure(UiError.Permission)
        } else {
            Result.success(Unit)
        }

    override suspend fun restartEngine(): Result<Unit, UiError> {
        shutdown()
        return initialize()
    }
}
