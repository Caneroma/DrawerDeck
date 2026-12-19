package com.rijhan.deck.ui.theme

import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color

/** Builds the Material colour scheme for [palette]. Every theme is dark. */
fun deckColorScheme(palette: DeckPalette): ColorScheme = darkColorScheme(
    primary = palette.primary,
    onPrimary = palette.onPrimary,
    primaryContainer = palette.primaryContainer,
    onPrimaryContainer = palette.onPrimaryContainer,
    inversePrimary = palette.inversePrimary,
    secondary = palette.secondary,
    onSecondary = palette.background,
    secondaryContainer = palette.highest,
    onSecondaryContainer = palette.text,
    tertiary = palette.info,
    onTertiary = palette.background,
    tertiaryContainer = palette.highest,
    onTertiaryContainer = palette.text,
    background = palette.background,
    onBackground = palette.text,
    surface = palette.surface,
    onSurface = palette.text,
    surfaceVariant = palette.raised,
    onSurfaceVariant = palette.muted,
    surfaceTint = palette.primary,
    inverseSurface = palette.text,
    inverseOnSurface = palette.background,
    error = palette.danger,
    onError = palette.background,
    errorContainer = palette.errorContainer,
    onErrorContainer = palette.onErrorContainer,
    outline = palette.materialOutline,
    outlineVariant = palette.materialOutlineVariant,
    scrim = Color.Black,
    surfaceBright = palette.surfaceBright,
    surfaceDim = palette.background,
    surfaceContainerLowest = palette.well,
    surfaceContainerLow = palette.surfaceContainerLow,
    surfaceContainer = palette.surface,
    surfaceContainerHigh = palette.surfaceContainerHigh,
    surfaceContainerHighest = palette.raised,
)

@Composable
fun DeckTheme(content: @Composable () -> Unit) {
    // Fixed dark instrument themes: no dynamic color, no light mode.
    val palette = DeckPaletteState.current
    MaterialTheme(
        colorScheme = remember(palette) { deckColorScheme(palette) },
        typography = DeckTypography,
        content = content,
    )
}
