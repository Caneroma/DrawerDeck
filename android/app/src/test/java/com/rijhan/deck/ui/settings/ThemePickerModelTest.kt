package com.rijhan.deck.ui.settings

import com.rijhan.deck.ui.theme.DeckPalettes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ThemePickerModelTest {
    private val palettes = DeckPalettes.all

    @Test
    fun optionsKeepPaletteOrderAndCoverEveryTheme() {
        val options = themeOptions(palettes, selectedId = "deck")
        assertEquals(palettes.map { it.id }, options.map { it.id })
        assertEquals(palettes.map { it.name }, options.map { it.name })
    }

    @Test
    fun onlyTheSavedThemeIsSelected() {
        val options = themeOptions(palettes, selectedId = "nord")
        assertEquals(listOf("nord"), options.filter { it.selected }.map { it.id })
    }

    @Test
    fun unknownSavedIdSelectsNothing() {
        val options = themeOptions(palettes, selectedId = "missing")
        assertEquals(0, options.count { it.selected })
    }

    @Test
    fun swatchStripIsBackgroundSurfaceTextAccent() {
        for (palette in palettes) {
            val option = themeOptions(palettes, selectedId = palette.id).first { it.id == palette.id }
            assertEquals(
                "${palette.id} swatches",
                listOf(palette.background, palette.surface, palette.text, palette.primary),
                option.swatches,
            )
        }
    }

    @Test
    fun pickingAnotherKnownThemeAppliesItsId() {
        assertEquals("dracula", themeToApply(currentId = "deck", pickedId = "dracula", palettes = palettes))
    }

    @Test
    fun pickingTheCurrentThemeChangesNothing() {
        assertNull(themeToApply(currentId = "nord", pickedId = "nord", palettes = palettes))
    }

    @Test
    fun pickingAnUnknownIdChangesNothing() {
        assertNull(themeToApply(currentId = "deck", pickedId = "light", palettes = palettes))
    }

    @Test
    fun rowAccessibleNameIncludesThemeName() {
        assertEquals("Colour theme, Rosé Pine", themeRowAccessibleName("Rosé Pine"))
    }

    @Test
    fun everyOptionNameIsDistinctForScreenReaders() {
        assertEquals(palettes.size, palettes.map { it.name }.toSet().size)
    }
}
