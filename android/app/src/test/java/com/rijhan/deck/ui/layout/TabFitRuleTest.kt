package com.rijhan.deck.ui.layout

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TabFitRuleTest {
    @Test
    fun fiveTabsFitAt360dp() {
        assertTrue(tabsFitEqualWeight(tabCount = 5, availableDp = 360))
    }

    @Test
    fun sixTabsFitAt360dp() {
        // Six tabs at the 56 dp minimum take 336 dp, which fits a 360 dp phone without scrolling.
        assertTrue(tabsFitEqualWeight(tabCount = 6, availableDp = 360))
        assertEquals(336, 6 * TAB_EQUAL_MIN_DP)
    }

    @Test
    fun sevenTabsScrollAt360dp() {
        assertFalse(tabsFitEqualWeight(tabCount = 7, availableDp = 360))
    }

    @Test
    fun sevenTabsFitAt800dp() {
        assertTrue(tabsFitEqualWeight(tabCount = 7, availableDp = 800))
    }

    @Test
    fun exactlyAtMinimumWidthFits() {
        assertTrue(tabsFitEqualWeight(tabCount = 5, availableDp = 5 * TAB_EQUAL_MIN_DP))
        assertFalse(tabsFitEqualWeight(tabCount = 5, availableDp = 5 * TAB_EQUAL_MIN_DP - 1))
    }
}
