package com.rijhan.deck.ui.settings

import androidx.compose.ui.graphics.Color
import com.rijhan.deck.ui.theme.DeckPalette
import com.rijhan.deck.ui.theme.swatchColors

/** One entry of the colour theme dropdown. */
data class ThemeOption(
    val id: String,
    val name: String,
    val swatches: List<Color>,
    val selected: Boolean,
)

/** Dropdown entries in [palettes] order. Only the entry whose id is [selectedId] is selected. */
fun themeOptions(palettes: List<DeckPalette>, selectedId: String): List<ThemeOption> =
    palettes.map { palette ->
        ThemeOption(
            id = palette.id,
            name = palette.name,
            swatches = palette.swatchColors(),
            selected = palette.id == selectedId,
        )
    }

/**
 * The theme id to apply after a pick, or null when nothing should change: the pick is the theme
 * already in use, or it is not one of [palettes].
 */
fun themeToApply(currentId: String, pickedId: String, palettes: List<DeckPalette>): String? {
    if (pickedId == currentId) return null
    return palettes.firstOrNull { it.id == pickedId }?.id
}

/** Accessible name of the closed settings row, which carries the current theme name. */
fun themeRowAccessibleName(currentName: String): String = "Colour theme, $currentName"
