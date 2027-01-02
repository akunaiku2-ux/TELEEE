package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.filled.Share
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import android.content.ClipData
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import io.github.akunaiku2ux.teleee.BuildConfig
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.EngineUiState
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.data.ThemeMode
import io.github.akunaiku2ux.teleee.platform.CacheDirKind
import io.github.akunaiku2ux.teleee.platform.PermissionsHelper
import io.github.akunaiku2ux.teleee.ui.components.SectionTitle
import io.github.akunaiku2ux.teleee.ui.components.engineStateLabel
import io.github.akunaiku2ux.teleee.ui.components.SettingRow
import io.github.akunaiku2ux.teleee.ui.components.StatusPill
import io.github.akunaiku2ux.teleee.ui.components.PillKind
import io.github.akunaiku2ux.teleee.ui.components.errorMessage
import io.github.akunaiku2ux.teleee.ui.navigation.Routes
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel
import kotlinx.coroutines.delay

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun SettingsScreen(vm: TeleeeViewModel, onOpen: (String) -> Unit) {
    var query by remember { mutableStateOf("") }
    data class Entry(val route: String, val titleRes: Int, val subRes: Int, val icon: androidx.compose.ui.graphics.vector.ImageVector)

    val allEntries = listOf(
        Entry(Routes.SETTINGS_APPEARANCE, R.string.settings_appearance, R.string.settings_appearance_sub, Icons.Filled.Star),
        Entry(Routes.SETTINGS_STORAGE, R.string.settings_storage, R.string.settings_storage_sub, Icons.Filled.Home),
        Entry(Routes.SETTINGS_SECURITY, R.string.settings_security, R.string.settings_security_sub, Icons.Filled.Lock),
        Entry(Routes.SETTINGS_ACCOUNTS, R.string.settings_accounts, R.string.settings_accounts_sub, Icons.Filled.Person),
        Entry(Routes.LAB, R.string.settings_lab, R.string.settings_lab_sub, Icons.Filled.PlayArrow),
        Entry(Routes.SETTINGS_PERMISSIONS, R.string.settings_permissions, R.string.settings_permissions_sub, Icons.Filled.Warning),
        Entry(Routes.SETTINGS_DRIVE_SYSTEM, R.string.settings_drive_system, R.string.settings_drive_system_sub, Icons.Filled.Share),
        Entry(Routes.SETTINGS_NOTIFICATIONS, R.string.settings_notifications, R.string.settings_notifications_sub, Icons.Filled.Info),
        Entry(Routes.SETTINGS_ABOUT, R.string.settings_about, R.string.settings_about_sub, Icons.Filled.Info),
    )
    val entries = if (query.isBlank()) {
        allEntries
    } else {
        allEntries.filter { entry ->
            stringResource(entry.titleRes).contains(query, ignoreCase = true) ||
                stringResource(entry.subRes).contains(query, ignoreCase = true)
        }
    }

    Scaffold(
        topBar = { TopAppBar(title = { Text(stringResource(R.string.settings_title)) }) },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 16.dp),
        ) {
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text(stringResource(R.string.settings_search_hint)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            LazyColumn(Modifier.fillMaxSize()) {
                items(entries.size) { index ->
                    val entry = entries[index]
                    SettingRow(
                        icon = entry.icon,
                        title = stringResource(entry.titleRes),
                        subtitle = stringResource(entry.subRes),
                    ) { onOpen(entry.route) }
                    HorizontalDivider()
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun SubScreenScaffold(
    title: String,
    onBack: () -> Unit,
    content: @Composable () -> Unit,
) {
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(title) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.auth_back))
                    }
                },
            )
        },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(20.dp)
                .verticalScroll(rememberScrollState()),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) { content() }
    }
}

