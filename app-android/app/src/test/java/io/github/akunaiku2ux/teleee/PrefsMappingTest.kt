package io.github.akunaiku2ux.teleee

import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.preferencesOf
import io.github.akunaiku2ux.teleee.data.Environment
import io.github.akunaiku2ux.teleee.data.PrefsKeys
import io.github.akunaiku2ux.teleee.data.PrefsUi
import io.github.akunaiku2ux.teleee.data.ThemeMode
import io.github.akunaiku2ux.teleee.data.toPrefsUi
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * G4.16: pins the DataStore -> [PrefsUi] mapping extracted in ADR 0139
 * (defaults single-sourced from `PrefsUi()`), including the
 * empty-store == fresh-install invariant and unknown-enum fallbacks.
 */
class PrefsMappingTest {

    @Test
    fun emptyPreferencesYieldFreshDefaults() {
        assertEquals(PrefsUi(), emptyPreferences().toPrefsUi())
    }

    @Test
    fun fullyPopulatedPreferencesMapEveryField() {
        val prefs = preferencesOf(
            PrefsKeys.themeMode to "AMOLED",
            PrefsKeys.dynamicColor to false,
            PrefsKeys.environment to "PRODUCTION",
            PrefsKeys.readOnly to true,
            PrefsKeys.flagSecure to false,
            PrefsKeys.autoClear to false,
            PrefsKeys.cacheQuotaMb to 1024,
            PrefsKeys.onboardingDone to true,
            PrefsKeys.apiId to "12345",
            PrefsKeys.accountLabel to "main",
        )
        assertEquals(
            PrefsUi(
                themeMode = ThemeMode.AMOLED,
                dynamicColor = false,
                environment = Environment.PRODUCTION,
                readOnly = true,
                flagSecure = false,
                autoClearOnSwitch = false,
                cacheQuotaMb = 1024,
                onboardingDone = true,
                apiId = "12345",
                accountLabel = "main",
            ),
            prefs.toPrefsUi(),
        )
    }

    @Test
    fun unknownEnumNamesFallBackToDefaults() {
        val prefs = preferencesOf(
            PrefsKeys.themeMode to "BOGUS",
            PrefsKeys.environment to "MOON",
            PrefsKeys.cacheQuotaMb to 7,
        )
        val mapped = prefs.toPrefsUi()
        assertEquals(ThemeMode.SYSTEM, mapped.themeMode)
        assertEquals(Environment.TEST, mapped.environment)
        // Non-enum fields still map normally alongside the fallbacks.
        assertEquals(7, mapped.cacheQuotaMb)
    }

    @Test
    fun partialPreferencesKeepOtherDefaults() {
        val mapped = preferencesOf(PrefsKeys.apiId to "99999").toPrefsUi()
        assertEquals(PrefsUi(apiId = "99999"), mapped)
    }
}
