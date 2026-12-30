package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Home
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.ui.components.StatusPill
import io.github.akunaiku2ux.teleee.ui.components.PillKind
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

/**
 * Drive home (BAB 10.1) in the G0 build: honest catalog availability from
 * the gateway, read-only pill, and a FAB that explains the G2 boundary
 * instead of pretending to upload.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DriveScreen(vm: TeleeeViewModel, onOpenLab: () -> Unit) {
    val drive by vm.drive.collectAsState()
    val prefs by vm.prefsUi.collectAsState()
    var showWaveNote by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { vm.loadDrive() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(R.string.drive_title))
                        if (prefs.readOnly) {
                            StatusPill(label = stringResource(R.string.status_read_only), kind = PillKind.READ_ONLY)
                        }
                    }
                },
            )
        },
        floatingActionButton = {
            FloatingActionButton(onClick = { showWaveNote = true }) {
                Icon(Icons.Filled.Add, contentDescription = stringResource(R.string.drive_fab_label))
            }
        },
    ) { padding ->
        BoxContent(modifier = Modifier.padding(padding)) {
            when (val state = drive) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> EmptyState(
                    icon = Icons.Filled.Home,
                    title = stringResource(R.string.drive_empty_title),
                    body = stringResource(R.string.drive_empty_body),
                    actionLabel = stringResource(R.string.common_refresh),
                    onAction = { vm.loadDrive() },
                )
                is UiState.Populated -> {
                    val summary = state.value
                    Column(
                        Modifier
                            .fillMaxSize()
                            .padding(20.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            pluralStringResource(R.plurals.files_count, summary.fileCount, summary.fileCount),
                            style = MaterialTheme.typography.titleMedium,
                        )
                        Text(
                            Formatters.formatBytes(summary.totalBytes),
                            style = MaterialTheme.typography.bodyLarge,
                        )
                        if (summary.truncated) {
                            Text(
                                stringResource(R.string.drive_summary_truncated, summary.itemsScanned),
                                style = MaterialTheme.typography.bodyMedium,
                            )
                        }
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadDrive() })
            }
        }
    }

    if (showWaveNote) {
        AlertDialog(
            onDismissRequest = { showWaveNote = false },
            title = { Text(stringResource(R.string.drive_wave_note_title)) },
            text = { Text(stringResource(R.string.drive_wave_note_body)) },
            confirmButton = {
                TextButton(
                    onClick = {
                        showWaveNote = false
                        onOpenLab()
                    },
                ) { Text(stringResource(R.string.drive_open_lab)) }
            },
            dismissButton = {
                TextButton(onClick = { showWaveNote = false }) {
                    Text(stringResource(R.string.common_close))
                }
            },
        )
    }
}

@Composable
private fun BoxContent(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    androidx.compose.foundation.layout.Box(modifier.fillMaxSize()) { content() }
}
