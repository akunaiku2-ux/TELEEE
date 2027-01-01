package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Email
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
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
import io.github.akunaiku2ux.teleee.ui.components.StatusPill
import io.github.akunaiku2ux.teleee.ui.components.PillKind
import io.github.akunaiku2ux.teleee.ui.theme.LocalSemanticColors
import io.github.akunaiku2ux.teleee.ui.theme.TeleeeNumberStyle
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

private enum class ChatFilter { ALL, UNREAD, GHOST }

/**
 * Dialog list (BAB 9.1). Folder chips and search filter the engine result
 * locally; the FAB opens the real auth/ghost entry points of this build.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ChatsScreen(
    vm: TeleeeViewModel,
    onNewMessage: () -> Unit,
    onNewGhost: () -> Unit,
) {
    val dialogs by vm.dialogs.collectAsState()
    val prefs by vm.prefsUi.collectAsState()
    var query by rememberSaveable { mutableStateOf("") }
    var filter by rememberSaveable { mutableStateOf(ChatFilter.ALL.name) }
    val activeFilter = runCatching { ChatFilter.valueOf(filter) }.getOrDefault(ChatFilter.ALL)

    LaunchedEffect(Unit) { vm.loadDialogs() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(R.string.chats_title))
                        StatusPill(
                            label = stringResource(
                                if (prefs.environment.name == "TEST") R.string.status_test_dc else R.string.status_production,
                            ),
                            kind = PillKind.TEST,
                        )
                        if (prefs.readOnly) {
                            StatusPill(label = stringResource(R.string.status_read_only), kind = PillKind.READ_ONLY)
                        }
                    }
                },
            )
        },
        floatingActionButton = {
            Column(horizontalAlignment = Alignment.End) {
                FloatingActionButton(onClick = onNewGhost) {
                    Icon(Icons.Filled.Lock, contentDescription = stringResource(R.string.chats_new_ghost))
                }
                TextButton(onClick = onNewMessage) {
                    Icon(Icons.Filled.Add, contentDescription = null)
                    Text(stringResource(R.string.chats_new_message))
                }
            }
        },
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
                placeholder = { Text(stringResource(R.string.chats_search_hint)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Row(
                Modifier
                    .fillMaxWidth()
                    .padding(vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                FilterChip(
                    selected = activeFilter == ChatFilter.ALL,
                    onClick = { filter = ChatFilter.ALL.name },
                    label = { Text(stringResource(R.string.chats_filter_all)) },
                )
                FilterChip(
                    selected = activeFilter == ChatFilter.UNREAD,
                    onClick = { filter = ChatFilter.UNREAD.name },
                    label = { Text(stringResource(R.string.chats_filter_unread)) },
                )
                FilterChip(
                    selected = activeFilter == ChatFilter.GHOST,
                    onClick = { filter = ChatFilter.GHOST.name },
                    label = { Text(stringResource(R.string.chats_filter_ghost)) },
                )
            }
            when (val state = dialogs) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> EmptyState(
                    icon = Icons.Filled.Email,
                    title = stringResource(R.string.chats_empty_title),
                    body = stringResource(R.string.chats_empty_body),
                    actionLabel = stringResource(R.string.common_refresh),
                    onAction = { vm.loadDialogs() },
                )
                is UiState.Populated -> {
                    val filtered = state.value.filter { dialog ->
                        val matchesQuery = query.isBlank() ||
                            dialog.name.contains(query, ignoreCase = true) ||
                            dialog.preview.contains(query, ignoreCase = true)
                        val matchesFilter = when (activeFilter) {
                            ChatFilter.ALL -> true
                            ChatFilter.UNREAD -> dialog.unread > 0
                            ChatFilter.GHOST -> dialog.ghost
                        }
                        matchesQuery && matchesFilter
                    }
                    LazyColumn(Modifier.fillMaxSize()) {
                        items(filtered, key = { it.id }) { dialog ->
                            DialogRow(dialog)
                        }
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadDialogs() })
            }
        }
    }
}

@Composable
private fun DialogRow(dialog: DialogUi) {
    val semantics = LocalSemanticColors.current
    Surface(
        color = androidx.compose.ui.graphics.Color.Transparent,
        modifier = Modifier.fillMaxWidth(),
    ) {
        Row(
            Modifier
                .fillMaxWidth()
                .padding(horizontal = 4.dp, vertical = 10.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.padding(end = 12.dp)) {
                Surface(shape = androidx.compose.foundation.shape.CircleShape) {
                    Text(
                        // First code point, not first Char: take(1) could
                        // split an emoji surrogate pair (ADR 0128).
                        Formatters.takeCodePoints(dialog.name, 1).uppercase(),
                        modifier = Modifier.padding(horizontal = 14.dp, vertical = 12.dp),
                        style = MaterialTheme.typography.titleMedium,
                    )
                }
                if (dialog.ghost) {
                    Icon(
                        Icons.Filled.Lock,
                        contentDescription = stringResource(R.string.chats_ghost_badge),
                        tint = semantics.pqc,
                        modifier = Modifier.align(Alignment.TopEnd),
                    )
                }
            }
            Column(Modifier.weight(1f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(dialog.name, style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f, fill = false))
                    if (dialog.ghost) {
                        StatusPill(label = stringResource(R.string.chats_ghost_badge), kind = PillKind.OK)
                    }
                }
                Text(
                    dialog.preview,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
            Column(horizontalAlignment = Alignment.End) {
                Text(dialog.timeLabel, style = TeleeeNumberStyle.copy(fontSize = MaterialTheme.typography.labelSmall.fontSize))
                if (dialog.unread > 0) {
                    Text(
                        stringResource(R.string.chats_unread_count, dialog.unread),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
            }
        }
    }
}
