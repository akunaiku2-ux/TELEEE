package io.github.akunaiku2ux.teleee.viewmodel

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import io.github.akunaiku2ux.teleee.TeleeeApplication
import io.github.akunaiku2ux.teleee.core.AccountRef
import io.github.akunaiku2ux.teleee.core.AuthEnvironment
import io.github.akunaiku2ux.teleee.core.CodeInput
import io.github.akunaiku2ux.teleee.core.DialogUi
import io.github.akunaiku2ux.teleee.core.DriveSummaryUi
import io.github.akunaiku2ux.teleee.core.EngineUiState
import io.github.akunaiku2ux.teleee.core.GalleryItemUi
import io.github.akunaiku2ux.teleee.core.JobUi
import io.github.akunaiku2ux.teleee.core.LoginChallenge
import io.github.akunaiku2ux.teleee.core.LoginResult
import io.github.akunaiku2ux.teleee.core.PhoneInput
import io.github.akunaiku2ux.teleee.core.QrChallenge
import io.github.akunaiku2ux.teleee.core.SecretInput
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
    val busy: Boolean = false,
    val error: UiError? = null,
    /** Opaque challenge retained only in memory across phone/code/2FA. */
    val loginChallenge: LoginChallenge? = null,
    val account: AccountRef? = null,
    val qrChallenge: QrChallenge? = null,
    val qrCountdownSeconds: Int = 120,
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
                addLabLog("engine.initialize -> ${error.javaClass.simpleName}")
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
                addLabLog("self_check -> ${it.javaClass.simpleName}")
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
        val qrChallenge = _auth.value.qrChallenge
        _auth.value = AuthUi(phone = _auth.value.phone)
        if (qrChallenge != null) {
            viewModelScope.launch { gateway.cancelQrLogin(qrChallenge) }
        }
    }

    fun sendLoginCode() {
        val current = _auth.value
        viewModelScope.launch {
            _auth.value = current.copy(busy = true, error = null)
            val environment = when (prefsUi.value.environment) {
                Environment.TEST -> AuthEnvironment.TEST
                Environment.PRODUCTION -> AuthEnvironment.PRODUCTION
            }
            gateway.startPhoneLogin(PhoneInput(current.phone, environment)).fold(
                onSuccess = { challenge ->
                    _auth.value = _auth.value.copy(
                        step = AuthStep.CODE,
                        busy = false,
                        loginChallenge = challenge,
                        error = null,
                    )
                    addLabLog("auth.start_phone_login -> challenge_created")
                },
                onFailure = { error ->
                    _auth.value = _auth.value.copy(busy = false, error = error)
                    addLabLog("auth.start_phone_login -> ${error.javaClass.simpleName}")
                },
            )
        }
    }

    fun verifyLoginCode(code: String) {
        val challenge = _auth.value.loginChallenge
        if (challenge == null) {
            _auth.value = _auth.value.copy(error = UiError.InvalidState())
            return
        }
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            val input = CodeInput(code)
            try {
                gateway.verifyLoginCode(challenge, input).fold(
                    onSuccess = { result ->
                        when (result) {
                            LoginResult.PasswordRequired -> _auth.value = _auth.value.copy(
                                step = AuthStep.PASSWORD,
                                busy = false,
                                error = null,
                            )
                            is LoginResult.Authenticated -> _auth.value = _auth.value.copy(
                                step = AuthStep.DONE,
                                busy = false,
                                loginChallenge = null,
                                account = result.account,
                                error = null,
                            )
                        }
                    },
                    onFailure = { error ->
                        _auth.value = _auth.value.copy(busy = false, error = error)
                    },
                )
            } finally {
                input.clear()
            }
        }
    }

    fun resendLoginCode() {
        val challenge = _auth.value.loginChallenge
        if (challenge == null) {
            _auth.value = _auth.value.copy(error = UiError.InvalidState())
            return
        }
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            gateway.resendLoginCode(challenge).fold(
                onSuccess = {
                    _auth.value = _auth.value.copy(busy = false, error = null)
                    addLabLog("auth.resend_login_code -> requested")
                },
                onFailure = { error ->
                    _auth.value = _auth.value.copy(busy = false, error = error)
                },
            )
        }
    }

    fun submitPassword(password: String) {
        val challenge = _auth.value.loginChallenge
        if (challenge == null) {
            _auth.value = _auth.value.copy(error = UiError.InvalidState())
            return
        }
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            val input = SecretInput(password)
            try {
                gateway.submitLoginPassword(challenge, input).fold(
                    onSuccess = { account ->
                        _auth.value = _auth.value.copy(
                            step = AuthStep.DONE,
                            busy = false,
                            loginChallenge = null,
                            account = account,
                            error = null,
                        )
                    },
                    onFailure = { error ->
                        _auth.value = _auth.value.copy(busy = false, error = error)
                    },
                )
            } finally {
                input.clear()
            }
        }
    }

    fun startQrLogin() {
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            gateway.startQrLogin().fold(
                onSuccess = { showQrChallenge(it) },
                onFailure = { error ->
                    _auth.value = _auth.value.copy(busy = false, error = error)
                },
            )
        }
    }

    fun refreshQrLogin() {
        val challenge = _auth.value.qrChallenge
        if (challenge == null) {
            startQrLogin()
            return
        }
        viewModelScope.launch {
            _auth.value = _auth.value.copy(busy = true, error = null)
            gateway.refreshQrLogin(challenge).fold(
                onSuccess = { showQrChallenge(it) },
                onFailure = { error ->
                    _auth.value = _auth.value.copy(busy = false, error = error)
                },
            )
        }
    }

    fun cancelQrLogin() {
        val challenge = _auth.value.qrChallenge ?: return
        viewModelScope.launch {
            gateway.cancelQrLogin(challenge).fold(
                onSuccess = {
                    _auth.value = _auth.value.copy(qrChallenge = null, qrCountdownSeconds = 0, busy = false)
                },
                onFailure = { error ->
                    _auth.value = _auth.value.copy(busy = false, error = error)
                },
            )
        }
    }

    private fun showQrChallenge(challenge: QrChallenge) {
        val remaining = (challenge.expiresAtUnix - System.currentTimeMillis() / 1_000)
            .coerceIn(0, Int.MAX_VALUE.toLong())
            .toInt()
        _auth.value = _auth.value.copy(
            qrChallenge = challenge,
            qrCountdownSeconds = remaining,
            busy = false,
            error = null,
        )
    }

    fun tickQrCountdown() {
        val current = _auth.value
        if (current.qrChallenge == null) return
        if (current.qrCountdownSeconds > 1) {
            _auth.value = current.copy(qrCountdownSeconds = current.qrCountdownSeconds - 1)
        } else {
            _auth.value = current.copy(qrChallenge = null, qrCountdownSeconds = 0)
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
            _drive.value = gateway.driveSummary().fold(
                onSuccess = { UiState.Populated(it) },
                onFailure = { UiState.Failed(it as UiError) },
            )
        }
    }

    fun loadGallery() {
        viewModelScope.launch {
            _gallery.value = UiState.Loading
            _gallery.value = gateway.galleryItems().fold(
                onSuccess = { if (it.isEmpty()) UiState.Empty else UiState.Populated(it) },
                onFailure = { UiState.Failed(it as UiError) },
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

    fun clearCache() {
        viewModelScope.launch {
            val freed = app.cacheScanner.clearCache()
            _storage.value = _storage.value.copy(lastFreedBytes = freed)
            refreshStorage()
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
