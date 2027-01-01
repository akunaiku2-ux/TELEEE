package io.github.akunaiku2ux.teleee

import io.github.akunaiku2ux.teleee.ui.navigation.Routes
import io.github.akunaiku2ux.teleee.ui.navigation.isTabRoute
import io.github.akunaiku2ux.teleee.ui.navigation.shouldRedirectToOnboarding
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * G4.19: pins the navigation decisions extracted from `TeleeeRoot`
 * (ADR 0142) — the onboarding gate fires only from the chats start
 * destination while setup is incomplete, and the bottom bar shows
 * only on tab roots.
 */
class NavigationDecisionsTest {

    @Test
    fun redirectOnlyWhenSetupIncompleteAndOnChats() {
        assertTrue(shouldRedirectToOnboarding(onboardingDone = false, currentRoute = Routes.CHATS))
        assertFalse(shouldRedirectToOnboarding(onboardingDone = true, currentRoute = Routes.CHATS))
    }

    @Test
    fun redirectNeverHijacksOtherDestinations() {
        // Even with setup incomplete, being anywhere else (already on
        // onboarding, mid-auth, in settings/lab, or route unknown yet)
        // must not trigger a navigation.
        for (route in listOf(
            Routes.ONBOARDING, Routes.AUTH, Routes.AUTH_GHOST, Routes.DRIVE,
            Routes.GALLERY, Routes.TRANSFERS, Routes.SETTINGS, Routes.LAB, null,
        )) {
            assertFalse("route=$route", shouldRedirectToOnboarding(false, route))
        }
    }

    @Test
    fun bottomBarShowsExactlyOnTabRoots() {
        for (route in Routes.tabRoots) {
            assertTrue("route=$route", isTabRoute(route))
        }
        assertEqualsTabRootsShape()
    }

    private fun assertEqualsTabRootsShape() {
        // Pin the tab set itself: five roots, and sub-routes/flows hide the bar.
        org.junit.Assert.assertEquals(
            setOf(Routes.CHATS, Routes.DRIVE, Routes.GALLERY, Routes.TRANSFERS, Routes.SETTINGS),
            Routes.tabRoots,
        )
        for (route in listOf(
            Routes.ONBOARDING, Routes.AUTH, Routes.AUTH_GHOST, Routes.LAB,
            Routes.SETTINGS_APPEARANCE, Routes.SETTINGS_STORAGE, Routes.SETTINGS_ABOUT, null,
        )) {
            assertFalse("route=$route", isTabRoute(route))
        }
    }
}
