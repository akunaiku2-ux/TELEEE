package io.github.akunaiku2ux.teleee.ui.navigation

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Email
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material.icons.filled.Settings
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import android.content.ClipData
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import androidx.navigation.NavGraph.Companion.findStartDestination
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.TeleeeApplication
import io.github.akunaiku2ux.teleee.ui.GalleryIcon
import io.github.akunaiku2ux.teleee.ui.screens.AboutScreen
import io.github.akunaiku2ux.teleee.ui.screens.AccountsScreen
import io.github.akunaiku2ux.teleee.ui.screens.AppearanceScreen
import io.github.akunaiku2ux.teleee.ui.screens.AuthScreen
import io.github.akunaiku2ux.teleee.ui.screens.ChatDetailScreen
import io.github.akunaiku2ux.teleee.ui.screens.JobDetailScreen
import io.github.akunaiku2ux.teleee.ui.screens.MediaDetailScreen
import io.github.akunaiku2ux.teleee.ui.screens.ChatsScreen
import io.github.akunaiku2ux.teleee.ui.screens.DriveItemDetailScreen
import io.github.akunaiku2ux.teleee.ui.screens.DriveScreen
import io.github.akunaiku2ux.teleee.ui.screens.DriveSystemScreen
import io.github.akunaiku2ux.teleee.ui.screens.GalleryScreen
import io.github.akunaiku2ux.teleee.ui.screens.LabScreen
import io.github.akunaiku2ux.teleee.ui.screens.NotificationsScreen
import io.github.akunaiku2ux.teleee.ui.screens.OnboardingScreen
import io.github.akunaiku2ux.teleee.ui.screens.PermissionsScreen
import io.github.akunaiku2ux.teleee.ui.screens.SecurityScreen
import io.github.akunaiku2ux.teleee.ui.screens.SettingsScreen
import io.github.akunaiku2ux.teleee.ui.screens.StorageScreen
import io.github.akunaiku2ux.teleee.ui.screens.TransfersScreen
import io.github.akunaiku2ux.teleee.ui.theme.TeleeeTheme
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

object Routes {
    const val ONBOARDING = "onboarding"
    const val AUTH = "auth"
    const val AUTH_GHOST = "auth_ghost"
    const val CHATS = "chats"
    const val CHAT_DETAIL = "chat_detail/{dialogId}"
    const val DRIVE = "drive"
    const val DRIVE_ITEM_DETAIL = "drive_item/{itemId}"
    const val GALLERY = "gallery"
    const val MEDIA_DETAIL = "media_detail/{itemId}"
    const val TRANSFERS = "transfers"
    const val JOB_DETAIL = "job_detail/{jobId}"
    const val SETTINGS = "settings"
    const val SETTINGS_APPEARANCE = "settings/appearance"
    const val SETTINGS_STORAGE = "settings/storage"
    const val SETTINGS_SECURITY = "settings/security"
    const val SETTINGS_ACCOUNTS = "settings/accounts"
    const val SETTINGS_PERMISSIONS = "settings/permissions"
    const val SETTINGS_DRIVE_SYSTEM = "settings/drivesystem"
    const val SETTINGS_NOTIFICATIONS = "settings/notifications"
    const val SETTINGS_ABOUT = "settings/about"
    const val LAB = "lab"

    val tabRoots = setOf(CHATS, DRIVE, GALLERY, TRANSFERS, SETTINGS)
}

/**
 * Onboarding gate (G4.19, ADR 0142): onboarding is pushed over the chats
 * start destination until the persisted flag says setup is complete
 * (process-death safe) — but only *from* chats, never hijacking whatever
 * destination the user is currently on.
 */
internal fun shouldRedirectToOnboarding(onboardingDone: Boolean, currentRoute: String?): Boolean =
    !onboardingDone && currentRoute == Routes.CHATS

/**
 * Bottom-bar visibility (G4.19, ADR 0142): shown only on tab roots —
 * hidden on onboarding/auth flows, settings sub-screens, and lab.
 */
internal fun isTabRoute(route: String?): Boolean =
    route != null && route in Routes.tabRoots

/** Encoded detail route for one dialog id (G1.6, ADR 0148). */
internal fun chatDetailRoute(dialogId: String): String =
    "chat_detail/" + android.net.Uri.encode(dialogId)

