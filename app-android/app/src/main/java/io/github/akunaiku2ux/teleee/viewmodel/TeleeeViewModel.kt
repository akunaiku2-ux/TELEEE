package io.github.akunaiku2ux.teleee.viewmodel

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import io.github.akunaiku2ux.teleee.TeleeeApplication
import io.github.akunaiku2ux.teleee.core.ErrorLocalizer
import io.github.akunaiku2ux.teleee.core.CatalogPager
import io.github.akunaiku2ux.teleee.core.DriveSummaryComposer
import io.github.akunaiku2ux.teleee.core.GalleryComposer
import io.github.akunaiku2ux.teleee.core.SecretInput
import io.github.akunaiku2ux.teleee.core.QrChallenge
import io.github.akunaiku2ux.teleee.core.PhoneInput
import io.github.akunaiku2ux.teleee.core.LoginResultUi
import io.github.akunaiku2ux.teleee.core.LoginChallenge
import io.github.akunaiku2ux.teleee.core.CodeInput
import io.github.akunaiku2ux.teleee.core.DialogUi
import io.github.akunaiku2ux.teleee.core.DriveSummaryUi
import io.github.akunaiku2ux.teleee.core.EngineUiState
import io.github.akunaiku2ux.teleee.core.GalleryItemUi
import io.github.akunaiku2ux.teleee.core.JobUi
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.data.PrefsUi
import io.github.akunaiku2ux.teleee.data.Environment
import io.github.akunaiku2ux.teleee.data.ThemeMode
import io.github.akunaiku2ux.teleee.platform.CacheDirKind
import io.github.akunaiku2ux.teleee.platform.DirSize
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import io.github.akunaiku2ux.teleee.core.onSuccess
import io.github.akunaiku2ux.teleee.core.onFailure
import io.github.akunaiku2ux.teleee.core.fold

enum class AuthStep { PHONE, CODE, PASSWORD, DONE }

data class AuthUi(
    val step: AuthStep = AuthStep.PHONE,
    val phone: String = "",
    /** Opaque challenge for the in-flight login attempt; never logged/persisted. */
    val challenge: LoginChallenge? = null,
    val busy: Boolean = false,
    val error: UiError? = null,
    val qrChallenge: QrChallenge? = null,
    val qrCountdownSeconds: Int = 120,
    val needsPassword: Boolean = false,
)

/** API hash lives here only in memory; it is wiped after onboarding. */
data class OnboardingUi(
    val apiId: String = "",
    val apiHash: String = "",
    val busy: Boolean = false,
)

data class LabEntry(val epochMillis: Long, val text: String)

data class StorageUi(
    val sizes: List<DirSize> = emptyList(),
    val scanning: Boolean = false,
    val lastFreedBytes: Long? = null,
    /** Failure of the separate engine-cache action (ADR 0107), if any. */
    val engineCacheError: UiError? = null,
)

/**
 * Single ViewModel for the G0 shell. Holds no Activity Context (BAB 21.1);
 * coroutines are cancelled with the ViewModel, engine calls run on the
 * gateway's dispatcher, and secrets never enter saved state.
 */
