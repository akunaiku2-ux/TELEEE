package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.List
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.JobUi
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

/**
 * Transfer detail (G1.9, ADR 0152): everything shown here comes from
 * the jobs list the engine reported. Pause/resume/cancel controls do
 * not exist in the contract yet (G2 job-control surface, Issue #9),
 * so the screen says so instead of rendering dead buttons. Tapping
 * a job row used to do nothing; this is its destination.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun JobDetailScreen(vm: TeleeeViewModel, jobId: String, onBack: () -> Unit) {
    val jobs by vm.jobs.collectAsState()
    LaunchedEffect(Unit) {
        if (jobs !is UiState.Populated) vm.loadJobs()
    }
    val job = (jobs as? UiState.Populated)?.let { findJobById(it.value, jobId) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(job?.title ?: stringResource(R.string.job_detail_title)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(
                            Icons.AutoMirrored.Filled.ArrowBack,
                            contentDescription = stringResource(R.string.auth_back),
                        )
                    }
                },
            )
        },
    ) { padding ->
        Column(
            Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(horizontal = 20.dp)
                .verticalScroll(rememberScrollState()),
        ) {
            when (val state = jobs) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> JobNotFound(onRefresh = { vm.loadJobs() })
                is UiState.Populated -> {
                    if (job == null) {
                        JobNotFound(onRefresh = { vm.loadJobs() })
                    } else {
                        JobDetailBody(job)
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadJobs() })
            }
        }
    }
}

@Composable
private fun JobDetailBody(job: JobUi) {
    Spacer(Modifier.height(24.dp))
    Text(job.title, style = MaterialTheme.typography.titleLarge)
    Spacer(Modifier.height(16.dp))
    Text(
        stringResource(R.string.job_detail_status, job.status),
        style = MaterialTheme.typography.bodyLarge,
    )
    job.progress?.let { progress ->
        Spacer(Modifier.height(16.dp))
        LinearProgressIndicator(
            progress = { progress.coerceIn(0f, 1f) },
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Text(
            stringResource(R.string.job_detail_progress, percentOf(progress)),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    Spacer(Modifier.height(16.dp))
    Text(
        stringResource(R.string.job_detail_id, job.id),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(24.dp))
    Text(
        stringResource(R.string.job_detail_controls_note),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(24.dp))
}

@Composable
private fun JobNotFound(onRefresh: () -> Unit) {
    EmptyState(
        icon = Icons.AutoMirrored.Filled.List,
        title = stringResource(R.string.job_detail_not_found_title),
        body = stringResource(R.string.job_detail_not_found_body),
        actionLabel = stringResource(R.string.common_refresh),
        onAction = onRefresh,
    )
}
