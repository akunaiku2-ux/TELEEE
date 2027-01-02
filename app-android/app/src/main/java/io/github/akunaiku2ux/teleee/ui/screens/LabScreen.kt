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
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import android.content.ClipData
import androidx.compose.ui.platform.ClipEntry
import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.ui.platform.LocalClipboard
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.ui.components.SectionTitle
import io.github.akunaiku2ux.teleee.ui.components.StatusPill
import io.github.akunaiku2ux.teleee.ui.components.PillKind
import io.github.akunaiku2ux.teleee.ui.components.connectionSubstateLabel
import io.github.akunaiku2ux.teleee.ui.components.engineStateLabel
import io.github.akunaiku2ux.teleee.ui.components.errorMessage
import io.github.akunaiku2ux.teleee.ui.theme.LocalSemanticColors
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel
import java.text.DateFormat
import java.util.Date

/**
 * Protocol Lab (BAB 8.4): TEST DC is always badged, self-check results are
 * real engine answers, and unavailable live tests say so instead of PASS.
 * The activity list contains only redacted technical identifiers.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun LabScreen(vm: TeleeeViewModel, onBack: () -> Unit) {
    val snapshot by vm.snapshot.collectAsState()
    val prefs by vm.prefsUi.collectAsState()
    val log by vm.labLog.collectAsState()
    val clipboard = LocalClipboard.current
    val scope = rememberCoroutineScope()
    val semantics = LocalSemanticColors.current
    LaunchedEffect(Unit) { vm.refreshConnectionStatus() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.lab_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = stringResource(R.string.auth_back))
                    }
                },
            )
        },
    ) { padding ->
        LazyColumn(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 20.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            item {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    StatusPill(
                        label = stringResource(
                            if (prefs.environment.name == "TEST") {
                                R.string.status_test_dc
                            } else {
                                R.string.status_production
                            },
                        ),
                        kind = PillKind.TEST,
                    )
                    if (prefs.readOnly) {
                        StatusPill(label = stringResource(R.string.status_read_only), kind = PillKind.READ_ONLY)
                    }
                }
            }
            item {
                val version = snapshot.version
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(
                        stringResource(R.string.lab_engine_version, version?.coreVersion ?: "…"),
                        style = MaterialTheme.typography.titleMedium,
                    )
                    Text(
                        stringResource(R.string.lab_tl_layer, version?.tlLayer?.toString() ?: "…"),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Text(
                        stringResource(
                            R.string.lab_engine_state,
                            engineStateLabel(snapshot.state),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Text(
                        stringResource(
                            R.string.lab_connection_substate,
                            connectionSubstateLabel(snapshot.connectionSubstate),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Text(
                        stringResource(
                            R.string.lab_dc_id,
                            snapshot.dcId?.toString() ?: stringResource(R.string.lab_unavailable),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    Text(
                        stringResource(
                            R.string.lab_clock_skew,
                            snapshot.clockSkewMs?.let { "$it ms" }
                                ?: stringResource(R.string.lab_unavailable),
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
            snapshot.lastError?.let { error ->
                item {
                    Text(
                        errorMessage(error),
                        color = semantics.danger,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
            item { SectionTitle(stringResource(R.string.lab_self_check_title)) }
            item {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    LabResultRow(
                        label = stringResource(R.string.lab_row_storage),
                        value = snapshot.selfCheck?.storage,
                    )
                    LabResultRow(
                        label = stringResource(R.string.lab_row_pqc),
                        value = snapshot.selfCheck?.pqc,
                    )
                    LabResultRow(
                        label = stringResource(R.string.lab_row_tls),
                        value = snapshot.selfCheck?.tls,
                    )
                }
            }
            item {
                Button(onClick = { vm.runSelfCheck() }, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.lab_run_self_check))
                }
            }
            item {
                Button(onClick = { vm.probeG1Surface() }, modifier = Modifier.fillMaxWidth()) {
                    Text(stringResource(R.string.lab_probe_g1_surface))
                }
            }
            item {
                Button(
                    onClick = {
                        scope.launch {
                            clipboard.setClipEntry(ClipEntry(ClipData.newPlainText("TELEEE", vm.buildLabReport())))
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text(stringResource(R.string.lab_copy_report)) }
            }
            item { SectionTitle(stringResource(R.string.lab_wave_row_title)) }
            item {
                Text(
                    stringResource(R.string.lab_wave_row_body),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            item { SectionTitle(stringResource(R.string.lab_master_key_title)) }
            item {
                Text(
                    stringResource(
                        if (snapshot.masterKeyReady) {
                            R.string.lab_master_key_ok
                        } else {
                            R.string.lab_master_key_missing
                        },
                    ),
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
            item {
                Row(
                    Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    SectionTitle(stringResource(R.string.lab_inspector_title))
                    TextButton(onClick = { vm.clearLabLog() }) {
                        Text(stringResource(R.string.lab_clear_log))
                    }
                }
            }
            if (log.isEmpty()) {
                item {
                    Text(
                        stringResource(R.string.lab_empty_log),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            } else {
                items(log, key = { it.epochMillis.toString() + it.text }) { entry ->
                    val time = remember(entry.epochMillis) {
                        DateFormat.getTimeInstance(DateFormat.MEDIUM).format(Date(entry.epochMillis))
                    }
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            time,
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(entry.text, style = MaterialTheme.typography.bodySmall)
                    }
                }
            }
            item { Spacer(Modifier.height(24.dp)) }
        }
    }
}


@Composable
private fun LabResultRow(label: String, value: Boolean?) {
    val semantics = LocalSemanticColors.current
    Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, style = MaterialTheme.typography.bodyLarge)
        Row(verticalAlignment = Alignment.CenterVertically) {
            when (value) {
                true -> {
                    Icon(Icons.Filled.Check, contentDescription = null, tint = semantics.pqc)
                    Text(
                        stringResource(R.string.lab_pass),
                        color = semantics.pqc,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
                false -> {
                    Icon(Icons.Filled.Close, contentDescription = null, tint = semantics.danger)
                    Text(
                        stringResource(R.string.lab_fail),
                        color = semantics.danger,
                        style = MaterialTheme.typography.labelLarge,
                    )
                }
                null -> Text(
                    stringResource(R.string.lab_not_run),
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
    }
}
