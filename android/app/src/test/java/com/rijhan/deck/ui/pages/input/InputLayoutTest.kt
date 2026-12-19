package com.rijhan.deck.ui.pages.input

import org.junit.Assert.assertEquals
import org.junit.Test

class InputLayoutTest {
    @Test
    fun landscapeWindowPutsButtonsBesideThePad() {
        assertEquals(TouchpadArrangement.PadAndSideButtons, touchpadArrangement(800, 360))
    }

    @Test
    fun portraitWindowPutsButtonsBelowThePad() {
        assertEquals(TouchpadArrangement.PadAboveButtons, touchpadArrangement(360, 800))
    }

    @Test
    fun squareWindowKeepsButtonsAboveThePad() {
        assertEquals(TouchpadArrangement.PadAboveButtons, touchpadArrangement(600, 600))
    }

    @Test
    fun keyGridHasThreeColumnsBelowFourEightyWide() {
        assertEquals(3, keyGridColumns(0))
        assertEquals(3, keyGridColumns(320))
        assertEquals(3, keyGridColumns(479))
    }

    @Test
    fun keyGridHasFourColumnsFromFourEightyToSevenNineteen() {
        assertEquals(4, keyGridColumns(480))
        assertEquals(4, keyGridColumns(600))
        assertEquals(4, keyGridColumns(719))
    }

    @Test
    fun keyGridHasSixColumnsFromSevenTwentyUp() {
        assertEquals(6, keyGridColumns(720))
        assertEquals(6, keyGridColumns(1200))
    }
}
