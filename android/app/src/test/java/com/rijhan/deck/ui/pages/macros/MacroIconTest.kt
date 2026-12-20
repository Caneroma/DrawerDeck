package com.rijhan.deck.ui.pages.macros

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MacroIconTest {
    @Test
    fun hostIconIsShownAsWrittenWithoutSpecialCasing() {
        assertEquals("\uD83D\uDCBB", macroIconText("\uD83D\uDCBB", label = "Terminal", id = "terminal"))
        assertEquals(">||", macroIconText(">||", label = "Pause", id = "pause"))
        assertEquals("GIT", macroIconText(" GIT ", label = "Git", id = "git"))
    }

    @Test
    fun blankIconFallsBackToFirstLetterOfLabel() {
        assertEquals("B", macroIconText("", label = "backup", id = "b1"))
        assertEquals("B", macroIconText("   ", label = " backup ", id = "b1"))
    }

    @Test
    fun blankLabelFallsBackToFirstLetterOfId() {
        assertEquals("L", macroIconText("", label = "", id = "lock_screen"))
        assertEquals("L", macroIconText("  ", label = "  ", id = "lock_screen"))
    }

    @Test
    fun nothingToShowFallsBackToQuestionMark() {
        assertEquals("?", macroIconText("", label = "", id = ""))
    }

    @Test
    fun fallbackLetterKeepsWholeCodePoint() {
        assertEquals("\uD83D\uDE80", macroIconText("", label = "\uD83D\uDE80 launch", id = "x"))
    }

    @Test
    fun iconSizeIsDerivedFromKeySize() {
        assertEquals(35, macroIconSizeDp("A", keySizeDp = 84))
        assertEquals(42, macroIconSizeDp("A", keySizeDp = 100))
        assertEquals(50, macroIconSizeDp("A", keySizeDp = 120))
    }

    @Test
    fun longerIconsStepDownButStayReadable() {
        val key = 100
        val one = macroIconSizeDp("A", key)
        val two = macroIconSizeDp("AB", key)
        val three = macroIconSizeDp("ABC", key)
        val four = macroIconSizeDp("ABCD", key)
        assertTrue(one > two && two > three && three > four)
        assertTrue(four >= 20)
    }

    @Test
    fun asciiIconsUpToFourCharactersFitInsideTheKey() {
        // Old host icons such as ">||" and ">>" are up to 4 ASCII characters. At about 0.6 em per
        // character the text must stay inside 80% of the key width on every key size the grid uses.
        for (keySize in 84..120) {
            for (length in 1..4) {
                val icon = "W".repeat(length)
                val width = macroIconSizeDp(icon, keySize) * 0.6 * length
                assertTrue("length $length at key $keySize", width <= keySize * 0.8)
            }
        }
    }

    @Test
    fun iconSizeCountsCodePointsNotUtf16Units() {
        assertEquals(macroIconSizeDp("A", 100), macroIconSizeDp("\uD83D\uDCBB", 100))
    }

    @Test
    fun iconSizeNeverDropsBelowTenDp() {
        assertEquals(10, macroIconSizeDp("ABCD", keySizeDp = 1))
        assertEquals(10, macroIconSizeDp("", keySizeDp = 0))
    }
}
