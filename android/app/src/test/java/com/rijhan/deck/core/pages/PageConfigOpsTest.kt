package com.rijhan.deck.core.pages

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PageConfigOpsTest {
    @Test
    fun defaultsHaveExactOrderAndFields() {
        val pages = PageConfigOps.defaults()
        assertEquals(
            listOf(
                PageConfig("usage", PageType.USAGE, "Usage"),
                PageConfig("macros", PageType.MACROS, "Macros"),
                PageConfig("media", PageType.MEDIA, "Media"),
                PageConfig("system", PageType.SYSTEM, "System"),
                PageConfig("touchpad", PageType.TOUCHPAD, "Touchpad"),
                PageConfig("keyboard", PageType.KEYBOARD, "Keyboard"),
            ),
            pages,
        )
    }

    @Test
    fun selectedOrDefaultPicksSelectedOrFirstPage() {
        val pages = PageConfigOps.defaults()
        assertEquals("system", PageConfigOps.selectedOrDefault(pages, "system")?.id)
        assertEquals("usage", PageConfigOps.selectedOrDefault(pages, null)?.id)
        assertEquals("usage", PageConfigOps.selectedOrDefault(pages, "unknown")?.id)

        val withoutUsage = pages.filter { it.id != "usage" }
        assertEquals("macros", PageConfigOps.selectedOrDefault(withoutUsage, "usage")?.id)
    }

    @Test
    fun selectedOrDefaultIsNullOnlyForAnEmptyList() {
        assertNull(PageConfigOps.selectedOrDefault(emptyList(), null))
        assertNull(PageConfigOps.selectedOrDefault(emptyList(), "usage"))
    }
}
