package com.rijhan.deck.ui.layout

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class DeckLayoutTest {
    @Test
    fun portraitPhoneIsPortraitAndNotCompact() {
        val layout = deckLayoutFor(360, 800)
        assertEquals(360, layout.widthDp)
        assertEquals(800, layout.heightDp)
        assertFalse(layout.isLandscape)
        assertFalse(layout.isCompactHeight)
    }

    @Test
    fun landscapePhoneIsLandscapeAndCompact() {
        val layout = deckLayoutFor(800, 360)
        assertTrue(layout.isLandscape)
        assertTrue(layout.isCompactHeight)
    }

    @Test
    fun largePortraitPhoneIsPortraitAndNotCompact() {
        val layout = deckLayoutFor(411, 891)
        assertFalse(layout.isLandscape)
        assertFalse(layout.isCompactHeight)
    }

    @Test
    fun largeLandscapePhoneIsLandscapeAndCompact() {
        val layout = deckLayoutFor(915, 412)
        assertTrue(layout.isLandscape)
        assertTrue(layout.isCompactHeight)
    }

    @Test
    fun squareWindowIsNotLandscape() {
        val layout = deckLayoutFor(600, 600)
        assertFalse(layout.isLandscape)
        assertFalse(layout.isCompactHeight)
    }

    @Test
    fun compactHeightStartsBelowFourHundredEighty() {
        assertTrue(deckLayoutFor(600, 479).isCompactHeight)
        assertFalse(deckLayoutFor(600, 480).isCompactHeight)
    }

    @Test
    fun tabsFitWhenTheirTotalIsWithinTheAvailableWidth() {
        assertTrue(tabsFitSideBySide(listOf(100, 100, 100), 300))
        assertFalse(tabsFitSideBySide(listOf(100, 100, 101), 300))
    }

    @Test
    fun noTabsAlwaysFit() {
        assertTrue(tabsFitSideBySide(emptyList(), 0))
    }

    @Test
    fun fiveDefaultTabsFitAt360dp() {
        // Widest default label (KEYBOARD) at 10sp Mono is about 58dp. Five equal slots fit 360dp.
        assertTrue(tabsFitSideBySide(List(5) { 58 }, 360))
        assertFalse(tabsFitSideBySide(List(5) { 73 }, 360))
    }

    @Test
    fun scrollTargetCentresSelectedTab() {
        // Tab at 400..500 in a 300 viewport over 1000 content: centred at 450 - 150 = 300.
        assertEquals(300, tabScrollTarget(tabStartPx = 400, tabWidthPx = 100, viewportPx = 300, contentPx = 1000))
    }

    @Test
    fun scrollTargetClampsToStartAndEnd() {
        assertEquals(0, tabScrollTarget(tabStartPx = 0, tabWidthPx = 80, viewportPx = 300, contentPx = 1000))
        assertEquals(700, tabScrollTarget(tabStartPx = 950, tabWidthPx = 50, viewportPx = 300, contentPx = 1000))
    }

    @Test
    fun scrollTargetIsZeroWhenContentFitsViewport() {
        assertEquals(0, tabScrollTarget(tabStartPx = 120, tabWidthPx = 80, viewportPx = 360, contentPx = 300))
    }
}
