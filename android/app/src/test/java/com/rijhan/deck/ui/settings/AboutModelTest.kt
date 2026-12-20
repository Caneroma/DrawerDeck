package com.rijhan.deck.ui.settings

import org.junit.Assert.assertEquals
import org.junit.Test

class AboutModelTest {
    @Test
    fun versionTextShowsTheInstalledVersion() {
        assertEquals("0.1.0", aboutVersionText("0.1.0"))
    }

    @Test
    fun versionTextTrimsAndFallsBackWhenUnreadable() {
        assertEquals("0.1.0", aboutVersionText("  0.1.0 "))
        assertEquals("Unavailable", aboutVersionText(""))
        assertEquals("Unavailable", aboutVersionText("   "))
    }
}
