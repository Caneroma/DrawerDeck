package com.rijhan.deck.ui.theme

import androidx.compose.ui.graphics.Color
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.pow

class ContrastTest {
    @Test
    fun textTokensReadOnInkAndSurfaces() {
        val backgrounds = listOf(DeckBackground, DeckSurface, DeckSurfaceRaised)
        val texts = listOf(DeckText, DeckMuted, DeckFaintMuted)
        for (text in texts) {
            for (background in backgrounds) {
                assertAtLeast(4.5, text, background, "text on surface")
            }
        }
    }

    @Test
    fun accentReadsOnInkAndSurface() {
        assertAtLeast(4.5, DeckPrimary, DeckBackground, "accent on background")
        assertAtLeast(4.5, DeckPrimary, DeckSurface, "accent on surface")
    }

    @Test
    fun onPrimaryReadsOnAccent() {
        assertAtLeast(4.5, DeckOnPrimary, DeckPrimary, "on-accent on accent")
    }

    @Test
    fun outlineReachesNonTextContrastOnBackgroundSurfaceAndRaised() {
        val surfaces = mapOf(
            "background" to DeckBackground,
            "surface" to DeckSurface,
            "raised" to DeckSurfaceRaised,
        )
        for ((name, surface) in surfaces) {
            assertAtLeast(3.0, DeckOutlineOnSurface(surface), surface, "outline on $name")
        }
    }

    @Test
    fun lowEmphasisLabelsReadOnRaisedFill() {
        assertAtLeast(4.5, DeckPrimary, DeckSurfaceRaised, "accent label on raised")
        assertAtLeast(4.5, DeckDanger, DeckSurfaceRaised, "danger label on raised")
        assertAtLeast(4.5, DeckText, DeckSurfaceRaised, "neutral label on raised")
    }

    @Test
    fun neutralLabelReadsOnPressedFill() {
        assertAtLeast(4.5, DeckText, DeckSurfaceHighest, "neutral label on pressed fill")
    }

    @Test
    fun semanticTonesReadOnSurface() {
        assertAtLeast(4.5, DeckSuccess, DeckSurface, "success on surface")
        assertAtLeast(4.5, DeckWarning, DeckSurface, "warning on surface")
        assertAtLeast(4.5, DeckDanger, DeckSurface, "danger on surface")
        assertAtLeast(4.5, DeckInfo, DeckSurface, "info on surface")
    }

    @Test
    fun contrastRatioMatchesWcagReferencePoints() {
        val black = Color(0xFF000000)
        val white = Color(0xFFFFFFFF)
        assertTrue(kotlin.math.abs(contrastRatio(white, black) - 21.0) < 0.01)
        assertTrue(kotlin.math.abs(contrastRatio(black, black) - 1.0) < 0.01)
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
