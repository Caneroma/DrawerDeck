package com.rijhan.deck.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val DeckDarkColorScheme = darkColorScheme(
    primary = DeckPrimary,
    onPrimary = DeckOnPrimary,
    primaryContainer = Color(0xFF2C3A1B),
    onPrimaryContainer = Color(0xFFE6F9C4),
    inversePrimary = Color(0xFF5C7A2E),
    secondary = Color(0xFFD5D3C8),
    onSecondary = DeckBackground,
    secondaryContainer = DeckSurfaceHighest,
    onSecondaryContainer = DeckText,
    tertiary = DeckInfo,
    onTertiary = DeckBackground,
    tertiaryContainer = Color(0xFF162B45),
    onTertiaryContainer = Color(0xFFCFE5FF),
    background = DeckBackground,
    onBackground = DeckText,
    surface = DeckSurface,
    onSurface = DeckText,
    surfaceVariant = DeckSurfaceRaised,
    onSurfaceVariant = DeckMuted,
    surfaceTint = DeckPrimary,
    inverseSurface = DeckText,
    inverseOnSurface = DeckBackground,
    error = DeckDanger,
    onError = DeckBackground,
    errorContainer = Color(0xFF3B1518),
    onErrorContainer = Color(0xFFFFDAD6),
    outline = Color(0xFF4A4C42),
    outlineVariant = Color(0xFF2A2B25),
    scrim = Color(0xFF000000),
    surfaceBright = Color(0xFF30312A),
    surfaceDim = DeckBackground,
    surfaceContainerLowest = DeckSurfaceWell,
    surfaceContainerLow = Color(0xFF11120F),
    surfaceContainer = DeckSurface,
    surfaceContainerHigh = Color(0xFF1A1B17),
    surfaceContainerHighest = DeckSurfaceRaised,
)

@Composable
fun DeckTheme(content: @Composable () -> Unit) {
    // Fixed dark instrument theme: no dynamic color.
    MaterialTheme(
        colorScheme = DeckDarkColorScheme,
        typography = DeckTypography,
        content = content,
    )
}
