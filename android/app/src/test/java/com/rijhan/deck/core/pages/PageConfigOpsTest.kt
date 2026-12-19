package com.rijhan.deck.core.pages

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class PageConfigOpsTest {
    @Test
    fun defaultsHaveExactOrderAndFields() {
        val pages = PageConfigOps.defaults()
        assertEquals(
            listOf(
                PageConfig("usage", PageType.USAGE, "Usage"),
                PageConfig("macros", PageType.MACROS, "Macros"),
                PageConfig("system", PageType.SYSTEM, "System"),
                PageConfig("touchpad", PageType.TOUCHPAD, "Touchpad"),
                PageConfig("keyboard", PageType.KEYBOARD, "Keyboard"),
            ),
            pages,
        )
        assertTrue(pages.all { it.visible })
        assertTrue(pages.all { it.group == null })
    }

    @Test
    fun moveDownAndUpSwapWithNeighbors() {
        val pages = PageConfigOps.defaults()
        val down = PageConfigOps.move(pages, "usage", 1)
        assertEquals(listOf("macros", "usage", "system", "touchpad", "keyboard"), down.map { it.id })

        val up = PageConfigOps.move(pages, "system", -1)
        assertEquals(listOf("usage", "system", "macros", "touchpad", "keyboard"), up.map { it.id })

        val middleDown = PageConfigOps.move(pages, "macros", 1)
        assertEquals(listOf("usage", "system", "macros", "touchpad", "keyboard"), middleDown.map { it.id })

        val middleUp = PageConfigOps.move(pages, "touchpad", -1)
        assertEquals(listOf("usage", "macros", "touchpad", "system", "keyboard"), middleUp.map { it.id })
    }

    @Test
    fun movePreservesInputAndHandlesEndsAndUnknown() {
        val pages = PageConfigOps.defaults()
        val snapshot = pages.toList()

        assertSame(pages, PageConfigOps.move(pages, "usage", -1))
        assertSame(pages, PageConfigOps.move(pages, "keyboard", 1))
        assertSame(pages, PageConfigOps.move(pages, "missing", 1))

        val farDown = PageConfigOps.move(pages, "usage", 99)
        assertEquals(listOf("macros", "system", "touchpad", "keyboard", "usage"), farDown.map { it.id })
        val farUp = PageConfigOps.move(pages, "keyboard", -99)
        assertEquals(listOf("keyboard", "usage", "macros", "system", "touchpad"), farUp.map { it.id })

        assertEquals(snapshot, pages)
        assertEquals("usage", pages.first().id)
    }

    @Test
    fun setVisibleHidesShowsAndIgnoresUnknownOrNoOp() {
        val pages = PageConfigOps.defaults()
        val hidden = PageConfigOps.setVisible(pages, "system", false)
        assertFalse(hidden.first { it.id == "system" }.visible)
        assertTrue(pages.first { it.id == "system" }.visible)

        val shown = PageConfigOps.setVisible(hidden, "system", true)
        assertEquals(pages, shown)

        assertSame(pages, PageConfigOps.setVisible(pages, "system", true))
        assertSame(pages, PageConfigOps.setVisible(pages, "nope", false))
    }

    @Test
    fun setVisibleRefusesHidingLastVisiblePage() {
        var pages = PageConfigOps.defaults()
        for (id in listOf("usage", "macros", "system", "touchpad")) {
            pages = PageConfigOps.setVisible(pages, id, false)
        }
        assertEquals(listOf("keyboard"), PageConfigOps.visible(pages).map { it.id })

        val refused = PageConfigOps.setVisible(pages, "keyboard", false)
        assertSame(pages, refused)
        assertEquals(listOf("keyboard"), PageConfigOps.visible(refused).map { it.id })

        // Hiding an already hidden page stays a no-op; showing the last visible is allowed.
        assertSame(pages, PageConfigOps.setVisible(pages, "usage", false))
        assertSame(pages, PageConfigOps.setVisible(pages, "keyboard", true))
    }

    @Test
    fun addMacroPageNormalizesTitleAndGroup() {
        val pages = PageConfigOps.defaults()

        val blank = PageConfigOps.addMacroPage(pages, "   ", null, id = "p1")
        val blankPage = blank.last()
        assertEquals("p1", blankPage.id)
        assertEquals(PageType.MACRO_GROUP, blankPage.type)
        assertEquals("Macros", blankPage.title)
        assertTrue(blankPage.visible)
        assertNull(blankPage.group)
        assertEquals(pages, blank.dropLast(1))

        val withGroup = PageConfigOps.addMacroPage(pages, " ", "  Daily  ", id = "p2")
        assertEquals("Daily", withGroup.last().title)
        assertEquals("Daily", withGroup.last().group)

        val whitespaceGroup = PageConfigOps.addMacroPage(pages, "", "   ", id = "p3")
        assertNull(whitespaceGroup.last().group)
        assertEquals("Macros", whitespaceGroup.last().title)

        val trimmed = PageConfigOps.addMacroPage(pages, "  Morning  ", "  Work  ", id = "p4")
        assertEquals("Morning", trimmed.last().title)
        assertEquals("Work", trimmed.last().group)
    }

    @Test
    fun addMacroPageTruncatesTitleTo24Chars() {
        val pages = PageConfigOps.defaults()
        val longTitle = "123456789012345678901234567890"
        val added = PageConfigOps.addMacroPage(pages, " $longTitle ", null, id = "long")
        assertEquals(longTitle.take(24), added.last().title)
        assertEquals(24, added.last().title.length)

        val exact = "x".repeat(24)
        assertEquals(exact, PageConfigOps.addMacroPage(pages, exact, null, id = "e").last().title)

        // Long group names used as fallback title are truncated too.
        val longGroup = "g".repeat(30)
        val fallback = PageConfigOps.addMacroPage(pages, " ", longGroup, id = "g").last()
        assertEquals(longGroup.take(24), fallback.title)
        assertEquals(longGroup, fallback.group)
    }

    @Test
    fun addMacroPageGeneratesUniqueIdsWhenNotProvided() {
        val pages = PageConfigOps.defaults()
        val a = PageConfigOps.addMacroPage(pages, "A", null).last()
        val b = PageConfigOps.addMacroPage(pages, "B", null).last()
        assertNotEquals(a.id, b.id)
        assertTrue(a.id.isNotBlank())
        assertTrue(b.id.isNotBlank())
        assertTrue(a.visible && b.visible)
    }

    @Test
    fun removeOnlyRemovesCustomMacroPages() {
        val pages = PageConfigOps.defaults()
        for (id in listOf("usage", "macros", "system", "touchpad", "keyboard")) {
            assertSame(pages, PageConfigOps.remove(pages, id))
        }
        assertSame(pages, PageConfigOps.remove(pages, "missing"))

        val withCustom = PageConfigOps.addMacroPage(pages, "Work", "Work", id = "custom")
        val removed = PageConfigOps.remove(withCustom, "custom")
        assertEquals(pages, removed)
        assertSame(withCustom, PageConfigOps.remove(withCustom, "nope"))
        assertSame(withCustom, PageConfigOps.remove(withCustom, "usage"))
    }

    @Test
    fun visibleFiltersAndPreservesOrder() {
        val pages = PageConfigOps.defaults()
            .map { if (it.id == "system" || it.id == "touchpad") it.copy(visible = false) else it }
        assertEquals(listOf("usage", "macros", "keyboard"), PageConfigOps.visible(pages).map { it.id })
    }

    @Test
    fun selectedOrDefaultPicksSelectedVisibleOrFirstVisible() {
        val pages = PageConfigOps.defaults()
        assertEquals("system", PageConfigOps.selectedOrDefault(pages, "system")?.id)
        assertEquals("usage", PageConfigOps.selectedOrDefault(pages, null)?.id)
        assertEquals("usage", PageConfigOps.selectedOrDefault(pages, "unknown")?.id)

        val hidden = PageConfigOps.setVisible(pages, "usage", false)
        assertEquals("macros", PageConfigOps.selectedOrDefault(hidden, "usage")?.id)
        assertEquals("system", PageConfigOps.selectedOrDefault(hidden, "system")?.id)

        val removedSelection = PageConfigOps.selectedOrDefault(
            PageConfigOps.addMacroPage(pages, "Extra", null, id = "extra"),
            "gone",
        )
        assertEquals("usage", removedSelection?.id)

        val reordered = PageConfigOps.move(pages, "keyboard", -99)
        assertEquals("keyboard", PageConfigOps.selectedOrDefault(reordered, null)?.id)
    }

    @Test
    fun selectedOrDefaultReturnsNullOnlyWhenNoneVisible() {
        // Ops refuse to hide the last page, but a decoded/persisted list could contain none visible.
        val allHidden = PageConfigOps.defaults().map { it.copy(visible = false) }
        assertNull(PageConfigOps.selectedOrDefault(allHidden, "usage"))
        assertNull(PageConfigOps.selectedOrDefault(emptyList(), null))
    }

    @Test
    fun encodeDecodeRoundTripPreservesDefaultsAndCustomPages() {
        val pages = PageConfigOps.defaults()
            .map { if (it.id == "touchpad") it.copy(visible = false) else it }
            .let { PageConfigOps.move(it, "keyboard", -1) }
            .let { PageConfigOps.addMacroPage(it, "  Work  ", "  Daily ", id = "custom-1") }
            .let { PageConfigOps.addMacroPage(it, "", null, id = "custom-2") }
        val encoded = PageConfigOps.encode(pages)
        val decoded = PageConfigOps.decode(encoded)
        assertEquals(pages, decoded)
        assertEquals("keyboard", decoded[3].id)
        assertEquals("custom-1", decoded[decoded.lastIndex - 1].id)
        assertEquals("Work", decoded[decoded.lastIndex - 1].title)
        assertEquals("Daily", decoded[decoded.lastIndex - 1].group)
        assertEquals("custom-2", decoded.last().id)
        assertEquals("Macros", decoded.last().title)
        assertFalse(decoded.first { it.id == "touchpad" }.visible)
    }

    @Test
    fun decodeFallsBackToDefaultsForAbsentBlankCorruptUnknownOrEmpty() {
        val defaults = PageConfigOps.defaults()
        assertEquals(defaults, PageConfigOps.decode(null))
        assertEquals(defaults, PageConfigOps.decode(""))
        assertEquals(defaults, PageConfigOps.decode("   "))
        assertEquals(defaults, PageConfigOps.decode("not json"))
        assertEquals(defaults, PageConfigOps.decode("""{"not":"a list"}"""))
        assertEquals(defaults, PageConfigOps.decode("[]"))
        assertEquals(
            defaults,
            PageConfigOps.decode(
                """[{"id":"a","type":"NOPE","title":"Bad","visible":true}]""",
            ),
        )
    }

    @Test
    fun decodeIgnoresUnknownKeys() {
        val raw = """[
            {"id":"usage","type":"USAGE","title":"Usage","visible":true,"extra":"ignored"},
            {"id":"custom","type":"MACRO_GROUP","title":"Work","visible":true,"group":"Work","future":1}
        ]"""
        val decoded = PageConfigOps.decode(raw)
        assertEquals(2, decoded.size)
        assertEquals(PageType.USAGE, decoded[0].type)
        assertEquals("Work", decoded[1].group)
        assertNull(decoded[0].group)
    }
}
