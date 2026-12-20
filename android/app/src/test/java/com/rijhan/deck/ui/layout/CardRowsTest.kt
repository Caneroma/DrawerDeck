package com.rijhan.deck.ui.layout

import org.junit.Assert.assertEquals
import org.junit.Test

class CardRowsTest {
    @Test
    fun oneColumnPutsEveryCardInItsOwnRow() {
        assertEquals(listOf(listOf(0), listOf(1), listOf(2)), assignCardRows(listOf(1, 1, 1), columns = 1))
    }

    @Test
    fun twoColumnsPairCardsInOrder() {
        assertEquals(listOf(listOf(0, 1), listOf(2, 3)), assignCardRows(listOf(1, 1, 1, 1), columns = 2))
    }

    @Test
    fun twoColumnsLeaveAnOddCardAloneInTheLastRow() {
        assertEquals(listOf(listOf(0, 1), listOf(2)), assignCardRows(listOf(1, 1, 1), columns = 2))
    }

    @Test
    fun threeColumnsFillRowsOfThree() {
        assertEquals(listOf(listOf(0, 1, 2), listOf(3, 4)), assignCardRows(listOf(1, 1, 1, 1, 1), columns = 3))
    }

    @Test
    fun aWideCardTakesARowAndDoesNotShareItWithANarrowOne() {
        assertEquals(listOf(listOf(0), listOf(1), listOf(2)), assignCardRows(listOf(1, 2, 1), columns = 2))
    }

    @Test
    fun aFullWidthCardInThreeColumnsSitsAlone() {
        assertEquals(listOf(listOf(0), listOf(1, 2)), assignCardRows(listOf(3, 1, 1), columns = 3))
    }

    @Test
    fun cpuSpanningARowWithFewerThanThreeSectionsStaysAlone() {
        assertEquals(listOf(listOf(0), listOf(1)), assignCardRows(listOf(2, 1), columns = 2))
    }

    @Test
    fun spansWiderThanTheGridAreClampedToIt() {
        assertEquals(listOf(listOf(0), listOf(1, 2)), assignCardRows(listOf(5, 1, 1), columns = 2))
    }

    @Test
    fun nonPositiveSpansCountAsOneColumn() {
        assertEquals(listOf(listOf(0, 1)), assignCardRows(listOf(0, -2), columns = 2))
    }

    @Test
    fun emptyInputGivesNoRows() {
        assertEquals(emptyList<List<Int>>(), assignCardRows(emptyList(), columns = 2))
    }

    @Test
    fun nonPositiveColumnCountActsAsOne() {
        assertEquals(listOf(listOf(0), listOf(1)), assignCardRows(listOf(1, 1), columns = 0))
    }

    @Test
    fun clampedSpanKeepsAWidthBetweenOneAndTheColumnCount() {
        assertEquals(1, clampedSpan(0, columns = 3))
        assertEquals(2, clampedSpan(2, columns = 3))
        assertEquals(3, clampedSpan(9, columns = 3))
        assertEquals(1, clampedSpan(4, columns = 0))
    }
}
