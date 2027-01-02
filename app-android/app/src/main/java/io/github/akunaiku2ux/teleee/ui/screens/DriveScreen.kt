package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Info
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Star
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.style.TextOverflow
import io.github.akunaiku2ux.teleee.core.CatalogItemUi
import io.github.akunaiku2ux.teleee.core.filterCatalogItems
import io.github.akunaiku2ux.teleee.core.CatalogKind
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.ui.components.SectionTitle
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
fun DriveScreen(vm: TeleeeViewModel, onOpenLab: () -> Unit, onOpenItem: (String) -> Unit) {
    val drive by vm.drive.collectAsState()
    val refreshing by vm.refreshing.collectAsState()
    val prefs by vm.prefsUi.collectAsState()
    var showWaveNote by remember { mutableStateOf(false) }
    var driveQuery by rememberSaveable { mutableStateOf("") }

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
            PullToRefreshBox(
                isRefreshing = refreshing && drive is UiState.Populated,
                onRefresh = { vm.loadDrive() },
                modifier = Modifier.fillMaxSize(),
            ) {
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
                    val drive = state.value
                    val summary = drive.summary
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
                        if (drive.items.isNotEmpty()) {
                            Spacer(Modifier.height(8.dp))
                            OutlinedTextField(
                                value = driveQuery,
                                onValueChange = { driveQuery = it },
                                placeholder = { Text(stringResource(R.string.drive_search_hint)) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            SectionTitle(stringResource(R.string.drive_items_title))
                            val filtered = filterCatalogItems(drive.items, driveQuery)
                            if (filtered.isEmpty()) {
                                Text(
                                    stringResource(R.string.drive_no_match),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.padding(vertical = 12.dp),
                                )
                            } else {
                                LazyColumn(
                                    Modifier
                                        .fillMaxWidth()
                                        .weight(1f),
                                ) {
                                    items(filtered, key = { it.id }) { item ->
                                        DriveItemRow(item, onClick = { onOpenItem(item.id) })
                                    }
                                }
                            }
                        }
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadDrive() })
            }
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

/**
 * One catalog item (G1.7, ADR 0149): kind icon, name, and size when
 * the engine reported one ("—" otherwise, e.g. folders). Rows are
 * display-only — opening/downloading items is the G2 surface.
 */
@Composable
private fun DriveItemRow(item: CatalogItemUi, onClick: () -> Unit) {
    Row(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            kindIcon(item.kind),
            contentDescription = null,
            tint = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(end = 12.dp),
        )
        Text(
            item.name,
            style = MaterialTheme.typography.bodyMedium,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Text(
            item.sizeBytes?.let { Formatters.formatBytes(it) } ?: "—",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 12.dp),
        )
    }
}

// NOTE (G1.7): this BOM's material-icons-core is a reduced set —
// Folder/Image/MusicNote/Description do not exist in it (CI-proven).
// Mapping uses only icons already proven in this codebase; the
// glyphs are decorative (contentDescription = null), the name and
// size carry the meaning.
internal fun kindIcon(kind: CatalogKind): ImageVector = when (kind) {
    CatalogKind.FOLDER -> Icons.Filled.Home
    CatalogKind.PHOTO -> Icons.Filled.Person
    CatalogKind.VIDEO -> Icons.Filled.PlayArrow
    CatalogKind.AUDIO -> Icons.Filled.Star
    CatalogKind.DOCUMENT, CatalogKind.FILE, CatalogKind.OTHER -> Icons.Filled.Info
}
