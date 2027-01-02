package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Home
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
import io.github.akunaiku2ux.teleee.core.CatalogItemUi
import io.github.akunaiku2ux.teleee.core.CatalogKind
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.core.findCatalogItemById
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

/**
 * Drive item detail (G1.11, ADR 0154): the last list surface to gain
 * a tap destination. Everything shown comes from the catalog item
 * the engine already reported. Opening or downloading items does
 * not exist in the contract yet (G2 file surface, Issue #9), so the
 * screen says so instead of faking actions.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DriveItemDetailScreen(vm: TeleeeViewModel, itemId: String, onBack: () -> Unit) {
    val drive by vm.drive.collectAsState()
    LaunchedEffect(Unit) {
        if (drive !is UiState.Populated) vm.loadDrive()
    }
    val item = (drive as? UiState.Populated)?.let { findCatalogItemById(it.value.items, itemId) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(item?.name ?: stringResource(R.string.drive_item_title)) },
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
            when (val state = drive) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> DriveItemNotFound(onRefresh = { vm.loadDrive() })
                is UiState.Populated -> {
                    if (item == null) {
                        DriveItemNotFound(onRefresh = { vm.loadDrive() })
                    } else {
                        DriveItemDetailBody(item)
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadDrive() })
            }
        }
    }
}

@Composable
private fun DriveItemDetailBody(item: CatalogItemUi) {
    Column(
        Modifier
            .fillMaxWidth()
            .padding(top = 24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surfaceVariant,
            shape = MaterialTheme.shapes.large,
        ) {
            Icon(
                kindIcon(item.kind),
                contentDescription = null,
                modifier = Modifier
                    .padding(32.dp)
                    .size(72.dp),
            )
        }
        Spacer(Modifier.height(16.dp))
        Text(item.name, style = MaterialTheme.typography.titleLarge)
        Spacer(Modifier.height(8.dp))
        Text(
            driveKindLabel(item.kind),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
    Spacer(Modifier.height(24.dp))
    item.sizeBytes?.let { size ->
        Text(
            stringResource(R.string.media_detail_size, Formatters.formatBytes(size)),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(vertical = 6.dp),
        )
    }
    Text(
        stringResource(R.string.drive_item_id, item.id),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(vertical = 6.dp),
    )
    Spacer(Modifier.height(24.dp))
    Text(
        stringResource(R.string.drive_item_note),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(24.dp))
}

@Composable
private fun driveKindLabel(kind: CatalogKind): String = stringResource(
    when (kind) {
        CatalogKind.FOLDER -> R.string.drive_kind_folder
        CatalogKind.PHOTO -> R.string.media_kind_photo
        CatalogKind.VIDEO -> R.string.media_kind_video
        CatalogKind.AUDIO -> R.string.drive_kind_audio
        CatalogKind.DOCUMENT -> R.string.drive_kind_document
        CatalogKind.FILE, CatalogKind.OTHER -> R.string.drive_kind_file
    },
)

@Composable
private fun DriveItemNotFound(onRefresh: () -> Unit) {
    EmptyState(
        icon = Icons.Filled.Home,
        title = stringResource(R.string.drive_item_not_found_title),
        body = stringResource(R.string.drive_item_not_found_body),
        actionLabel = stringResource(R.string.common_refresh),
        onAction = onRefresh,
    )
}