class TeleeeViewModel(
    private val app: TeleeeApplication,
) : AndroidViewModel(app) {

    private val gateway = app.gateway
    private val store = app.engineStore

    val prefsUi: StateFlow<PrefsUi> = app.prefs.flow
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), PrefsUi())

    val snapshot = store.snapshot

    private val _dialogs = MutableStateFlow<UiState<List<DialogUi>>>(UiState.Loading)
    val dialogs: StateFlow<UiState<List<DialogUi>>> = _dialogs.asStateFlow()

    private val _gallery = MutableStateFlow<UiState<List<GalleryItemUi>>>(UiState.Loading)
    val gallery: StateFlow<UiState<List<GalleryItemUi>>> = _gallery.asStateFlow()

    private val _jobs = MutableStateFlow<UiState<List<JobUi>>>(UiState.Loading)
    val jobs: StateFlow<UiState<List<JobUi>>> = _jobs.asStateFlow()

    private val _drive = MutableStateFlow<UiState<DriveSummaryUi>>(UiState.Loading)
    val drive: StateFlow<UiState<DriveSummaryUi>> = _drive.asStateFlow()

    private val _auth = MutableStateFlow(AuthUi())
    val auth: StateFlow<AuthUi> = _auth.asStateFlow()

    private val _onboarding = MutableStateFlow(OnboardingUi())
    val onboarding: StateFlow<OnboardingUi> = _onboarding.asStateFlow()

    private val _labLog = MutableStateFlow<List<LabEntry>>(emptyList())
    val labLog: StateFlow<List<LabEntry>> = _labLog.asStateFlow()

    private val _storage = MutableStateFlow(StorageUi())
    val storage: StateFlow<StorageUi> = _storage.asStateFlow()

    private val _switchMessage = MutableStateFlow<String?>(null)
    val switchMessage: StateFlow<String?> = _switchMessage.asStateFlow()

    init {
        viewModelScope.launch { initializeEngine() }
    }

    private fun addLabLog(text: String) {
        val entry = LabEntry(epochMillis = System.currentTimeMillis(), text = text)
        _labLog.value = (listOf(entry) + _labLog.value).take(MAX_LOG_ENTRIES)
    }

    fun clearLabLog() {
        _labLog.value = emptyList()
    }

    fun initializeEngine() {
        viewModelScope.launch {
            gateway.initialize().onSuccess {
                store.setState(EngineUiState.READY)
                addLabLog("engine.initialize -> ready")
            }.onFailure { error ->
                store.setError(error as UiError)
                addLabLog("engine.initialize -> ${ErrorLocalizer.codeFor(error)}")
            }
            gateway.versionInfo().onSuccess { version ->
                store.setVersion(version)
                addLabLog("version_info -> core=${version.coreVersion} tl=${version.tlLayer}")
            }.onFailure { store.setError(it as UiError) }
            val masterKeyReady = withContext(Dispatchers.IO) { app.keystoreManager.hasWrappedKey() }
            store.setMasterKeyReady(masterKeyReady)
        }
    }

    fun runSelfCheck() {
        viewModelScope.launch {
            gateway.selfCheck().onSuccess { report ->
                store.setSelfCheck(report)
                store.clearError()
                addLabLog(
                    "self_check -> storage=${report.storage} pqc=${report.pqc} tls=${report.tls}",
                )
            }.onFailure {
                store.setError(it as UiError)
                addLabLog("self_check -> ${ErrorLocalizer.codeFor(it)}")
            }
        }
    }

    /** Redacted, secret-free report the user can paste into a chat (BAB 8.4). */
    fun buildLabReport(): String {
        val snap = store.snapshot.value
        val version = snap.version
        val report = snap.selfCheck
        val device = android.os.Build.MODEL ?: "unknown"
        val androidVersion = android.os.Build.VERSION.RELEASE ?: "unknown"
        val lines = mutableListOf<String>()
        lines += "TELEEE Protocol Lab report"
        lines += "device=$device android=$androidVersion"
        lines += "engine=${version?.coreVersion ?: "?"} tl=${version?.tlLayer ?: "?"} target=${version?.androidTarget ?: "?"} state=${snap.state.name.lowercase()}"
        lines += "self_check: storage=${report?.storage} pqc=${report?.pqc} tls=${report?.tls}"
        lines += "master_key_wrapped=${snap.masterKeyReady}"
        lines += "recent:"
        _labLog.value.take(10).forEach { lines += "- ${it.text}" }
        return lines.joinToString("\n")
    }

    // --- Onboarding -------------------------------------------------------

    fun setOnboardingApiId(value: String) {
        _onboarding.value = _onboarding.value.copy(apiId = value)
    }

    fun setOnboardingApiHash(value: String) {
        _onboarding.value = _onboarding.value.copy(apiHash = value)
    }

    fun completeOnboarding() {
        val current = _onboarding.value
        viewModelScope.launch {
            _onboarding.value = current.copy(busy = true)
            // Only the (non-secret) API ID and environment are persisted.
            app.prefs.setApiId(current.apiId)
            app.prefs.setOnboardingDone(true)
            // Master key is created behind Keystore; the API hash itself is
            // wiped from memory and never written to disk in G0 because the
            // contract has no credential consumer yet.
            val created = withContext(Dispatchers.IO) { app.keystoreManager.ensureWrappedMasterKey() }
            store.setMasterKeyReady(created)
            _onboarding.value = OnboardingUi(apiId = current.apiId, apiHash = "")
            initializeEngine()
        }
    }

    // --- Preference setters (persisted via Prefs; secrets never stored) ---

    fun selectEnvironment(environment: Environment) {
        viewModelScope.launch { app.prefs.setEnvironment(environment) }
    }

    fun setThemeMode(mode: ThemeMode) {
        viewModelScope.launch { app.prefs.setThemeMode(mode) }
    }

    fun setDynamicColor(enabled: Boolean) {
        viewModelScope.launch { app.prefs.setDynamicColor(enabled) }
    }

    fun setCacheQuotaMb(mb: Int) {
        viewModelScope.launch { app.prefs.setCacheQuotaMb(mb) }
    }

    fun setFlagSecure(enabled: Boolean) {
        viewModelScope.launch { app.prefs.setFlagSecure(enabled) }
    }

    fun setReadOnly(enabled: Boolean) {
        viewModelScope.launch { app.prefs.setReadOnly(enabled) }
    }

    fun setAutoClear(enabled: Boolean) {
        viewModelScope.launch { app.prefs.setAutoClear(enabled) }
    }

    fun setAccountLabel(label: String) {
        viewModelScope.launch { app.prefs.setAccountLabel(label) }
    }

    // --- Auth wizard ------------------------------------------------------

    fun setAuthPhone(value: String) {
        _auth.value = _auth.value.copy(phone = value, error = null)
    }

    fun resetAuth() {
        _auth.value = AuthUi(phone = _auth.value.phone)
    }

    fun sendLoginCode() {
        val current = _auth.value
        viewModelScope.launch {
            _auth.value = current.copy(busy = true, error = null)
            gateway.startPhoneLogin(PhoneInput(current.phone)).onSuccess { challenge ->
                _auth.value = _auth.value.copy(step = AuthStep.CODE, challenge = challenge, busy = false)
                addLabLog("auth.request_code -> sent")
            }.onFailure {
                _auth.value = _auth.value.copy(busy = false, error = it as UiError)
                addLabLog("auth.request_code -> ${ErrorLocalizer.codeFor(it)}")
            }
        }
    }

    fun verifyLoginCode(code: String) {
        val current = _auth.value
        val challenge = current.challenge
        if (challenge == null) {
            _auth.value = current.copy(error = UiError.InvalidArgument)
            return
        }
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            gateway.verifyLoginCode(challenge, CodeInput(code)).onSuccess { result ->
                _auth.value = when (result) {
                    LoginResultUi.PasswordRequired ->
                        _auth.value.copy(step = AuthStep.PASSWORD, needsPassword = true, busy = false)
                    is LoginResultUi.Authenticated ->
                        _auth.value.copy(step = AuthStep.DONE, busy = false)
                }
            }.onFailure {
                _auth.value = _auth.value.copy(busy = false, error = it as UiError)
            }
        }
    }

    fun submitPassword(password: String) {
        val challenge = _auth.value.challenge
        if (challenge == null) {
            _auth.value = _auth.value.copy(error = UiError.InvalidArgument)
            return
        }
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            gateway.submitLoginPassword(challenge, SecretInput(password)).onSuccess { result ->
                _auth.value = when (result) {
                    LoginResultUi.PasswordRequired ->
                        _auth.value.copy(step = AuthStep.PASSWORD, busy = false, error = UiError.Internal("LOGIN_SEQUENCE"))
                    is LoginResultUi.Authenticated ->
                        _auth.value.copy(step = AuthStep.DONE, busy = false)
                }
            }.onFailure {
                _auth.value = _auth.value.copy(busy = false, error = it as UiError)
            }
        }
    }

    fun refreshQrToken() {
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            gateway.startQrLogin().onSuccess { qr ->
                _auth.value = _auth.value.copy(
                    qrChallenge = qr,
                    qrCountdownSeconds = qr.expiresInSeconds.coerceAtLeast(1),
                    busy = false,
                )
            }.onFailure {
                _auth.value = _auth.value.copy(busy = false, error = it as UiError)
            }
        }
    }

    fun tickQrCountdown() {
        val current = _auth.value
        if (current.qrCountdownSeconds > 0) {
            _auth.value = current.copy(qrCountdownSeconds = current.qrCountdownSeconds - 1)
        } else {
            _auth.value = current.copy(qrChallenge = null)
        }
    }

    // --- Domain lists -----------------------------------------------------

    fun loadDialogs() {
        viewModelScope.launch {
            _dialogs.value = UiState.Loading
            _dialogs.value = gateway.dialogs().fold(
                onSuccess = { if (it.isEmpty()) UiState.Empty else UiState.Populated(it) },
                onFailure = { UiState.Failed(it as UiError) },
            )
        }
    }

    fun loadDrive() {
        viewModelScope.launch {
            _drive.value = UiState.Loading
            // Composed locally from bounded catalog pages (Issue #8);
            // there is no server-side drive_summary operation.
            _drive.value = CatalogPager.collect(fetch = { cursor, limit ->
                gateway.catalogPage(cursor, limit)
            }).fold(
                onSuccess = { UiState.Populated(DriveSummaryComposer.compose(it)) },
                onFailure = { UiState.Failed(it) },
            )
        }
    }

    fun loadGallery() {
        viewModelScope.launch {
            _gallery.value = UiState.Loading
            _gallery.value = CatalogPager.collect(fetch = { cursor, limit ->
                gateway.catalogPage(cursor, limit)
            }).fold(
                onSuccess = { collection ->
                    val media = GalleryComposer.mediaItems(collection.items)
                    if (media.isEmpty()) UiState.Empty else UiState.Populated(media)
                },
                onFailure = { UiState.Failed(it) },
            )
        }
    }

    fun loadJobs() {
        viewModelScope.launch {
            _jobs.value = UiState.Loading
            _jobs.value = gateway.jobs().fold(
                onSuccess = { if (it.isEmpty()) UiState.Empty else UiState.Populated(it) },
                onFailure = { UiState.Failed(it as UiError) },
            )
        }
    }

    fun checkDownloadUrl(url: String, onResult: (UiError?) -> Unit) {
        viewModelScope.launch {
            gateway.checkDownloadUrl(url).fold(
                onSuccess = { onResult(null) },
                onFailure = { onResult(it as UiError) },
            )
        }
    }

    // --- Storage & account switch -----------------------------------------

    fun refreshStorage() {
        viewModelScope.launch {
            _storage.value = _storage.value.copy(scanning = true, lastFreedBytes = null)
            val sizes = app.cacheScanner.scan()
            _storage.value = StorageUi(sizes = sizes, scanning = false, lastFreedBytes = null)
        }
    }

    /**
     * Clears ONLY the UI app cache (CacheScanner-owned dirs). The CORE
     * engine cache is a separate action ([clearEngineCache]); neither
     * claims to perform the other (Issue #8, ADR 0107).
     */
    fun clearCache() {
        viewModelScope.launch {
            val freed = app.cacheScanner.clearCache()
            _storage.value = _storage.value.copy(lastFreedBytes = freed)
            refreshStorage()
        }
    }

    /** Engine-cache clearing is its own gateway operation (target G2). */
    fun clearEngineCache() {
        viewModelScope.launch {
            _storage.value = _storage.value.copy(engineCacheError = null)
            gateway.clearEngineCache().onFailure {
                _storage.value = _storage.value.copy(engineCacheError = it)
            }
        }
    }

    /**
     * Account-switch sequence (BAB 13.3): restart the engine handle, then —
     * when the toggle is on — clear cache/spool while preserving catalog,
     * sessions and Offline Pins (CacheScanner only touches cache dirs).
     */
    fun restartEngineForSwitch() {
        viewModelScope.launch {
            _switchMessage.value = null
            gateway.restartEngine().onSuccess {
                store.setState(EngineUiState.READY)
                store.clearSelfCheck()
                if (prefsUi.value.autoClearOnSwitch) {
                    app.cacheScanner.clearCache()
                }
                addLabLog("engine.restart_for_switch -> ready auto_clear=${prefsUi.value.autoClearOnSwitch}")
                _switchMessage.value = SWITCH_DONE
                initializeEngine()
            }.onFailure {
                store.setError(it as UiError)
                _switchMessage.value = SWITCH_FAILED
            }
        }
    }

    fun consumeSwitchMessage() {
        _switchMessage.value = null
    }

    /** Redacted preference export: proves no secret fields exist to export. */
    fun buildRedactedConfig(): String {
        val prefs = prefsUi.value
        val snap = store.snapshot.value
        return buildString {
            append("TELEEE redacted config (no secrets)\n")
            append("theme=${prefs.themeMode.name} dynamic_color=${prefs.dynamicColor}\n")
            append("environment=${prefs.environment.name} read_only=${prefs.readOnly}\n")
            append("flag_secure=${prefs.flagSecure} auto_clear=${prefs.autoClearOnSwitch}\n")
            append("cache_quota_mb=${prefs.cacheQuotaMb} onboarding_done=${prefs.onboardingDone}\n")
            append("engine_state=${snap.state.name} master_key_wrapped=${snap.masterKeyReady}\n")
        }
    }

    companion object {
        const val SWITCH_DONE = "done"
        const val SWITCH_FAILED = "failed"
        private const val MAX_LOG_ENTRIES = 100

        fun factory(app: TeleeeApplication): ViewModelProvider.Factory = viewModelFactory {
            initializer { TeleeeViewModel(app) }
        }
    }
}

// Keep CacheDirKind referenced for the storage screen's exhaustive mapping.
@Suppress("unused")
private val cacheKinds: List<CacheDirKind> = CacheDirKind.entries
