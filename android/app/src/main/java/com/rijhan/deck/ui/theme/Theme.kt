package com.rijhan.deck.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

private val DeckDarkColorScheme = darkColorScheme(
    primary = DeckPrimary,
    onPrimary = DeckOnPrimary,
    primaryContainer = Color(0xFF113C39),
    onPrimaryContainer = Color(0xFFB8FFF4),
    inversePrimary = Color(0xFF0F766E),
    secondary = Color(0xFF9FB6C9),
    onSecondary = DeckBackground,
    secondaryContainer = Color(0xFF1D2C3A),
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
    inverseSurface = Color(0xFFE6EDF3),
    inverseOnSurface = DeckBackground,
    error = DeckDanger,
    onError = DeckBackground,
    errorContainer = Color(0xFF3B1518),
    onErrorContainer = Color(0xFFFFDAD6),
    outline = Color(0xFF3A4652),
    outlineVariant = Color(0xFF1E2A35),
    scrim = Color(0xFF000000),
    surfaceBright = Color(0xFF2A3846),
    surfaceDim = Color(0xFF070B10),
    surfaceContainerLowest = Color(0xFF070B10),
    surfaceContainerLow = Color(0xFF0E151C),
    surfaceContainer = DeckSurface,
    surfaceContainerHigh = Color(0xFF18222C),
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
