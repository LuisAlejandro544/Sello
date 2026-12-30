package com.sello.app.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

val StudioBg = Color(0xFF0C111B)
val StudioSurface = Color(0xFF141B29)
val StudioCard = Color(0xFF1B2435)
val StudioCardElevated = Color(0xFF232E44)
val StudioBorder = Color(0xFF2B3850)

val SelloTeal = Color(0xFF2DD4BF)
val SelloTealDark = Color(0xFF0F766E)
val SelloAmber = Color(0xFFF59E0B)
val SelloEmerald = Color(0xFF10B981)
val SelloCoral = Color(0xFFFB7185)
val SelloIndigo = Color(0xFF818CF8)
val SelloTextPrimary = Color(0xFFF1F5F9)
val SelloTextMuted = Color(0xFF94A3B8)

private val SelloDarkColorScheme = darkColorScheme(
    primary = SelloTeal,
    onPrimary = Color(0xFF042F2E),
    primaryContainer = SelloTealDark,
    onPrimaryContainer = Color(0xFFCCFBF1),
    secondary = SelloAmber,
    onSecondary = Color(0xFF451A03),
    secondaryContainer = Color(0xFF452C07),
    onSecondaryContainer = Color(0xFFFEF3C7),
    tertiary = SelloIndigo,
    background = StudioBg,
    onBackground = SelloTextPrimary,
    surface = StudioSurface,
    onSurface = SelloTextPrimary,
    surfaceVariant = StudioCard,
    onSurfaceVariant = SelloTextMuted,
    outline = StudioBorder,
    error = SelloCoral,
    onError = Color(0xFF4C0519),
)

@Composable
fun SelloStudioTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = SelloDarkColorScheme,
        content = content,
    )
}
