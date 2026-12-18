package com.vxp.app

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val LightColors = lightColorScheme(
    primary = Color(0xFF0D5078),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFE4F1F8),
    onPrimaryContainer = Color(0xFF102F46),
    background = Color(0xFFF3F6FA),
    onBackground = Color(0xFF172B3A),
    surface = Color.White,
    onSurface = Color(0xFF172B3A),
    surfaceVariant = Color(0xFFEDF2F7),
    onSurfaceVariant = Color(0xFF5D6F7E),
    error = Color(0xFFB42318)
)

private val DarkColors = darkColorScheme(
    primary = Color(0xFF71B7E6),
    onPrimary = Color(0xFF102F46),
    primaryContainer = Color(0xFF203E52),
    onPrimaryContainer = Color(0xFFE4F1F8),
    background = Color(0xFF101820),
    onBackground = Color(0xFFE7EEF4),
    surface = Color(0xFF18242E),
    onSurface = Color(0xFFE7EEF4),
    surfaceVariant = Color(0xFF22313D),
    onSurfaceVariant = Color(0xFFB1C0CC),
    error = Color(0xFFFDA29B)
)

@Composable
fun VxpTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    content: @Composable () -> Unit
) {
    MaterialTheme(
        colorScheme = if (darkTheme) DarkColors else LightColors,
        typography = Typography(),
        content = content
    )
}
