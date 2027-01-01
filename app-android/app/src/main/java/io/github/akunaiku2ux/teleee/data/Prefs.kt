package io.github.akunaiku2ux.teleee.data

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.MutablePreferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.intPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import java.io.IOException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.flow.map

enum class ThemeMode { SYSTEM, LIGHT, DARK, AMOLED }

enum class Environment { TEST, PRODUCTION }

/**
 * Non-secret UI preferences only. API hash, codes, passwords, bot tokens and
 * keys NEVER enter DataStore (UI-HC-10); the master key is Keystore-wrapped
 * in filesDir instead (see platform/KeystoreManager).
 */
data class PrefsUi(
    val themeMode: ThemeMode = ThemeMode.SYSTEM,
    val dynamicColor: Boolean = true,
    val environment: Environment = Environment.TEST,
    val readOnly: Boolean = false,
    val flagSecure: Boolean = true,
    val autoClearOnSwitch: Boolean = true,
    val cacheQuotaMb: Int = 512,
    val onboardingDone: Boolean = false,
    val apiId: String = "",
    val accountLabel: String = "",
)

private val Context.prefsDataStore: DataStore<Preferences> by preferencesDataStore(name = "teleee_prefs")

internal object PrefsKeys {
    val themeMode = stringPreferencesKey("theme_mode")
    val dynamicColor = booleanPreferencesKey("dynamic_color")
    val environment = stringPreferencesKey("environment")
    val readOnly = booleanPreferencesKey("read_only")
    val flagSecure = booleanPreferencesKey("flag_secure")
    val autoClear = booleanPreferencesKey("auto_clear_on_switch")
    val cacheQuotaMb = intPreferencesKey("cache_quota_mb")
    val onboardingDone = booleanPreferencesKey("onboarding_done")
    val apiId = stringPreferencesKey("api_id")
    val accountLabel = stringPreferencesKey("account_label")
}

/**
 * Maps stored preferences to [PrefsUi]. Defaults are single-sourced from
 * a fresh [PrefsUi] instance (G4.16, ADR 0139): previously every default
 * was written twice (data class + this mapping) and could drift silently.
 * Unknown enum names fall back to the defaults.
 */
internal fun Preferences.toPrefsUi(): PrefsUi {
    val defaults = PrefsUi()
    return PrefsUi(
        themeMode = runCatching {
            ThemeMode.valueOf(this[PrefsPrefsKeys.themeMode] ?: defaults.themeMode.name)
        }.getOrDefault(defaults.themeMode),
        dynamicColor = this[PrefsPrefsKeys.dynamicColor] ?: defaults.dynamicColor,
        environment = runCatching {
            Environment.valueOf(this[PrefsPrefsKeys.environment] ?: defaults.environment.name)
        }.getOrDefault(defaults.environment),
        readOnly = this[PrefsPrefsKeys.readOnly] ?: defaults.readOnly,
        flagSecure = this[PrefsPrefsKeys.flagSecure] ?: defaults.flagSecure,
        autoClearOnSwitch = this[PrefsPrefsKeys.autoClear] ?: defaults.autoClearOnSwitch,
        cacheQuotaMb = this[PrefsPrefsKeys.cacheQuotaMb] ?: defaults.cacheQuotaMb,
        onboardingDone = this[PrefsPrefsKeys.onboardingDone] ?: defaults.onboardingDone,
        apiId = this[PrefsPrefsKeys.apiId] ?: defaults.apiId,
        accountLabel = this[PrefsPrefsKeys.accountLabel] ?: defaults.accountLabel,
    )
}

class PrefsRepository(private val context: Context) {
    val flow: Flow<PrefsUi> = context.prefsDataStore.data
        .catch { error ->
            if (error is IOException) {
                emit(androidx.datastore.preferences.core.emptyPreferences())
            } else {
                throw error
            }
        }
        .map { it.toPrefsUi() }

    suspend fun setThemeMode(mode: ThemeMode) = edit { it[PrefsKeys.themeMode] = mode.name }
    suspend fun setDynamicColor(enabled: Boolean) = edit { it[PrefsKeys.dynamicColor] = enabled }
    suspend fun setEnvironment(environment: Environment) = edit { it[PrefsKeys.environment] = environment.name }
    suspend fun setReadOnly(enabled: Boolean) = edit { it[PrefsKeys.readOnly] = enabled }
    suspend fun setFlagSecure(enabled: Boolean) = edit { it[PrefsKeys.flagSecure] = enabled }
    suspend fun setAutoClear(enabled: Boolean) = edit { it[PrefsKeys.autoClear] = enabled }
    suspend fun setCacheQuotaMb(mb: Int) = edit { it[PrefsKeys.cacheQuotaMb] = mb }
    suspend fun setOnboardingDone(done: Boolean) = edit { it[PrefsKeys.onboardingDone] = done }
    suspend fun setApiId(apiId: String) = edit { it[PrefsKeys.apiId] = apiId.trim() }
    suspend fun setAccountLabel(label: String) = edit { it[PrefsKeys.accountLabel] = label.trim() }

    private suspend fun edit(block: (MutablePreferences) -> Unit) {
        context.prefsDataStore.edit(block)
    }
}
