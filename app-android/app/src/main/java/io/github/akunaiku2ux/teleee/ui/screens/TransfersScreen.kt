package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.JobUi
import io.github.akunaiku2ux.teleee.core.UiError
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.core.Validators
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.ui.components.errorMessage
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel
import kotlin.math.roundToInt

private enum class TransferFilter { ALL, UPLOADS, DOWNLOADS, HTTP, TORRENTS }

/**
 * Unified transfers (BAB 11). G0 shows the honest empty/error reality of the
 * contract; the Add Download sheet validates locally (loopback/private
 * addresses rejected) before asking the gateway.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TransfersScreen(vm: TeleeeViewModel, onOpenJob: (String) -> Unit) {
    val jobs by vm.jobs.collectAsState()
    val refreshing by vm.refreshing.collectAsState()
    val prefs by vm.prefsUi.collectAsState()
    var filter by rememberSaveable { mutableStateOf(TransferFilter.ALL.name) }
    val activeFilter = runCatching { TransferFilter.valueOf(filter) }.getOrDefault(TransferFilter.ALL)
    var showAddSheet by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { vm.loadJobs() }

    Scaffold(
        topBar = {
            TopAppBar(title = { Text(stringResource(R.string.transfers_title)) })
        },
        floatingActionButton = {
            FloatingActionButton(onClick = { showAddSheet = true }) {
                Icon(Icons.Filled.Add, contentDescription = stringResource(R.string.transfers_add_download))
            }
        },
    ) { padding ->
        PullToRefreshBox(
            isRefreshing = refreshing && jobs is UiState.Populated,
            onRefresh = { vm.loadJobs() },
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
        Column(
            Modifier
                .fillMaxSize()
                .padding(horizontal = 16.dp),
        ) {
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                FilterChip(
                    selected = activeFilter == TransferFilter.ALL,
                    onClick = { filter = TransferFilter.ALL.name },
                    label = { Text(stringResource(R.string.transfers_filter_all)) },
                )
                // Category chips are disabled until the contract carries a
                // job kind/direction (G1.9, ADR 0152) — selecting them
                // today could only pretend to filter.
                FilterChip(
                    enabled = false,
                    selected = activeFilter == TransferFilter.UPLOADS,
                    onClick = { filter = TransferFilter.UPLOADS.name },
                    label = { Text(stringResource(R.string.transfers_filter_uploads)) },
                )
                FilterChip(
                    enabled = false,
                    selected = activeFilter == TransferFilter.DOWNLOADS,
                    onClick = { filter = TransferFilter.DOWNLOADS.name },
                    label = { Text(stringResource(R.string.transfers_filter_downloads)) },
                )
                FilterChip(
                    enabled = false,
                    selected = activeFilter == TransferFilter.HTTP,
                    onClick = { filter = TransferFilter.HTTP.name },
                    label = { Text(stringResource(R.string.transfers_filter_http)) },
                )
                FilterChip(
                    enabled = false,
                    selected = activeFilter == TransferFilter.TORRENTS,
                    onClick = { filter = TransferFilter.TORRENTS.name },
                    label = { Text(stringResource(R.string.transfers_filter_torrents)) },
                )
            }
            Text(
                stringResource(R.string.transfers_filter_caption),
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(bottom = 8.dp),
            )
            when (val state = jobs) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> EmptyState(
                    icon = Icons.AutoMirrored.Filled.List,
                    title = stringResource(R.string.transfers_empty_title),
                    body = stringResource(
                        if (prefs.readOnly) R.string.err_read_only else R.string.transfers_empty_body,
                    ),
                    actionLabel = stringResource(R.string.common_refresh),
                    onAction = { vm.loadJobs() },
                )
                is UiState.Populated -> LazyColumn(Modifier.fillMaxSize()) {
                    items(state.value, key = { it.id }) { job ->
                        JobRow(job, onClick = { onOpenJob(job.id) })
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadJobs() })
            }
        }
        }
    }

    if (showAddSheet) {
        AddDownloadSheet(
            onDismiss = { showAddSheet = false },
            onCheck = { url, onResult -> vm.checkDownloadUrl(url, onResult) },
        )
    }
}

@Composable
private fun JobRow(job: JobUi, onClick: () -> Unit) {
    Column(
        Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        Text(job.title, style = MaterialTheme.typography.titleSmall)
        Text(job.status, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        job.progress?.let { progress ->
            androidx.compose.material3.LinearProgressIndicator(
                progress = { progress.coerceIn(0f, 1f) },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun AddDownloadSheet(
    onDismiss: () -> Unit,
    onCheck: (String, (UiError?) -> Unit) -> Unit,
) {
    var url by rememberSaveable { mutableStateOf("") }
    var resultError by remember { mutableStateOf<UiError?>(null) }
    var checked by remember { mutableStateOf(false) }
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier
                .fillMaxWidth()
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(stringResource(R.string.add_download_title), style = MaterialTheme.typography.titleLarge)
            OutlinedTextField(
                value = url,
                onValueChange = {
                    url = it
                    checked = false
                    resultError = null
                },
                label = { Text(stringResource(R.string.add_download_url_label)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            if (Validators.isLocalOrPrivateHost(url)) {
                Text(
                    stringResource(R.string.add_download_local_note),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
            resultError?.let { error ->
                if (error !is UiError.Permission) {
                    Text(
                        errorMessage(error),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
            }
            Row(horizontalArrangement = Arrangement.End, modifier = Modifier.fillMaxWidth()) {
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.common_cancel)) }
                Button(
                    onClick = {
                        onCheck(url) { error ->
                            resultError = error
                            checked = error == null
                        }
                    },
                    enabled = url.isNotBlank() && !Validators.isLocalOrPrivateHost(url),
                ) { Text(stringResource(R.string.add_download_check)) }
            }
            if (checked) {
                Text(
                    stringResource(R.string.transfers_empty_body),
                    style = MaterialTheme.typography.bodySmall,
                )
            }
        }
    }
}

/**
 * Resolves one job by id for the transfer detail screen (G1.9,
 * ADR 0152): first exact match wins; null when the engine's current
 * jobs list does not carry the id.
 */
internal fun findJobById(jobs: List<JobUi>, id: String): JobUi? =
    jobs.firstOrNull { it.id == id }

/** Display percent for a 0..1 progress fraction (clamped). */
internal fun percentOf(progress: Float): Int =
    (progress.coerceIn(0f, 1f) * 100).roundToInt()
