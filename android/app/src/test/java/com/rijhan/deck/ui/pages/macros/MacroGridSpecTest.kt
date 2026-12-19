package com.rijhan.deck.ui.pages.macros

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MacroGridSpecTest {
    @Test
    fun phonePortraitGivesThreeColumnsWithKeysNearNinetyDp() {
        val spec = macroGridSpec(widthDp = 360, heightDp = 800, count = 12, gutterDp = 20)
        assertEquals(MacroGridSpec(columns = 3, keySizeDp = 100, gapDp = 10), spec)
    }

    @Test
    fun defaultGutterMatchesBriefValues() {
        val spec = macroGridSpec(widthDp = 360, heightDp = 800, count = 12)
        assertEquals(MacroGridSpec(columns = 3, keySizeDp = 102, gapDp = 10), spec)
    }

    @Test
    fun landscapeContentWidthGivesSevenColumns() {
        val spec = macroGridSpec(widthDp = 700, heightDp = 360, count = 20, gutterDp = 16)
        assertEquals(MacroGridSpec(columns = 7, keySizeDp = 86, gapDp = 10), spec)
    }

    @Test
    fun narrowPhoneStillKeepsThreeColumns() {
        val spec = macroGridSpec(widthDp = 320, heightDp = 640, count = 6, gutterDp = 20)
        assertEquals(MacroGridSpec(columns = 3, keySizeDp = 86, gapDp = 10), spec)
    }

    @Test
    fun singleMacroStillGetsNormalSizedKey() {
        val spec = macroGridSpec(widthDp = 360, heightDp = 800, count = 1, gutterDp = 20)
        assertEquals(3, spec.columns)
        assertTrue(spec.keySizeDp in 84..120)
    }

    @Test
    fun columnsCapAtEightAndKeysCapAtOneHundredTwentyDp() {
        val spec = macroGridSpec(widthDp = 2000, heightDp = 800, count = 40, gutterDp = 20)
        assertEquals(MacroGridSpec(columns = 8, keySizeDp = 120, gapDp = 10), spec)
    }

    @Test
    fun keysStayPositiveForDegenerateWidths() {
        val spec = macroGridSpec(widthDp = 0, heightDp = 0, count = 0)
        assertEquals(3, spec.columns)
        assertTrue(spec.keySizeDp >= 1)
    }

    @Test
    fun gridFitsInsideGuttersForEveryWidth() {
        for (width in 200..1200 step 7) {
            val spec = macroGridSpec(widthDp = width, heightDp = 800, count = 10, gutterDp = 20)
            val used = spec.columns * spec.keySizeDp + spec.gapDp * (spec.columns - 1)
            assertTrue("width $width used $used", used <= width - 40)
        }
    }

    @Test
    fun iconSizeShrinksForLongerText() {
        assertEquals(24, macroIconSizeDp(""))
        assertEquals(24, macroIconSizeDp("R"))
        assertEquals(24, macroIconSizeDp(">_"))
        assertEquals(18, macroIconSizeDp("GIT"))
        assertEquals(14, macroIconSizeDp("DEPLOY"))
    }

    @Test
    fun iconSizeCountsCodePointsNotUtf16Units() {
        assertEquals(24, macroIconSizeDp("\uD83D\uDCBB"))
    }
}