@Composable
fun AppearanceScreen(vm: TeleeeViewModel, onBack: () -> Unit) {
    val prefs by vm.prefsUi.collectAsState()
    val context = LocalContext.current
    SubScreenScaffold(title = stringResource(R.string.appearance_title), onBack = onBack) {
        SectionTitle(stringResource(R.string.appearance_theme))
        ThemeModeRadio(ThemeMode.SYSTEM, stringResource(R.string.theme_system), prefs.themeMode) { vm.setThemeMode(it) }
        ThemeModeRadio(ThemeMode.LIGHT, stringResource(R.string.theme_light), prefs.themeMode) { vm.setThemeMode(it) }
        ThemeModeRadio(ThemeMode.DARK, stringResource(R.string.theme_dark), prefs.themeMode) { vm.setThemeMode(it) }
        ThemeModeRadio(ThemeMode.AMOLED, stringResource(R.string.theme_amoled), prefs.themeMode) { vm.setThemeMode(it) }
        Spacer(Modifier.height(8.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.appearance_dynamic_color), style = MaterialTheme.typography.bodyLarge)
                Text(
                    stringResource(R.string.appearance_dynamic_color_sub),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Switch(checked = prefs.dynamicColor, onCheckedChange = { vm.setDynamicColor(it) })
        }
        Spacer(Modifier.height(8.dp))
        SectionTitle(stringResource(R.string.appearance_language_current, LocalConfiguration.current.locales.get(0).displayLanguage))
        TextButton(onClick = { PermissionsHelper.openPerAppLanguageSettings(context) }) {
            Text(stringResource(R.string.appearance_open_language_settings))
        }
    }
}

@Composable
private fun ThemeModeRadio(
    mode: ThemeMode,
    label: String,
    selected: ThemeMode,
    onSelect: (ThemeMode) -> Unit,
) {
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected == mode, onClick = { onSelect(mode) })
        Text(label, style = MaterialTheme.typography.bodyLarge)
    }
}

@Composable
fun StorageScreen(vm: TeleeeViewModel, onBack: () -> Unit) {
    val storage by vm.storage.collectAsState()
    LaunchedEffect(Unit) { vm.refreshStorage() }
    SubScreenScaffold(title = stringResource(R.string.storage_title), onBack = onBack) {
        storage.sizes.forEach { dirSize ->
            val labelRes = when (dirSize.kind) {
                CacheDirKind.CACHE -> R.string.storage_cache_dir
                CacheDirKind.FILES -> R.string.storage_files_dir
                CacheDirKind.CODE_CACHE -> R.string.storage_code_cache_dir
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Text(stringResource(labelRes), style = MaterialTheme.typography.bodyLarge)
                Text(
                    Formatters.formatBytes(dirSize.bytes),
                    style = MaterialTheme.typography.bodyLarge,
                )
            }
        }
        if (storage.scanning) {
            Text(stringResource(R.string.common_loading), style = MaterialTheme.typography.bodyMedium)
        }
        storage.lastFreedBytes?.let { freed ->
            Text(
                stringResource(R.string.storage_cleared, Formatters.formatBytes(freed)),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.primary,
            )
        }
        Text(
            stringResource(R.string.storage_pins_note),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { vm.refreshStorage() }) { Text(stringResource(R.string.storage_scan)) }
            Button(onClick = { vm.clearCache() }) { Text(stringResource(R.string.storage_clear_cache)) }
        }
        Spacer(Modifier.height(8.dp))
        SectionTitle(stringResource(R.string.storage_engine_cache_title))
        Text(
            stringResource(R.string.storage_engine_cache_body),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Button(onClick = { vm.clearEngineCache() }) {
            Text(stringResource(R.string.storage_engine_cache_clear))
        }
        storage.engineCacheError?.let { engineError ->
            Text(
                errorMessage(engineError),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.error,
            )
        }
        Spacer(Modifier.height(8.dp))
        SectionTitle(stringResource(R.string.storage_quota_label))
        QuotaChips(vm)
    }
}

@Composable
private fun QuotaChips(vm: TeleeeViewModel) {
    val prefs by vm.prefsUi.collectAsState()
    val options = listOf(
        256 to R.string.quota_256,
        512 to R.string.quota_512,
        1024 to R.string.quota_1g,
        2048 to R.string.quota_2g,
        4096 to R.string.quota_4g,
        8192 to R.string.quota_8g,
        -1 to R.string.quota_unbounded,
    )
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        options.chunked(3).forEach { rowOptions ->
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                rowOptions.forEach { (mb, labelRes) ->
                    FilterChip(
                        selected = prefs.cacheQuotaMb == mb,
                        onClick = { vm.setCacheQuotaMb(mb) },
                        label = { Text(stringResource(labelRes)) },
                    )
                }
            }
        }
    }
}

