package com.rijhan.deck.ui.theme

import androidx.compose.ui.graphics.Color
import com.rijhan.deck.core.settings.KNOWN_THEME_IDS
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import kotlin.math.roundToInt

class PalettesTest {
    private lateinit var originalPalette: DeckPalette

    @Before
    fun saveActivePalette() {
        originalPalette = DeckPaletteState.current
    }

    @After
    fun restoreActivePalette() {
        DeckPaletteState.current = originalPalette
    }

    @Test
    fun deckPaletteMatchesTodayTokensExactly() {
        val deck = DeckPalettes.Deck
        val expected = listOf(
            "background" to (deck.background to 0xFF0B0C0AL),
            "surface" to (deck.surface to 0xFF151613L),
            "raised" to (deck.raised to 0xFF1C1D19L),
            "highest" to (deck.highest to 0xFF262721L),
            "well" to (deck.well to 0xFF0D0E0BL),
            "hairline" to (deck.hairline to 0x1AF3F1E8L),
            "hairlineStrong" to (deck.hairlineStrong to 0x33F3F1E8L),
            "text" to (deck.text to 0xFFF3F1E8L),
            "muted" to (deck.muted to 0xFFA3A599L),
            "faint" to (deck.faint to 0xFF8A8C80L),
            "outline" to (deck.outline to 0x66F3F1E8L),
            "primary" to (deck.primary to 0xFFDAFA9CL),
            "primaryDim" to (deck.primaryDim to 0xFFB8D67EL),
            "onPrimary" to (deck.onPrimary to 0xFF0B0C0AL),
            "success" to (deck.success to 0xFF4ADE80L),
            "warning" to (deck.warning to 0xFFFBBF24L),
            "danger" to (deck.danger to 0xFFF87171L),
            "info" to (deck.info to 0xFF60A5FAL),
            "scrim" to (deck.scrim to 0xCC0B0C0AL),
            "sheetScrim" to (deck.sheetScrim to 0xB30B0C0AL),
            "secondary" to (deck.secondary to 0xFFD5D3C8L),
            "primaryContainer" to (deck.primaryContainer to 0xFF2C3A1BL),
            "onPrimaryContainer" to (deck.onPrimaryContainer to 0xFFE6F9C4L),
            "inversePrimary" to (deck.inversePrimary to 0xFF5C7A2EL),
            "errorContainer" to (deck.errorContainer to 0xFF3B1518L),
            "onErrorContainer" to (deck.onErrorContainer to 0xFFFFDAD6L),
            "materialOutline" to (deck.materialOutline to 0xFF4A4C42L),
            "materialOutlineVariant" to (deck.materialOutlineVariant to 0xFF2A2B25L),
            "surfaceBright" to (deck.surfaceBright to 0xFF30312AL),
            "surfaceContainerLow" to (deck.surfaceContainerLow to 0xFF11120FL),
            "surfaceContainerHigh" to (deck.surfaceContainerHigh to 0xFF1A1B17L),
        )
        for ((name, pair) in expected) {
            assertEquals("Deck $name", pair.second, argb(pair.first))
        }
    }

    @Test
    fun paletteIdsMatchKnownThemeIdsInPickerOrder() {
        assertEquals(KNOWN_THEME_IDS, DeckPalettes.all.map { it.id })
        assertEquals(DeckPalettes.all.size, DeckPalettes.all.map { it.id }.toSet().size)
    }

    @Test
    fun paletteNamesFitOneFullWidthCardPerRow() {
        // The picker shows each name in full, one card per row, so names must stay short.
        for (palette in DeckPalettes.all) {
            assertTrue(
                "${palette.id}: name '${palette.name}' is longer than 22 characters",
                palette.name.length <= 22,
            )
        }
    }

    @Test
    fun byIdFindsThemeAndFallsBackToDeck() {
        assertEquals("nord", DeckPalettes.byId("nord").id)
        assertEquals(DeckPalettes.Deck, DeckPalettes.byId("missing"))
        assertEquals(DeckPalettes.Deck, DeckPalettes.byId(""))
        assertTrue(KNOWN_THEME_IDS.contains("dracula"))
        assertTrue(!KNOWN_THEME_IDS.contains("light"))
    }

    @Test
    fun everyThemeIsDark() {
        for (palette in DeckPalettes.all) {
            assertTrue(
                "${palette.id}: text must be lighter than background",
                relativeLuminance(palette.text) > relativeLuminance(palette.background),
            )
        }
    }

    @Test
    fun derivedTonesUseTheDocumentedAlphas() {
        for (palette in DeckPalettes.all) {
            // Alpha is stored in 8 bits, so allow one step of rounding.
            assertEquals("${palette.id} hairline", 0.10f, palette.hairline.alpha, 0.01f)
            assertEquals("${palette.id} hairlineStrong", 0.20f, palette.hairlineStrong.alpha, 0.01f)
            assertEquals("${palette.id} outline", palette.outlineAlpha, palette.outline.alpha, 0.01f)
            assertTrue("${palette.id} outline alpha at least 40 percent", palette.outlineAlpha >= 0.40f)
            assertEquals("${palette.id} scrim", 0.80f, palette.scrim.alpha, 0.01f)
            assertEquals("${palette.id} sheet scrim", 0.70f, palette.sheetScrim.alpha, 0.01f)
            assertEquals("${palette.id} scrim colour", palette.background.red, palette.scrim.red, 0.001f)
        }
    }

    @Test
    fun tokensFollowTheActivePalette() {
        val dracula = DeckPalettes.Dracula
        DeckPaletteState.current = dracula
        assertEquals(dracula.background, DeckBackground)
        assertEquals(dracula.primary, DeckPrimary)
        assertEquals(dracula.accentLabel, DeckAccentLabel)
        assertEquals(dracula.text, DeckText)
        assertEquals(dracula.danger, DeckDanger)
        assertEquals(dracula.hairline, DeckHairline)
        assertEquals(dracula.outline, DeckOutline)
    }

    @Test
    fun tokensReturnToDeckWhenDeckIsActive() {
        DeckPaletteState.current = DeckPalettes.Nord
        DeckPaletteState.current = DeckPalettes.Deck
        assertEquals(argb(DeckPalettes.Deck.background), argb(DeckBackground))
        assertEquals(argb(DeckPalettes.Deck.primary), argb(DeckPrimary))
    }

    private fun argb(color: Color): Long {
        fun channel(value: Float): Long = (value * 255f).roundToInt().toLong()
        return (channel(color.alpha) shl 24) or
            (channel(color.red) shl 16) or
            (channel(color.green) shl 8) or
            channel(color.blue)
    }

    private fun relativeLuminance(color: Color): Double {
        fun linear(channel: Double): Double =
            if (channel <= 0.03928) channel / 12.92 else Math.pow((channel + 0.055) / 1.055, 2.4)
        return 0.2126 * linear(color.red.toDouble()) +
            0.7152 * linear(color.green.toDouble()) +
            0.0722 * linear(color.blue.toDouble())
    }
}
