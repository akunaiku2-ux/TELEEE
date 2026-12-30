package io.github.akunaiku2ux.teleee.ui

import android.content.res.Configuration
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import io.github.akunaiku2ux.teleee.data.ThemeMode
import io.github.akunaiku2ux.teleee.ui.components.EmptyState
import io.github.akunaiku2ux.teleee.ui.components.StatusPill
import io.github.akunaiku2ux.teleee.ui.components.PillKind
import io.github.akunaiku2ux.teleee.ui.theme.TeleeeTheme

/**
 * Debug-only previews. Screen-level previews need a ViewModel + Application,
 * so G0 previews cover theme primitives; full-screen previews arrive with
 * the preview ViewModel factory in G1. This file lives in source set
 * `debug/` so preview-only code can never leak into release (UI-HC-08).
 */
@Preview(
    name = "Light",
    group = "theme",
    uiMode = Configuration.UI_MODE_NIGHT_NO,
    showBackground = true,
)
@Preview(
    name = "Dark",
    group = "theme",
    uiMode = Configuration.UI_MODE_NIGHT_YES,
    showBackground = true,
)
@Composable
private fun ThemePillsPreview() {
    TeleeeTheme(themeMode = ThemeMode.SYSTEM, dynamicColor = false) {
        StatusPill(label = "TEST DC", kind = PillKind.TEST)
    }
}

@Preview(name = "Empty state", group = "states", showBackground = true)
@Composable
private fun EmptyStatePreview() {
    TeleeeTheme(themeMode = ThemeMode.LIGHT, dynamicColor = false) {
        EmptyState(
            icon = GalleryIcon,
            title = "Preview title",
            body = "Preview body text for layout checks.",
        )
    }
}

@Preview(name = "Text sample", group = "type", showBackground = true)
@Composable
private fun TextPreview() {
    TeleeeTheme(themeMode = ThemeMode.DARK, dynamicColor = false) {
        Text("TELEEE preview")
    }
}
