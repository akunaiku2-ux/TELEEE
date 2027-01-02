package io.github.akunaiku2ux.teleee.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.akunaiku2ux.teleee.R
import io.github.akunaiku2ux.teleee.core.Formatters
import io.github.akunaiku2ux.teleee.core.GalleryItemUi
import io.github.akunaiku2ux.teleee.core.UiState
import io.github.akunaiku2ux.teleee.ui.GalleryIcon
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.ErrorState
import io.github.akunaiku2ux.teleee.ui.components.LoadingState
import io.github.akunaiku2ux.teleee.viewmodel.TeleeeViewModel

/** Gallery (BAB 10.6): date-grouped in G2; G0 renders engine items honestly. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun GalleryScreen(vm: TeleeeViewModel, onOpenMedia: (String) -> Unit) {
    val gallery by vm.gallery.collectAsState()
    val refreshing by vm.refreshing.collectAsState()
    LaunchedEffect(Unit) { vm.loadGallery() }

    Scaffold(
        topBar = {
            TopAppBar(title = { Text(stringResource(R.string.gallery_title)) })
        },
    ) { padding ->
        Box(Modifier.fillMaxSize().padding(padding)) {
            PullToRefreshBox(
                isRefreshing = refreshing && gallery is UiState.Populated,
                onRefresh = { vm.loadGallery() },
                modifier = Modifier.fillMaxSize(),
            ) {
            when (val state = gallery) {
                UiState.Loading -> LoadingState()
                UiState.Empty -> EmptyState(
                    icon = GalleryIcon,
                    title = stringResource(R.string.gallery_empty_title),
                    body = stringResource(R.string.gallery_empty_body),
                    actionLabel = stringResource(R.string.common_refresh),
                    onAction = { vm.loadGallery() },
                )
                is UiState.Populated -> LazyVerticalGrid(
                    columns = GridCells.Adaptive(minSize = 104.dp),
                    contentPadding = PaddingValues(12.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    modifier = Modifier.fillMaxSize(),
                ) {
                    items(state.value, key = { it.id }) { item ->
                        GalleryCell(item, onClick = { onOpenMedia(item.id) })
                    }
                }
                is UiState.Failed -> ErrorState(error = state.error, onRetry = { vm.loadGallery() })
            }
            }
        }
    }
}

@Composable
private fun GalleryCell(item: GalleryItemUi, onClick: () -> Unit) {
    Surface(
        color = MaterialTheme.colorScheme.surfaceVariant,
        shape = MaterialTheme.shapes.medium,
        modifier = Modifier.fillMaxSize().clickable(onClick = onClick),
    ) {
        Box(Modifier.padding(8.dp), contentAlignment = Alignment.BottomStart) {
            Icon(GalleryIcon, contentDescription = null)
            Column(Modifier.padding(top = 48.dp)) {
                Text(item.label, style = MaterialTheme.typography.labelMedium, maxLines = 2)
                item.durationLabel?.let { Text(it, style = MaterialTheme.typography.labelSmall) }
                item.sizeBytes?.let {
                    Text(
                        Formatters.formatBytes(it),
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

/**
 * Resolves one gallery item by id for the media detail screen
 * (G1.10, ADR 0153): first exact match wins; null when the current
 * gallery collection does not carry the id.
 */
internal fun findGalleryItemById(items: List<GalleryItemUi>, id: String): GalleryItemUi? =
    items.firstOrNull { it.id == id }