@Composable
fun SecurityScreen(vm: TeleeeViewModel, onBack: () -> Unit) {
    val prefs by vm.prefsUi.collectAsState()
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    var exported by remember { mutableStateOf(false) }
    SubScreenScaffold(title = stringResource(R.string.security_title), onBack = onBack) {
        ToggleRow(
            title = stringResource(R.string.security_flag_secure),
            subtitle = stringResource(R.string.security_flag_secure_sub),
            checked = prefs.flagSecure,
            onCheckedChange = { vm.setFlagSecure(it) },
        )
        ToggleRow(
            title = stringResource(R.string.security_read_only),
            subtitle = stringResource(R.string.security_read_only_sub),
            checked = prefs.readOnly,
            onCheckedChange = { vm.setReadOnly(it) },
        )
        ToggleRow(
            title = stringResource(R.string.security_auto_clear),
            subtitle = stringResource(R.string.security_auto_clear_sub),
            checked = prefs.autoClearOnSwitch,
            onCheckedChange = { vm.setAutoClear(it) },
        )
        Button(
            onClick = {
                scope.launch {
                    clipboard.setClipEntry(ClipEntry(ClipData.newPlainText("TELEEE", vm.buildRedactedConfig())))
                    exported = true
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text(stringResource(R.string.security_export_config)) }
        if (exported) {
            Text(
                stringResource(R.string.security_exported),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.primary,
            )
        }
    }
}

@Composable
private fun ToggleRow(
    title: String,
    subtitle: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, style = MaterialTheme.typography.bodyLarge)
            Text(
                subtitle,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@Composable
fun AccountsScreen(vm: TeleeeViewModel, onBack: () -> Unit, onAddAccount: () -> Unit) {
    val prefs by vm.prefsUi.collectAsState()
    val snapshot by vm.snapshot.collectAsState()
    val switchMessage by vm.switchMessage.collectAsState()
    var showLabelDialog by remember { mutableStateOf(false) }
    var labelDraft by remember { mutableStateOf("") }

    LaunchedEffect(switchMessage) {
        if (switchMessage != null) {
            delay(4_000)
            vm.consumeSwitchMessage()
        }
    }

    SubScreenScaffold(title = stringResource(R.string.accounts_title), onBack = onBack) {
        SectionTitle(stringResource(R.string.accounts_current))
        Row(
            Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(Icons.Filled.Person, contentDescription = null)
            Column(Modifier.weight(1f)) {
                Text(
                    prefs.accountLabel.ifBlank { stringResource(R.string.accounts_local_label) },
                    style = MaterialTheme.typography.titleMedium,
                )
                Text(
                    stringResource(R.string.about_engine_state, engineStateLabel(snapshot.state)),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            StatusPill(
                label = stringResource(
                    if (prefs.environment.name == "TEST") R.string.status_test_dc else R.string.status_production,
                ),
                kind = PillKind.TEST,
            )
        }
        if (prefs.readOnly) {
            StatusPill(label = stringResource(R.string.status_read_only), kind = PillKind.READ_ONLY)
        }
        switchMessage?.let { message ->
            if (message == TeleeeViewModel.SWITCH_DONE) {
                Text(
                    stringResource(R.string.accounts_switch_done),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.primary,
                )
            } else {
                Text(
                    stringResource(R.string.err_internal, "SWITCH"),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
        Button(onClick = { vm.restartEngineForSwitch() }, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.accounts_switch_restart))
        }
        TextButton(
            onClick = {
                labelDraft = prefs.accountLabel
                showLabelDialog = true
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text(stringResource(R.string.accounts_label_edit)) }
        TextButton(onClick = onAddAccount, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.accounts_add))
        }
        if (snapshot.state == EngineUiState.READY) {
            Text(
                stringResource(R.string.status_ready),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }

    if (showLabelDialog) {
        AlertDialog(
            onDismissRequest = { showLabelDialog = false },
            title = { Text(stringResource(R.string.account_label_title)) },
            text = {
                OutlinedTextField(
                    value = labelDraft,
                    onValueChange = { labelDraft = it },
                    label = { Text(stringResource(R.string.account_label_hint)) },
                    singleLine = true,
                )
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        vm.setAccountLabel(labelDraft)
                        showLabelDialog = false
                    },
                ) { Text(stringResource(R.string.common_save)) }
            },
            dismissButton = {
                TextButton(onClick = { showLabelDialog = false }) {
                    Text(stringResource(R.string.common_cancel))
                }
            },
        )
    }
}

@Composable
fun PermissionsScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    var refreshKey by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { refreshKey++ }

    val notificationsGranted = remember(refreshKey) { PermissionsHelper.notificationsGranted(context) }
    val mediaGranted = remember(refreshKey) { PermissionsHelper.mediaGranted(context) }
    val microphoneGranted = remember(refreshKey) { PermissionsHelper.microphoneGranted(context) }
    val cameraGranted = remember(refreshKey) { PermissionsHelper.cameraGranted(context) }
    val batteryExempt = remember(refreshKey) { PermissionsHelper.batteryOptimizationExempt(context) }

    SubScreenScaffold(title = stringResource(R.string.permissions_title), onBack = onBack) {
        PermissionRow(stringResource(R.string.perm_notifications), notificationsGranted) {
            PermissionsHelper.openNotificationSettings(context)
        }
        PermissionRow(stringResource(R.string.perm_media), mediaGranted) {
            PermissionsHelper.openAppSettings(context)
        }
        PermissionRow(stringResource(R.string.perm_microphone), microphoneGranted) {
            PermissionsHelper.openAppSettings(context)
        }
        PermissionRow(stringResource(R.string.perm_camera), cameraGranted) {
            PermissionsHelper.openAppSettings(context)
        }
        PermissionRow(stringResource(R.string.perm_battery), batteryExempt) {
            PermissionsHelper.openBatterySettings(context)
        }
        Text(
            stringResource(R.string.perm_note),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun PermissionRow(label: String, granted: Boolean, onOpenSettings: () -> Unit) {
    Row(
        Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Column(Modifier.weight(1f)) {
            Text(label, style = MaterialTheme.typography.bodyLarge)
            Text(
                stringResource(if (granted) R.string.perm_granted else R.string.perm_denied),
                style = MaterialTheme.typography.bodySmall,
                color = if (granted) {
                    MaterialTheme.colorScheme.primary
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
            )
        }
        TextButton(onClick = onOpenSettings) { Text(stringResource(R.string.perm_open_settings)) }
    }
}

@Composable
fun DriveSystemScreen(onBack: () -> Unit) {
    SubScreenScaffold(title = stringResource(R.string.drive_system_title), onBack = onBack) {
        Text(stringResource(R.string.drive_system_body), style = MaterialTheme.typography.bodyLarge)
        Button(onClick = onBack, modifier = Modifier.fillMaxWidth()) {
            Text(stringResource(R.string.drive_system_understand))
        }
    }
}

@Composable
fun NotificationsScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    SubScreenScaffold(title = stringResource(R.string.notifications_title), onBack = onBack) {
        Text(stringResource(R.string.notifications_body), style = MaterialTheme.typography.bodyLarge)
        Button(
            onClick = { PermissionsHelper.openNotificationSettings(context) },
            modifier = Modifier.fillMaxWidth(),
        ) { Text(stringResource(R.string.notifications_open_settings)) }
    }
}

@Composable
fun AboutScreen(vm: TeleeeViewModel, onBack: () -> Unit) {
    val snapshot by vm.snapshot.collectAsState()
    var showLicenses by remember { mutableStateOf(false) }
    SubScreenScaffold(title = stringResource(R.string.about_title), onBack = onBack) {
        Text(stringResource(R.string.about_version, BuildConfig.VERSION_NAME), style = MaterialTheme.typography.titleMedium)
        Text(stringResource(R.string.about_app_id, BuildConfig.APPLICATION_ID), style = MaterialTheme.typography.bodyMedium)
        Text(
            stringResource(R.string.about_tl_layer, snapshot.version?.tlLayer?.toString() ?: "…"),
            style = MaterialTheme.typography.bodyMedium,
        )
        Text(
            stringResource(R.string.about_engine_state, engineStateLabel(snapshot.state)),
            style = MaterialTheme.typography.bodyMedium,
        )
        Text(stringResource(R.string.about_no_telemetry), style = MaterialTheme.typography.bodyMedium)
        Text(stringResource(R.string.about_unofficial_note), style = MaterialTheme.typography.bodySmall)
        TextButton(onClick = { showLicenses = true }) {
            Text(stringResource(R.string.about_licenses))
        }
    }
    if (showLicenses) {
        AlertDialog(
            onDismissRequest = { showLicenses = false },
            title = { Text(stringResource(R.string.about_licenses)) },
            text = { Text(stringResource(R.string.about_licenses_body)) },
            confirmButton = {
                TextButton(onClick = { showLicenses = false }) {
                    Text(stringResource(R.string.common_close))
                }
            },
        )
    }
}
