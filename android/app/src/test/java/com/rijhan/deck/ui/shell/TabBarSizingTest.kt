package com.rijhan.deck.ui.shell

import com.rijhan.deck.ui.layout.TAB_SCROLL_WIDTH_DP
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TabBarSizingTest {
    // Six PC pages plus the Settings item is the largest bar a phone shows.
    private val sevenItems = 7

    @Test
    fun sevenItemsAt320dpScrollBecauseEqualShareWouldBeUnderTheTarget() {
        val sizing = tabBarSizing(sevenItems, 320)
        assertTrue(sizing.scrolls)
        assertEquals(TAB_SCROLL_WIDTH_DP, sizing.itemWidthDp)
    }

    @Test
    fun sevenItemsAt360dpShareTheBarAndStayAtLeast48dp() {
        val sizing = tabBarSizing(sevenItems, 360)
        assertFalse(sizing.scrolls)
        assertEquals(51, sizing.itemWidthDp)
    }

    @Test
    fun sevenItemsAt411dpShareTheBar() {
        val sizing = tabBarSizing(sevenItems, 411)
        assertFalse(sizing.scrolls)
        assertEquals(58, sizing.itemWidthDp)
    }

    @Test
    fun sevenItemsAt600dpShareTheBar() {
        val sizing = tabBarSizing(sevenItems, 600)
        assertFalse(sizing.scrolls)
        assertEquals(85, sizing.itemWidthDp)
    }

    @Test
    fun everyItemIsAtLeast48dpAtEveryWidthFrom320To600() {
        for (width in 320..600) {
            for (count in 1..sevenItems) {
                val sizing = tabBarSizing(count, width)
                assertTrue("count $count at ${width}dp", sizing.itemWidthDp >= TAB_TARGET_MIN_DP)
            }
        }
    }

    @Test
    fun equalShareIsExactlyTheTargetAtTheBoundary() {
        assertFalse(tabBarSizing(sevenItems, sevenItems * TAB_TARGET_MIN_DP).scrolls)
        assertTrue(tabBarSizing(sevenItems, sevenItems * TAB_TARGET_MIN_DP - 1).scrolls)
    }

    @Test
    fun noItemsMeansNoWidth() {
        assertEquals(TabBarSizing(scrolls = false, itemWidthDp = 0, settingsWidthDp = 0), tabBarSizing(0, 360))
    }

    @Test
    fun settingsKeepsItsWidthWhenThePagesScroll() {
        for (width in 280..320) {
            val sizing = tabBarSizing(sevenItems, width)
            assertTrue(sizing.scrolls)
            assertEquals(TAB_SCROLL_WIDTH_DP, sizing.settingsWidthDp)
        }
    }

    @Test
    fun settingsSharesTheWidthWhenEverythingFits() {
        val sizing = tabBarSizing(sevenItems, 360)
        assertEquals(sizing.itemWidthDp, sizing.settingsWidthDp)
    }

    @Test
    fun settingsIsNeverNarrowerThanTheTargetMinimum() {
        for (width in 280..600) {
            for (count in 1..sevenItems) {
                val sizing = tabBarSizing(count, width)
                assertTrue("count $count at ${width}dp", sizing.settingsWidthDp >= TAB_TARGET_MIN_DP)
            }
        }
    }
}
