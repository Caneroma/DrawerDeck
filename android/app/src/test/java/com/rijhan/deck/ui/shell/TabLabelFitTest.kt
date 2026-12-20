package com.rijhan.deck.ui.shell

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class TabLabelFitTest {
    private val defaultTitles = listOf("Touchpad", "Keyboard", "Macros", "Media", "Usage", "System")

    /** Slot widths for a bar with seven items: 320 dp scrolls at 64 dp, 360 dp and 411 dp share the bar. */
    private val slotWidths = listOf(64f, 51f, 58f)

    private fun widthOf(fit: TabLabelFit, fontScale: Float) =
        tabLabelWidthDp(fit.text, fit.sizeSp, fit.trackingSp, fontScale)

    @Test
    fun everyDefaultTitleShowsInFullInEverySlotAtNormalFontScale() {
        for (title in defaultTitles) {
            for (slot in slotWidths) {
                val fit = fitTabLabel(title, slot, fontScale = 1f)
                assertEquals("$title in $slot", title.uppercase(), fit.text)
                assertTrue("$title in $slot", widthOf(fit, 1f) <= slot)
            }
        }
    }

    @Test
    fun keyboardIsNotCutToAnEllipsisAt360dp() {
        val fit = fitTabLabel("Keyboard", slotWidthDp = 51f, fontScale = 1f)
        assertEquals("KEYBOARD", fit.text)
        assertEquals(9f, fit.sizeSp, 0.01f)
        assertEquals(0f, fit.trackingSp, 0.01f)
    }

    @Test
    fun largeFontScaleUsesTheShortNameBeforeClipping() {
        val fit = fitTabLabel("Keyboard", slotWidthDp = 51f, fontScale = 1.3f)
        assertEquals("KEYS", fit.text)
        assertTrue(widthOf(fit, 1.3f) <= 51f)
    }

    @Test
    fun aFullTitleThatFitsKeepsItsSizeAndTracking() {
        val fit = fitTabLabel("Macros", slotWidthDp = 64f, fontScale = 1f)
        assertEquals(TabLabelFit("MACROS", 10f, 0.3f), fit)
    }

    @Test
    fun aTitleWithoutAShortNameFallsBackToTheSmallestStep() {
        val fit = fitTabLabel("Usage", slotWidthDp = 10f, fontScale = 1f)
        assertEquals(TabLabelFit("USAGE", 9f, 0f), fit)
    }

    @Test
    fun aSelectedPageShowsItsLabel() {
        assertEquals(
            fitTabLabel("Media", 58f, 1f),
            tabLabelFor("Media", selected = true, labelled = true, slotWidthDp = 58f, fontScale = 1f),
        )
    }

    @Test
    fun anUnselectedPageShowsNoLabel() {
        assertEquals(null, tabLabelFor("Media", selected = false, labelled = true, slotWidthDp = 58f, fontScale = 1f))
    }

    @Test
    fun theSettingsItemIsIconOnlyEvenWhenSelectedAtAnySize() {
        for (slot in slotWidths + listOf(10f, 120f)) {
            for (scale in listOf(1f, 1.3f, 1.5f)) {
                assertEquals(
                    null,
                    tabLabelFor("Settings", selected = true, labelled = false, slotWidthDp = slot, fontScale = scale),
                )
            }
        }
    }
}
