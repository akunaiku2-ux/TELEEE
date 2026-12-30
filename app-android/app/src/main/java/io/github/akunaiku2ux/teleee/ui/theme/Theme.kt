package io.github.akunaiku2ux.teleee.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp
import io.github.akunaiku2ux.teleee.data.ThemeMode

/**
 * Semantic colors beyond Material roles (BAB 6.2). A meaning is never carried
 * by color alone: every use pairs the color with an icon and text.
 */
data class SemanticColors(
    val pqc: Color,
    val pqcContainer: Color,
    val caution: Color,
    val cautionContainer: Color,
    val danger: Color,
    val dangerContainer: Color,
    val active: Color,
    val activeContainer: Color,
)

val LocalSemanticColors = staticCompositionLocalOf {
    SemanticColors(
        pqc = Color(0xFF0E7A5F),
        pqcContainer = Color(0xFFD9F2E6),
        caution = Color(0xFF8A5A00),
        cautionContainer = Color(0xFFFFE3B3),
        danger = Color(0xFFB3261E),
        dangerContainer = Color(0xFFF9DEDC),
        active = Color(0xFF2F4FD0),
        activeContainer = Color(0xFFDCE2FF),
    )
}

private val LightColors = lightColorScheme(
    primary = Color(0xFF0F766E),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFBFEFE4),
    onPrimaryContainer = Color(0xFF003A35),
    secondary = Color(0xFF475E5A),
    background = Color(0xFFF7F5F0),
    onBackground = Color(0xFF191D1B),
    surface = Color(0xFFFFFBF7),
    onSurface = Color(0xFF191D1B),
    surfaceVariant = Color(0xFFDBE2DE),
    onSurfaceVariant = Color(0xFF3F4946),
    error = Color(0xFFB3261E),
    errorContainer = Color(0xFFF9DEDC),
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF7FD8C8),
    onPrimary = Color(0xFF00382F),
    primaryContainer = Color(0xFF005048),
    onPrimaryContainer = Color(0xFFBFEFE4),
    secondary = Color(0xFFB8CCC7),
    background = Color(0xFF111417),
    onBackground = Color(0xFFE3E6E4),
    surface = Color(0xFF191D21),
    onSurface = Color(0xFFE3E6E4),
    surfaceVariant = Color(0xFF2B3136),
    onSurfaceVariant = Color(0xFFC2C9C5),
    error = Color(0xFFF2B8B5),
    errorContainer = Color(0xFF8C1D18),
)

private val AmoledColors = DarkColors.copy(
    background = Color.Black,
    surface = Color(0xFF0A0A0A),
    surfaceVariant = Color(0xFF161616),
)

private val LightSemantics = SemanticColors(
    pqc = Color(0xFF0E7A5F),
    pqcContainer = Color(0xFFD9F2E6),
    caution = Color(0xFF8A5A00),
    cautionContainer = Color(0xFFFFE3B3),
    danger = Color(0xFFB3261E),
    dangerContainer = Color(0xFFF9DEDC),
    active = Color(0xFF2F4FD0),
    activeContainer = Color(0xFFDCE2FF),
)

private val DarkSemantics = SemanticColors(
    pqc = Color(0xFF7FD8B0),
    pqcContainer = Color(0xFF0E4A38),
    caution = Color(0xFFFFD38A),
    cautionContainer = Color(0xFF5A3D00),
    danger = Color(0xFFF2B8B5),
    dangerContainer = Color(0xFF8C1D18),
    active = Color(0xFFA8BCFF),
    activeContainer = Color(0xFF24306E),
)

/** Tabular numbers for clocks, speeds, sizes and countdowns (UI-HC-18). */
val TeleeeNumberStyle = TextStyle(fontWeight = FontWeight.Medium, fontFeatureSettings = "tnum")

val TeleeeTypography = Typography().copy(
    labelMedium = Typography().labelMedium.copy(fontFeatureSettings = "tnum"),
)

/**
 * Material 3 Expressive theme with four modes (BAB 6.2): System, Light,
 * Graphite Night, Pure AMOLED, plus optional Android 12+ dynamic color.
 * Semantic status colors stay locked when dynamic color is on.
 */
@Composable
fun TeleeeTheme(
    themeMode: ThemeMode,
    dynamicColor: Boolean,
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val systemDark = isSystemInDarkTheme()
    val dark = when (themeMode) {
        ThemeMode.SYSTEM -> systemDark
        ThemeMode.LIGHT -> false
        ThemeMode.DARK, ThemeMode.AMOLED -> true
    }
    val useDynamic = dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val colors = when {
        useDynamic && dark -> dynamicDarkColorScheme(context)
        useDynamic -> dynamicLightColorScheme(context)
        themeMode == ThemeMode.AMOLED -> AmoledColors
        dark -> DarkColors
        else -> LightColors
    }
    val semantics = if (dark) DarkSemantics else LightSemantics
    CompositionLocalProvider(LocalSemanticColors provides semantics) {
        MaterialExpressiveTheme(
            colorScheme = colors,
            typography = TeleeeTypography,
        ) {
            content()
        }
    }
}
