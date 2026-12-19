package com.rijhan.deck.ui.layout

import org.junit.Assert.assertEquals
import org.junit.Test

class ColumnsTest {
    @Test
    fun phoneWidthsFitOneColumn() {
        assertEquals(1, columnsFor(360, 320))
        assertEquals(1, columnsFor(320, 320))
    }

    @Test
    fun phoneContentWidthKeepsSmallTilesTwoUp() {
        assertEquals(2, columnsFor(320, 150))
    }

    @Test
    fun landscapeWidthFitsTwoColumns() {
        assertEquals(2, columnsFor(700, 320))
    }

    @Test
    fun providerCardsUseTwoColumnsInLandscapePhone() {
        // Usage cards use a 300dp minimum: 792dp landscape minus rail and gutters.
        assertEquals(2, columnsFor(640, 300))
        assertEquals(1, columnsFor(340, 300))
    }

    @Test
    fun systemCardsUseTwoColumnsInLandscapePhoneAndOneInPortrait() {
        assertEquals(2, columnsFor(664, 300))
        assertEquals(1, columnsFor(320, 300))
        assertEquals(3, columnsFor(900, 300))
    }

    @Test
    fun wideWidthFitsThreeColumns() {
        assertEquals(3, columnsFor(1000, 320))
    }

    @Test
    fun columnsNeverExceedThree() {
        assertEquals(3, columnsFor(1400, 320))
    }

    @Test
    fun zeroOrNegativeWidthGivesOneColumn() {
        assertEquals(1, columnsFor(0, 320))
        assertEquals(1, columnsFor(-50, 320))
    }

    @Test
    fun nonPositiveMinCardDoesNotCrash() {
        assertEquals(1, columnsFor(700, 0))
        assertEquals(1, columnsFor(700, -10))
    }
}
