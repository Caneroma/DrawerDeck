package com.rijhan.deck.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable

private val DeckDarkColorScheme = darkColorScheme(
    primary = DeckPrimary,
    onPrimary = DeckBackground,
    primaryContainer = DeckSurfaceRaised,
    onPrimaryContainer = DeckText,
    secondary = DeckInfo,
    onSecondary = DeckBackground,
    secondaryContainer = DeckSurfaceRaised,
    onSecondaryContainer = DeckText,
    tertiary = DeckInfo,
    onTertiary = DeckBackground,
    background = DeckBackground,
    onBackground = DeckText,
    surface = DeckSurface,
    onSurface = DeckText,
    surfaceVariant = DeckSurfaceRaised,
    onSurfaceVariant = DeckMuted,
    surfaceContainer = DeckSurface,
    surfaceContainerHigh = DeckSurfaceRaised,
    surfaceContainerHighest = DeckSurfaceRaised,
    outline = DeckMuted,
    outlineVariant = DeckSurfaceRaised,
    error = DeckDanger,
    onError = DeckBackground,
)

@Composable
fun DeckTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = DeckDarkColorScheme,
        typography = DeckTypography,
        content = content,
    )
}
