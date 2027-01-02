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
import io.github.akunaiku2ux.teleee.core.CatalogKind
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.GalleryItemUi
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.ui.GalleryIcon
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

/**
 * Media detail (G1.10, ADR 0153): everything shown here comes from
 * the catalog collection the engine already reported (kind, size,
 * and duration label ride along since G1.10 — the composer used to
 * drop them). Opening or playing the media does not exist in the
 * contract yet (G2 media surface, Issue #9), so the screen says so
 * instead of faking a player. Tapping a gallery cell used to do
 * nothing; this is its destination.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MediaDetailScreen(vm: TeleeeViewModel, itemId: String, onBack: () -> Unit) {
    val gallery by vm.gallery.collectAsState()
    LaunchedEffect(Unit) {
        if (gallery !is UiState.Populated) vm.loadGallery()
    }
    val item = (gallery as? UiState.Populated)?.let { findGalleryItemById(it.value, itemId) }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(item?.label ?: stringResource(R.string.media_detail_title)) },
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
            when (val state = gallery) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> MediaNotFound(onRefresh = { vm.loadGallery() })
                is UiState.Populated -> {
                    if (item == null) {
                        MediaNotFound(onRefresh = { vm.loadGallery() })
                    } else {
                        MediaDetailBody(item)
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadGallery() })
            }
        }
    }
}

@Composable
private fun MediaDetailBody(item: GalleryItemUi) {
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
                GalleryIcon,
                contentDescription = null,
                modifier = Modifier
                    .padding(32.dp)
                    .size(72.dp),
            )
        }
        Spacer(Modifier.height(16.dp))
        Text(item.label, style = MaterialTheme.typography.titleLarge)
        val kindLabel = when (item.kind) {
            CatalogKind.PHOTO -> stringResource(R.string.media_kind_photo)
            CatalogKind.VIDEO -> stringResource(R.string.media_kind_video)
            else -> null
        }
        kindLabel?.let { label ->
            Spacer(Modifier.height(8.dp))
            Text(
                label,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }
    Spacer(Modifier.height(24.dp))
    item.sizeBytes?.let { size ->
        Text(
            stringResource(R.string.media_detail_size, Formatters.formatBytes(size)),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(vertical = 6.dp),
        )
    }
    item.durationLabel?.let { duration ->
        Text(
            stringResource(R.string.media_detail_duration, duration),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(vertical = 6.dp),
        )
    }
    Spacer(Modifier.height(24.dp))
    Text(
        stringResource(R.string.media_detail_note),
        style = MaterialTheme.typography.bodySmall,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
    )
    Spacer(Modifier.height(24.dp))
}

@Composable
private fun MediaNotFound(onRefresh: () -> Unit) {
    EmptyState(
        icon = GalleryIcon,
        title = stringResource(R.string.media_detail_not_found_title),
        body = stringResource(R.string.media_detail_not_found_body),
        actionLabel = stringResource(R.string.common_refresh),
        onAction = onRefresh,
    )
}
