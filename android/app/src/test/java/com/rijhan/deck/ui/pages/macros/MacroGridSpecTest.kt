package com.rijhan.deck.ui.pages.macros

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MacroGridSpecTest {
    private val gutter = 16
    private val gap = 10

    private fun usedWidth(spec: MacroGridSpec): Int =
        spec.columns * spec.keySizeDp + spec.gapDp * (spec.columns - 1)

    @Test
    fun portraitPhonesUseThreeColumnsAtEveryBriefWidth() {
        listOf(320, 360, 411).forEach { width ->
            assertEquals(
                "width $width",
                3,
                MacroGridSpec.columns(widthDp = width, heightDp = width * 2),
            )
        }
    }

    @Test
    fun tabletWidthsInPortraitUseFiveOrSixColumns() {
        assertEquals(5, MacroGridSpec.columns(widthDp = 600, heightDp = 1080))
        assertEquals(6, MacroGridSpec.columns(widthDp = 840, heightDp = 1512))
        assertEquals(6, MacroGridSpec.columns(widthDp = 1024, heightDp = 1843))
    }

    @Test
    fun landscapePhonesUseFiveOrSixColumns() {
        assertEquals(5, MacroGridSpec.columns(widthDp = 576, heightDp = 320))
        assertEquals(5, MacroGridSpec.columns(widthDp = 648, heightDp = 360))
        assertEquals(5, MacroGridSpec.columns(widthDp = 740, heightDp = 411))
        assertEquals(6, MacroGridSpec.columns(widthDp = 800, heightDp = 411))
    }

    @Test
    fun tabletLandscapeUsesSixColumns() {
        assertEquals(6, MacroGridSpec.columns(widthDp = 1080, heightDp = 600))
        assertEquals(6, MacroGridSpec.columns(widthDp = 1512, heightDp = 840))
        assertEquals(6, MacroGridSpec.columns(widthDp = 1843, heightDp = 1024))
    }

    @Test
    fun keysNeverGoBelowSixtyFourDpAtBriefWidthsInBothOrientations() {
        val cases = listOf(
            320 to 640, 360 to 780, 411 to 823, 600 to 1080, 840 to 1512, 1024 to 1843,
            576 to 320, 648 to 360, 740 to 411, 1080 to 600, 1512 to 840, 1843 to 1024,
        )
        cases.forEach { (width, height) ->
            val spec = macroGridSpec(widthDp = width, heightDp = height, gutterDp = gutter, gapDp = gap)
            assertTrue("$width x $height key ${spec.keySizeDp}", spec.keySizeDp >= 64)
            assertTrue("$width x $height", usedWidth(spec) <= width - 2 * gutter)
        }
    }

    @Test
    fun keysStayAtOrBelowOneHundredTwentyDpOnTablets() {
        val spec = macroGridSpec(widthDp = 2000, heightDp = 1200, gutterDp = 20)
        assertEquals(120, spec.keySizeDp)
        assertEquals(6, MacroGridSpec.columns(widthDp = 2000, heightDp = 1200))
    }

    @Test
    fun degenerateSizesKeepPositiveKeys() {
        val spec = macroGridSpec(widthDp = 0, heightDp = 0)
        assertEquals(3, spec.columns)
        assertTrue(spec.keySizeDp >= 1)
    }

    @Test
    fun gridFitsInsideGuttersForEveryWidth() {
        for (width in 200..1200 step 7) {
            val spec = macroGridSpec(widthDp = width, heightDp = width * 2, gutterDp = 20)
            assertTrue("width $width used ${usedWidth(spec)}", usedWidth(spec) <= width - 40)
        }
    }
}
