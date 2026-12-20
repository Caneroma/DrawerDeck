package com.rijhan.deck.ui.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.pow

/**
 * Every built-in palette must pass these rules. A failure names the palette id,
 * so a value can be fixed in Palettes.kt without guessing.
 */
class ContrastTest {
    @Test
    fun textMutedAndFaintReadOnBackgroundSurfaceAndRaised() {
        forEachPalette { p ->
            for (text in listOf(p.text, p.muted, p.faint)) {
                for (background in listOf(p.background, p.surface, p.raised)) {
                    assertAtLeast(4.5, text, background, "${p.id}: text on surface")
                }
            }
        }
    }

    @Test
    fun accentReadsOnBackgroundAndSurface() {
        forEachPalette { p ->
            assertAtLeast(4.5, p.primary, p.background, "${p.id}: accent on background")
            assertAtLeast(4.5, p.primary, p.surface, "${p.id}: accent on surface")
        }
    }

    @Test
    fun volumeWheelMarkerReadsOnTheRaisedFillInEveryPalette() {
        // The centre marker of the volume wheel is a line, so it needs 3:1 rather than text contrast.
        forEachPalette { p ->
            assertAtLeast(3.0, p.primary, p.raised, "${p.id}: wheel marker on raised")
        }
    }

    @Test
    fun onAccentReadsOnAccent() {
        forEachPalette { p ->
            assertAtLeast(4.5, p.onPrimary, p.primary, "${p.id}: on-accent on accent")
        }
    }

    @Test
    fun semanticTonesReadOnSurface() {
        forEachPalette { p ->
            assertAtLeast(4.5, p.success, p.surface, "${p.id}: success on surface")
            assertAtLeast(4.5, p.warning, p.surface, "${p.id}: warning on surface")
            assertAtLeast(4.5, p.danger, p.surface, "${p.id}: danger on surface")
            assertAtLeast(4.5, p.info, p.surface, "${p.id}: info on surface")
        }
    }

    @Test
    fun outlineReachesNonTextContrastOnBackgroundSurfaceAndRaised() {
        forEachPalette { p ->
            for ((name, surface) in listOf("background" to p.background, "surface" to p.surface, "raised" to p.raised)) {
                val outline = p.outline.compositeOver(surface)
                assertAtLeast(3.0, outline, surface, "${p.id}: outline on $name")
            }
        }
    }

    @Test
    fun highestIsDistinguishableFromRaised() {
        forEachPalette { p ->
            val ratio = contrastRatio(p.highest, p.raised)
            assertTrue("${p.id}: highest on raised ratio ${"%.2f".format(ratio)} is below 1.1", ratio >= 1.1)
        }
    }

    @Test
    fun labelsOnRaisedFillReadInEveryPalette() {
        forEachPalette { p ->
            assertAtLeast(4.5, p.danger, p.raised, "${p.id}: danger label on raised")
            assertAtLeast(4.5, p.text, p.raised, "${p.id}: neutral label on raised")
        }
    }

    @Test
    fun neutralLabelReadsOnPressedFillInEveryPalette() {
        forEachPalette { p ->
            assertAtLeast(4.5, p.text, p.highest, "${p.id}: neutral label on pressed fill")
        }
    }

    @Test
    fun accentLabelReadsOnBackgroundSurfaceAndRaised() {
        forEachPalette { p ->
            for ((name, fill) in listOf("background" to p.background, "surface" to p.surface, "raised" to p.raised)) {
                assertAtLeast(4.5, p.accentLabel, fill, "${p.id}: accent label on $name")
            }
        }
    }

    @Test
    fun openDeckCreamMarkAndLockupReadAtSevenToOneOnBackgroundAndSurface() {
        // The mark and lockup PNGs are cream on transparent, so they inherit the page fill.
        val openDeckCream = Color(0xFFF2EFE5)
        forEachPalette { p ->
            for ((name, fill) in listOf("background" to p.background, "surface" to p.surface)) {
                assertAtLeast(7.0, openDeckCream, fill, "${p.id}: Open Deck cream on $name")
            }
        }
    }

    @Test
    fun themeDropdownLabelsReadOnRaisedFillInEveryPalette() {
        // The colour theme dropdown is drawn on the raised fill: entry names, the caption on the
        // settings row, the check mark, and the swatch rings (outline).
        forEachPalette { p ->
            assertAtLeast(4.5, p.text, p.raised, "${p.id}: dropdown entry name on raised")
            assertAtLeast(4.5, p.muted, p.raised, "${p.id}: dropdown caption on raised")
            assertAtLeast(4.5, p.accentLabel, p.raised, "${p.id}: dropdown check on raised")
            assertAtLeast(3.0, p.outline.compositeOver(p.raised), p.raised, "${p.id}: swatch ring on raised")
        }
    }

    @Test
    fun accentLabelIsThePrimaryWhenThePrimaryAlreadyPasses() {
        forEachPalette { p ->
            val primaryPasses = listOf(p.background, p.surface, p.raised).all { contrastRatio(p.primary, it) >= 4.5 }
            if (primaryPasses) {
                assertEquals("${p.id}: accent label equals primary", p.primary, p.accentLabel)
            }
        }
        assertEquals(DeckPalettes.Deck.primary, DeckPalettes.Deck.accentLabel)
    }

    @Test
    fun contrastRatioMatchesWcagReferencePoints() {
        val black = Color(0xFF000000)
        val white = Color(0xFFFFFFFF)
        assertEquals(21.0, contrastRatio(white, black), 0.01)
        assertEquals(1.0, contrastRatio(black, black), 0.01)
    }

    private fun forEachPalette(check: (DeckPalette) -> Unit) {
        for (palette in DeckPalettes.all) {
            check(palette)
        }
    }

    private fun assertAtLeast(minimum: Double, foreground: Color, background: Color, label: String) {
        val ratio = contrastRatio(foreground, background)
        assertTrue("$label: ratio ${"%.2f".format(ratio)} is below $minimum", ratio >= minimum)
    }

    private fun contrastRatio(a: Color, b: Color): Double {
        val lighter = maxOf(relativeLuminance(a), relativeLuminance(b))
        val darker = minOf(relativeLuminance(a), relativeLuminance(b))
        return (lighter + 0.05) / (darker + 0.05)
    }

    private fun relativeLuminance(color: Color): Double =
        0.2126 * linear(color.red.toDouble()) +
            0.7152 * linear(color.green.toDouble()) +
            0.0722 * linear(color.blue.toDouble())

    private fun linear(channel: Double): Double =
        if (channel <= 0.03928) channel / 12.92 else ((channel + 0.055) / 1.055).pow(2.4)
}
