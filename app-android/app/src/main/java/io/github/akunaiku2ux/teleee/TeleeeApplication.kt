package io.github.akunaiku2ux.teleee

import android.app.Application
import io.github.akunaiku2ux.teleee.core.EngineStateStore
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.SovereignGateway
import io.github.akunaiku2ux.teleee.core.UniFFIGateway
import io.github.akunaiku2ux.teleee.data.PrefsRepository
import io.github.akunaiku2ux.teleee.platform.CacheScanner
import io.github.akunaiku2ux.teleee.platform.KeystoreManager
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Manual dependency container (ADR-0100: no DI framework in G0).
 * Exactly one gateway/engine instance per process (BAB 7.7).
 */
class TeleeeApplication : Application() {

    val gateway: SovereignGateway = UniFFIGateway()
    val engineStore = EngineStateStore()
    val keystoreManager: KeystoreManager by lazy { KeystoreManager(this) }
    val cacheScanner: CacheScanner by lazy { CacheScanner(this) }
    val prefs: PrefsRepository by lazy { PrefsRepository(this) }

    private val _pendingSharedText = MutableStateFlow<String?>(null)

    /** Text/links handed in via SEND/VIEW intents, validated before use. */
    val pendingSharedText: StateFlow<String?> = _pendingSharedText.asStateFlow()

    fun offerSharedText(text: String) {
        // Code-point truncation: Char-based take() could split a
        // surrogate pair at the boundary (ADR 0117/0125).
        _pendingSharedText.value = Formatters.takeCodePoints(text, MAX_SHARED_TEXT_CHARS)
    }

    fun consumeSharedText() {
        _pendingSharedText.value = null
    }

    private companion object {
        const val MAX_SHARED_TEXT_CHARS = 4_000
    }
}
