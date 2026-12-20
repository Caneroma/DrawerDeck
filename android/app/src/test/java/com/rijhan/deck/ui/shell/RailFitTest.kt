package com.rijhan.deck.ui.shell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RailFitTest {
    @Test
    fun pageAreaLeavesRoomForSettingsDividerAndPadding() {
        // 360 - 2 * 8 padding - 48 Settings - 1 divider
        assertEquals(295, railFit(360, pageCount = 6).pageAreaDp)
    }

    @Test
    fun fiveItemsFitAt320dpButSixAndSevenScroll() {
        assertFalse(railFit(320, pageCount = 5).pagesScroll)
        assertTrue(railFit(320, pageCount = 6).pagesScroll)
        assertTrue(railFit(320, pageCount = 7).pagesScroll)
    }

    @Test
    fun sixItemsAt360dpFitWithoutScrolling() {
        assertFalse(railFit(360, pageCount = 5).pagesScroll)
        assertFalse(railFit(360, pageCount = 6).pagesScroll)
        assertTrue(railFit(360, pageCount = 7).pagesScroll)
    }

    @Test
    fun sevenItemsAt411dpFit() {
        assertFalse(railFit(411, pageCount = 5).pagesScroll)
        assertFalse(railFit(411, pageCount = 6).pagesScroll)
        assertFalse(railFit(411, pageCount = 7).pagesScroll)
    }

    @Test
    fun everythingFitsAt600dp() {
        assertFalse(railFit(600, pageCount = 5).pagesScroll)
        assertFalse(railFit(600, pageCount = 6).pagesScroll)
        assertFalse(railFit(600, pageCount = 7).pagesScroll)
    }

    @Test
    fun aMeasuredLandscapeRailOfAbout310dpScrollsTheSixPages() {
        // The OnePlus in landscape after the status bar and gesture inset: five pages show, the sixth must scroll.
        assertTrue(railFit(310, pageCount = 6).pagesScroll)
    }

    @Test
    fun aRailTooShortForSettingsAloneGivesNoPageArea() {
        val fit = railFit(40, pageCount = 6)
        assertEquals(0, fit.pageAreaDp)
        assertTrue(fit.pagesScroll)
    }
}
