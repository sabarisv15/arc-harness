package com.arcnave.phone

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/** Same tokens as the "Claude pass" in web/harness/harness.css: warm paper neutrals, Arcnave green accent. */
@Immutable
data class Palette(
    val bg: Color, val sidebar: Color, val soft: Color, val surface: Color, val line: Color,
    val text: Color, val text2: Color, val muted: Color, val placeholder: Color,
    val brand: Color, val onBrand: Color, val bubble: Color, val code: Color, val danger: Color,
)

val Light = Palette(
    bg = Color(0xFFFAF9F5), sidebar = Color(0xFFF5F4EE), soft = Color(0xFFF0EEE6), surface = Color.White,
    line = Color(0x1A1F1E1D), text = Color(0xFF1F1E1D), text2 = Color(0xFF3D3D3A), muted = Color(0xFF73726C),
    placeholder = Color(0xFF8A8880), brand = Color(0xFF1F6E4C), onBrand = Color.White, bubble = Color(0xFFF0EEE6), code = Color(0xFFF0EEE6),
    danger = Color(0xFFB4412F),
)
val Dark = Palette(
    bg = Color(0xFF262624), sidebar = Color(0xFF1F1E1D), soft = Color(0xFF30302E), surface = Color(0xFF30302E),
    line = Color(0x1FDEDCD1), text = Color(0xFFF5F4EF), text2 = Color(0xFFC9C7BD), muted = Color(0xFF9C9A92),
    placeholder = Color(0xFF8E8C84), brand = Color(0xFF3FA57A), onBrand = Color(0xFF0A1D15), bubble = Color(0xFF141413), code = Color(0xFF1F1E1D),
    danger = Color(0xFFF28B78),
)

val LocalPalette = staticCompositionLocalOf { Light }

@Composable
fun ArcTheme(darkOverride: Boolean? = null, content: @Composable () -> Unit) {
    val dark = darkOverride ?: isSystemInDarkTheme()
    val p = if (dark) Dark else Light
    val scheme = if (dark) darkColorScheme(primary = p.brand, onPrimary = p.onBrand, background = p.bg, surface = p.bg, onSurface = p.text, onSurfaceVariant = p.muted, onBackground = p.text)
    else lightColorScheme(primary = p.brand, onPrimary = p.onBrand, background = p.bg, surface = p.bg, onSurface = p.text, onSurfaceVariant = p.muted, onBackground = p.text)
    androidx.compose.runtime.CompositionLocalProvider(LocalPalette provides p) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
