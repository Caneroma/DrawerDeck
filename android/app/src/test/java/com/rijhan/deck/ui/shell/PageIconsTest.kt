package com.rijhan.deck.ui.shell

import com.rijhan.deck.R
import com.rijhan.deck.core.pages.PageType
import org.junit.Assert.assertEquals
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
    fun sixMainPageTypesUseDistinctIcons() {
        val main = listOf(
            PageType.USAGE,
            PageType.MACROS,
            PageType.MEDIA,
            PageType.SYSTEM,
            PageType.TOUCHPAD,
            PageType.KEYBOARD,
        )
        val ids = main.map(::pageIconRes)
        assertEquals(ids.size, ids.toSet().size)
    }

    @Test
    fun mediaPageUsesTheMediaTabIcon() {
        assertEquals(R.drawable.ic_tab_media, pageIconRes(PageType.MEDIA))
    }
}
