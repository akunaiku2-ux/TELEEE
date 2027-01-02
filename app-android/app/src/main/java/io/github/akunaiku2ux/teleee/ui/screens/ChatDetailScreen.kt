package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Email
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.DialogUi
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.ui.components.PillKind
import io.github.akunaiku2ux.teleee.ui.components.StatusPill
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

/**
 * Conversation detail (G1.6, ADR 0148): everything shown here comes
 * from the dialog list the engine already reported. There is no
 * messages surface yet — that is the G2 contract tracked in Issue #9 —
 * so the screen says so instead of faking a message history. Tapping
 * a dialog row used to do nothing; this is the destination it opens.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatDetailScreen(vm: TeleeeViewModel, dialogId: String, onBack: () -> Unit) {
    val dialogs by vm.dialogs.collectAsState()
    // Refresh only when we have nothing rendered yet; coming from the
    // list, the Populated state already carries this dialog.
    LaunchedEffect(Unit) {
        if (dialogs !is UiState.Populated) vm.loadDialogs()
    }
    val dialog = (dialogs as? UiState.Populated)?.let { findDialogById(it.value, dialogId) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(dialog?.name ?: stringResource(R.string.chat_detail_title)) },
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
            when (val state = dialogs) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> DialogNotFound(onRefresh = { vm.loadDialogs() })
                is UiState.Populated -> {
                    if (dialog == null) {
                        DialogNotFound(onRefresh = { vm.loadDialogs() })
                    } else {
                        DialogDetailBody(dialog)
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadDialogs() })
            }
        }
    }
}

@Composable
private fun DialogDetailBody(dialog: DialogUi) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(top = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Surface(shape = CircleShape) {
            Text(
                Formatters.takeCodePoints(dialog.name, 1).uppercase(),
                modifier = Modifier.padding(horizontal = 22.dp, vertical = 18.dp),
                style = MaterialTheme.typography.headlineMedium,
            )
        }
        Spacer(Modifier.height(16.dp))
        Text(dialog.name, style = MaterialTheme.typography.titleLarge)
        if (dialog.ghost) {
            Spacer(Modifier.height(8.dp))
            StatusPill(label = stringResource(R.string.chats_ghost_badge), kind = PillKind.OK)
        }
        if (dialog.preview.isNotBlank()) {
            Spacer(Modifier.height(12.dp))
            Text(
                dialog.preview,
                style = MaterialTheme.typography.bodyLarge,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    Spacer(Modifier.height(24.dp))
    if (dialog.unread > 0) {
        Text(
            stringResource(R.string.chats_unread_count, dialog.unread),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(vertical = 6.dp),
        )
    }
    if (dialog.timeLabel.isNotBlank()) {
        Text(
            stringResource(R.string.chat_detail_last_activity, dialog.timeLabel),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(vertical = 6.dp),
        )
    }
    Text(
        stringResource(R.string.chat_detail_peer_id, dialog.id),
        style = MaterialTheme.typography.bodyMedium,
        modifier = Modifier.padding(vertical = 6.dp),
    )
    Spacer(Modifier.height(24.dp))
    Text(
        stringResource(R.string.chat_detail_messages_note),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(24.dp))
}

@Composable
private fun DialogNotFound(onRefresh: () -> Unit) {
    EmptyState(
        icon = Icons.Filled.Email,
        title = stringResource(R.string.chat_detail_not_found_title),
        body = stringResource(R.string.chat_detail_not_found_body),
        actionLabel = stringResource(R.string.common_refresh),
        onAction = onRefresh,
    )
}
