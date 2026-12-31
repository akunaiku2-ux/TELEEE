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
            coreVersion = "0.1.0-preview",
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
        return GatewayResult.Success(LoginChallenge("preview-challenge-do-not-use-in-production"))
    }

    override suspend fun verifyLoginCode(challenge: LoginChallenge, code: CodeInput): GatewayResult<LoginResultUi> {
        delay(250)
        return if (code.code == "00000") {
            GatewayResult.Failure(UiError.Authentication)
        } else {
            GatewayResult.Success(LoginResultUi.PasswordRequired)
        }
    }

    override suspend fun submitLoginPassword(challenge: LoginChallenge, password: SecretInput): GatewayResult<LoginResultUi> {
        delay(250)
        return if (password.reveal().isEmpty()) {
            GatewayResult.Failure(UiError.InvalidArgument)
        } else {
            GatewayResult.Success(LoginResultUi.Authenticated("preview-account-ref-do-not-use"))
        }
    }

    override suspend fun startQrLogin(): GatewayResult<QrChallenge> {
        delay(200)
        return GatewayResult.Success(
            QrChallenge(
                loginUrl = "https://t.me/preview-qr-do-not-use-in-production",
                expiresInSeconds = 120,
            ),
        )
    }

    override suspend fun dialogs(): GatewayResult<List<DialogUi>> = GatewayResult.Success(
        listOf(
            DialogUi("d1", "Saved Messages", "Preview message", 0, "09:30", ghost = false),
            DialogUi("d2", "Project group", "Preview: build green", 3, "10:12", ghost = false),
            DialogUi("d3", "Ghost contact", "Encrypted preview", 1, "11:05", ghost = true),
        ),
    )

    override suspend fun catalogPage(cursor: String?, limit: Int): GatewayResult<CatalogPageUi> {
        delay(200)
        val all = previewCatalog
        val start = (cursor?.toIntOrNull() ?: 0).coerceIn(0, all.size)
        val end = minOf(start + limit.coerceIn(1, CatalogBounds.PAGE_SIZE), all.size)
        return GatewayResult.Success(
            CatalogPageUi(
                items = all.subList(start, end),
                nextCursor = if (end < all.size) end.toString() else null,
            ),
        )
    }

    override suspend fun clearEngineCache(): GatewayResult<Unit> {
        delay(150)
        // Even in preview there is no engine cache to clear: the honest
        // typed result (ADR 0107). App-cache clearing stays separate.
        return GatewayResult.Failure(UiError.NotImplemented("clear_engine_cache", "G2"))
    }

    private val previewCatalog: List<CatalogItemUi> = listOf(
        CatalogItemUi("d1", "Camera", CatalogKind.FOLDER, null),
        CatalogItemUi("p1", "IMG_preview_001.jpg", CatalogKind.PHOTO, 2_400_000L),
        CatalogItemUi("v1", "VID_preview_002.mp4", CatalogKind.VIDEO, 18_900_000L),
        CatalogItemUi("a1", "AUDIO_preview_003.m4a", CatalogKind.AUDIO, 3_100_000L),
        CatalogItemUi("doc1", "Preview_notes.pdf", CatalogKind.DOCUMENT, 240_000L),
        CatalogItemUi("f1", "archive_preview.zip", CatalogKind.FILE, 9_800_000L),
    )

    override suspend fun jobs(): GatewayResult<List<JobUi>> = GatewayResult.Success(
        listOf(
            JobUi("j1", "upload.bin", "Queued (preview)", null),
        ),
    )

    override suspend fun checkDownloadUrl(url: String): GatewayResult<Unit> =
        if (Validators.isLocalOrPrivateHost(url)) {
            GatewayResult.Failure(UiError.Permission)
        } else {
            GatewayResult.Success(Unit)
        }

    override suspend fun restartEngine(): GatewayResult<Unit> {
        shutdown()
        return initialize()
    }
}
