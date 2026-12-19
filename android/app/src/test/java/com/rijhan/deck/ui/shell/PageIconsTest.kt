package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.pages.PageType
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class PageIconsTest {
    @Test
    fun everyPageTypeHasANonZeroIcon() {
        PageType.entries.forEach { type ->
            assertTrue("missing icon for $type", pageIconRes(type) != 0)
        }
    }

    @Test
    fun fiveMainPageTypesUseDistinctIcons() {
        val main = listOf(
            PageType.USAGE,
            PageType.MACROS,
            PageType.SYSTEM,
            PageType.TOUCHPAD,
            PageType.KEYBOARD,
        )
        val ids = main.map(::pageIconRes)
        assertEquals(ids.size, ids.toSet().size)
    }

    @Test
    fun macroGroupIconDiffersFromMacrosIcon() {
        assertNotEquals(pageIconRes(PageType.MACRO_GROUP), pageIconRes(PageType.MACROS))
    }
}