/** Encoded detail route for one job id (G1.9, ADR 0152). */
internal fun jobDetailRoute(jobId: String): String =
    "job_detail/" + android.net.Uri.encode(jobId)

/** Encoded detail route for one gallery item id (G1.10, ADR 0153). */
internal fun mediaDetailRoute(itemId: String): String =
    "media_detail/" + android.net.Uri.encode(itemId)

/** Encoded detail route for one Drive catalog item id (G1.11, ADR 0154). */
internal fun driveItemRoute(itemId: String): String =
    "drive_item/" + android.net.Uri.encode(itemId)

@Composable
fun TeleeeRoot(vm: TeleeeViewModel) {
    val prefsUi by vm.prefsUi.collectAsState()
    val navController = rememberNavController()
    val backStackEntry by navController.currentBackStackEntryAsState()
    val currentRoute = backStackEntry?.destination?.route

    TeleeeTheme(themeMode = prefsUi.themeMode, dynamicColor = prefsUi.dynamicColor) {
        LaunchedEffect(prefsUi.onboardingDone) {
            if (shouldRedirectToOnboarding(prefsUi.onboardingDone, currentRoute)) {
                navController.navigate(Routes.ONBOARDING) { launchSingleTop = true }
            }
        }

        Scaffold(
            bottomBar = {
                if (isTabRoute(currentRoute)) {
                    NavigationBar {
                        val tabs = listOf(
                            Triple(Routes.CHATS, R.string.tab_chats, Icons.Filled.Email),
                            Triple(Routes.DRIVE, R.string.tab_drive, Icons.Filled.Home),
                            Triple(Routes.TRANSFERS, R.string.tab_transfers, Icons.AutoMirrored.Filled.List),
                            Triple(Routes.SETTINGS, R.string.tab_settings, Icons.Filled.Settings),
                        )
                        tabs.forEach { (route, labelRes, icon) ->
                            NavigationBarItem(
                                selected = currentRoute == route,
                                onClick = {
                                    navController.navigate(route) {
                                        popUpTo(navController.graph.findStartDestination().id) {
                                            saveState = true
                                        }
                                        restoreState = true
                                        launchSingleTop = true
                                    }
                                },
                                icon = { Icon(icon, contentDescription = stringResource(labelRes)) },
                                label = { Text(stringResource(labelRes)) },
                            )
                        }
                        NavigationBarItem(
                            selected = currentRoute == Routes.GALLERY,
                            onClick = {
                                navController.navigate(Routes.GALLERY) {
                                    popUpTo(navController.graph.findStartDestination().id) {
                                        saveState = true
                                    }
                                    restoreState = true
                                    launchSingleTop = true
                                }
                            },
                            icon = { Icon(GalleryIcon, contentDescription = stringResource(R.string.tab_gallery)) },
                            label = { Text(stringResource(R.string.tab_gallery)) },
                        )
                    }
                }
            },
        ) { padding ->
            NavHost(
                navController = navController,
                startDestination = Routes.CHATS,
                modifier = Modifier
                    .fillMaxSize()
                    .padding(padding),
            ) {
                composable(Routes.ONBOARDING) {
                    OnboardingScreen(
                        vm = vm,
                        onHaveAccount = { navController.navigate(Routes.AUTH) },
                        onCompleted = { navController.popBackStack() },
                    )
                }
                composable(Routes.AUTH) {
                    AuthScreen(
                        vm = vm,
                        ghostMode = false,
                        onBack = { navController.popBackStack() },
                        onDone = {
                            navController.popBackStack(Routes.CHATS, false)
                        },
                    )
                }
                composable(Routes.AUTH_GHOST) {
                    AuthScreen(
                        vm = vm,
                        ghostMode = true,
                        onBack = { navController.popBackStack() },
                        onDone = {
                            navController.popBackStack(Routes.CHATS, false)
                        },
                    )
                }
                composable(Routes.CHATS) {
                    ChatsScreen(
                        vm = vm,
                        onNewMessage = { navController.navigate(Routes.AUTH) },
                        onNewGhost = { navController.navigate(Routes.AUTH_GHOST) },
                        onOpenDialog = { id -> navController.navigate(chatDetailRoute(id)) },
                    )
                }
                composable(Routes.CHAT_DETAIL) { entry ->
                    ChatDetailScreen(
                        vm = vm,
                        dialogId = entry.arguments?.getString("dialogId") ?: "",
                        onBack = { navController.popBackStack() },
                    )
                }
                composable(Routes.DRIVE) {
                    DriveScreen(
                        vm = vm,
                        onOpenLab = { navController.navigate(Routes.LAB) },
                        onOpenItem = { id -> navController.navigate(driveItemRoute(id)) },
                    )
                }
                composable(Routes.DRIVE_ITEM_DETAIL) { entry ->
                    DriveItemDetailScreen(
                        vm = vm,
                        itemId = entry.arguments?.getString("itemId") ?: "",
                        onBack = { navController.popBackStack() },
                    )
                }
                composable(Routes.GALLERY) {
                    GalleryScreen(
                        vm = vm,
                        onOpenMedia = { id -> navController.navigate(mediaDetailRoute(id)) },
                    )
                }
                composable(Routes.MEDIA_DETAIL) { entry ->
                    MediaDetailScreen(
                        vm = vm,
                        itemId = entry.arguments?.getString("itemId") ?: "",
                        onBack = { navController.popBackStack() },
                    )
                }
                composable(Routes.TRANSFERS) {
                    TransfersScreen(
                        vm = vm,
                        onOpenJob = { id -> navController.navigate(jobDetailRoute(id)) },
                    )
                }
                composable(Routes.JOB_DETAIL) { entry ->
                    JobDetailScreen(
                        vm = vm,
                        jobId = entry.arguments?.getString("jobId") ?: "",
                        onBack = { navController.popBackStack() },
                    )
                }
                composable(Routes.SETTINGS) {
                    SettingsScreen(
                        vm = vm,
                        onOpen = { route -> navController.navigate(route) },
                    )
                }
                composable(Routes.SETTINGS_APPEARANCE) {
                    AppearanceScreen(onBack = { navController.popBackStack() }, vm = vm)
                }
                composable(Routes.SETTINGS_STORAGE) {
                    StorageScreen(onBack = { navController.popBackStack() }, vm = vm)
                }
                composable(Routes.SETTINGS_SECURITY) {
                    SecurityScreen(onBack = { navController.popBackStack() }, vm = vm)
                }
                composable(Routes.SETTINGS_ACCOUNTS) {
                    AccountsScreen(
                        onBack = { navController.popBackStack() },
                        vm = vm,
                        onAddAccount = { navController.navigate(Routes.AUTH) },
                    )
                }
                composable(Routes.SETTINGS_PERMISSIONS) {
                    PermissionsScreen(onBack = { navController.popBackStack() })
                }
                composable(Routes.SETTINGS_DRIVE_SYSTEM) {
                    DriveSystemScreen(onBack = { navController.popBackStack() })
                }
                composable(Routes.SETTINGS_NOTIFICATIONS) {
                    NotificationsScreen(onBack = { navController.popBackStack() })
                }
                composable(Routes.SETTINGS_ABOUT) {
                    AboutScreen(onBack = { navController.popBackStack() }, vm = vm)
                }
                composable(Routes.LAB) {
                    LabScreen(onBack = { navController.popBackStack() }, vm = vm)
                }
            }
        }

        SharedTextDialog()
    }
}

@Composable
private fun SharedTextDialog() {
    val context = androidx.compose.ui.platform.LocalContext.current
    val app = context.applicationContext as TeleeeApplication
    val pending by app.pendingSharedText.collectAsState()
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    val text = pending
    if (text != null) {
        AlertDialog(
            onDismissRequest = { app.consumeSharedText() },
            title = { Text(stringResource(R.string.intent_shared_title)) },
            text = { Text(stringResource(R.string.intent_shared_body, text)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        scope.launch {
                            clipboard.setClipEntry(ClipEntry(ClipData.newPlainText("TELEEE", text)))
                            app.consumeSharedText()
                        }
                    },
                ) { Text(stringResource(R.string.common_copy)) }
            },
            dismissButton = {
                TextButton(onClick = { app.consumeSharedText() }) {
                    Text(stringResource(R.string.common_close))
                }
            },
        )
    }
}
