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

class PrefsRepository(private val context: Context) {
    private object Keys {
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

    val flow: Flow<PrefsUi> = context.prefsDataStore.data
        .catch { error ->
            if (error is IOException) {
                emit(androidx.datastore.preferences.core.emptyPreferences())
            } else {
                throw error
            }
        }
        .map { prefs ->
            PrefsUi(
                themeMode = runCatching {
                    ThemeMode.valueOf(prefs[Keys.themeMode] ?: ThemeMode.SYSTEM.name)
                }.getOrDefault(ThemeMode.SYSTEM),
                dynamicColor = prefs[Keys.dynamicColor] ?: true,
                environment = runCatching {
                    Environment.valueOf(prefs[Keys.environment] ?: Environment.TEST.name)
                }.getOrDefault(Environment.TEST),
                readOnly = prefs[Keys.readOnly] ?: false,
                flagSecure = prefs[Keys.flagSecure] ?: true,
                autoClearOnSwitch = prefs[Keys.autoClear] ?: true,
                cacheQuotaMb = prefs[Keys.cacheQuotaMb] ?: 512,
                onboardingDone = prefs[Keys.onboardingDone] ?: false,
                apiId = prefs[Keys.apiId] ?: "",
                accountLabel = prefs[Keys.accountLabel] ?: "",
            )
        }

    suspend fun setThemeMode(mode: ThemeMode) = edit { it[Keys.themeMode] = mode.name }
    suspend fun setDynamicColor(enabled: Boolean) = edit { it[Keys.dynamicColor] = enabled }
    suspend fun setEnvironment(environment: Environment) = edit { it[Keys.environment] = environment.name }
    suspend fun setReadOnly(enabled: Boolean) = edit { it[Keys.readOnly] = enabled }
    suspend fun setFlagSecure(enabled: Boolean) = edit { it[Keys.flagSecure] = enabled }
    suspend fun setAutoClear(enabled: Boolean) = edit { it[Keys.autoClear] = enabled }
    suspend fun setCacheQuotaMb(mb: Int) = edit { it[Keys.cacheQuotaMb] = mb }
    suspend fun setOnboardingDone(done: Boolean) = edit { it[Keys.onboardingDone] = done }
    suspend fun setApiId(apiId: String) = edit { it[Keys.apiId] = apiId.trim() }
    suspend fun setAccountLabel(label: String) = edit { it[Keys.accountLabel] = label.trim() }

    private suspend fun edit(block: (MutablePreferences) -> Unit) {
        context.prefsDataStore.edit(block)
    }
}
