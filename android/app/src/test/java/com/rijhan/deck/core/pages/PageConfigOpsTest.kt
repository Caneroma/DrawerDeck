package com.rijhan.deck.core.pages

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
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
                PageConfig("media", PageType.MEDIA, "Media"),
                PageConfig("system", PageType.SYSTEM, "System"),
                PageConfig("touchpad", PageType.TOUCHPAD, "Touchpad"),
                PageConfig("keyboard", PageType.KEYBOARD, "Keyboard"),
            ),
            pages,
        )
        assertTrue(pages.all { it.visible })
    }

    @Test
    fun moveDownAndUpSwapWithNeighbors() {
        val pages = PageConfigOps.defaults()
        val down = PageConfigOps.move(pages, "usage", 1)
        assertEquals(listOf("macros", "usage", "media", "system", "touchpad", "keyboard"), down.map { it.id })

        val up = PageConfigOps.move(pages, "system", -1)
        assertEquals(listOf("usage", "macros", "system", "media", "touchpad", "keyboard"), up.map { it.id })

        val middleDown = PageConfigOps.move(pages, "macros", 1)
        assertEquals(listOf("usage", "media", "macros", "system", "touchpad", "keyboard"), middleDown.map { it.id })

        val middleUp = PageConfigOps.move(pages, "touchpad", -1)
        assertEquals(listOf("usage", "macros", "media", "touchpad", "system", "keyboard"), middleUp.map { it.id })
    }

    @Test
    fun movePreservesInputAndHandlesEndsAndUnknown() {
        val pages = PageConfigOps.defaults()
        val snapshot = pages.toList()

        assertSame(pages, PageConfigOps.move(pages, "usage", -1))
        assertSame(pages, PageConfigOps.move(pages, "keyboard", 1))
        assertSame(pages, PageConfigOps.move(pages, "missing", 1))

        val farDown = PageConfigOps.move(pages, "usage", 99)
        assertEquals(listOf("macros", "media", "system", "touchpad", "keyboard", "usage"), farDown.map { it.id })
        val farUp = PageConfigOps.move(pages, "keyboard", -99)
        assertEquals(listOf("keyboard", "usage", "macros", "media", "system", "touchpad"), farUp.map { it.id })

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
        for (id in listOf("usage", "macros", "media", "system", "touchpad")) {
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
    fun visibleFiltersAndPreservesOrder() {
        val pages = PageConfigOps.defaults()
            .map { if (it.id == "system" || it.id == "touchpad") it.copy(visible = false) else it }
        assertEquals(listOf("usage", "macros", "media", "keyboard"), PageConfigOps.visible(pages).map { it.id })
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
    fun encodeDecodeRoundTripPreservesOrderAndVisibility() {
        val pages = PageConfigOps.defaults()
            .map { if (it.id == "touchpad") it.copy(visible = false) else it }
            .let { PageConfigOps.move(it, "keyboard", -1) }
        val encoded = PageConfigOps.encode(pages)
        val decoded = PageConfigOps.decode(encoded)
        assertEquals(pages, decoded)
        assertEquals("keyboard", decoded[4].id)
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
            {"id":"keyboard","type":"KEYBOARD","title":"Keyboard","visible":false,"future":1}
        ]"""
        val decoded = PageConfigOps.decode(raw)
        assertEquals(
            listOf(
                PageConfig("usage", PageType.USAGE, "Usage", visible = true),
                PageConfig("keyboard", PageType.KEYBOARD, "Keyboard", visible = false),
            ),
            decoded,
        )
    }

    @Test
    fun decodeDropsStoredGroupPagesAndKeepsTheOrderOfTheRest() {
        val raw = """[
            {"id":"usage","type":"USAGE","title":"Usage","visible":true},
            {"id":"custom-1","type":"MACRO_GROUP","title":"Work","visible":true,"group":"Work"},
            {"id":"system","type":"SYSTEM","title":"System","visible":false},
            {"id":"custom-2","type":"MACRO_GROUP","title":"Daily","visible":true,"group":"Daily"},
            {"id":"keyboard","type":"KEYBOARD","title":"Keyboard","visible":true}
        ]"""
        val decoded = PageConfigOps.decode(raw)
        assertEquals(listOf("usage", "system", "keyboard"), decoded.map { it.id })
        assertEquals(listOf(PageType.USAGE, PageType.SYSTEM, PageType.KEYBOARD), decoded.map { it.type })
        assertFalse(decoded[1].visible)
    }

    @Test
    fun decodeFallsBackToDefaultsWhenOnlyGroupPagesAreStored() {
        val raw = """[{"id":"custom-1","type":"MACRO_GROUP","title":"Work","visible":true}]"""
        assertEquals(PageConfigOps.defaults(), PageConfigOps.decode(raw))
    }

    @Test
    fun encodedLayoutAfterDroppingGroupPagesHasNoGroupEntries() {
        val raw = """[
            {"id":"usage","type":"USAGE","title":"Usage","visible":true},
            {"id":"custom-1","type":"MACRO_GROUP","title":"Work","visible":true}
        ]"""
        val encoded = PageConfigOps.encode(PageConfigOps.decode(raw))
        assertFalse(encoded.contains("MACRO_GROUP"))
        assertFalse(encoded.contains("group"))
    }

    // ---- Media page migration ----

    private fun stored(vararg ids: Pair<String, PageType>): List<PageConfig> =
        ids.map { (id, type) -> PageConfig(id, type, id.replaceFirstChar { it.uppercase() }) }

    @Test
    fun migrationInsertsVisibleMediaRightAfterMacros() {
        val before = stored(
            "usage" to PageType.USAGE,
            "macros" to PageType.MACROS,
            "system" to PageType.SYSTEM,
            "touchpad" to PageType.TOUCHPAD,
            "keyboard" to PageType.KEYBOARD,
        )
        val result = PageConfigOps.migrateMediaPage(before, alreadyMigrated = false)
        assertTrue(result.migrated)
        assertEquals(
            listOf("usage", "macros", "media", "system", "touchpad", "keyboard"),
            result.pages.map { it.id },
        )
        assertEquals(PageConfig("media", PageType.MEDIA, "Media", visible = true), result.pages[2])
    }

    @Test
    fun migrationKeepsAnExistingMediaPageAndOnlySetsTheFlag() {
        val pages = PageConfigOps.defaults()
        val result = PageConfigOps.migrateMediaPage(pages, alreadyMigrated = false)
        assertSame(pages, result.pages)
        assertTrue(result.migrated)
    }

    @Test
    fun migrationKeepsAHiddenMediaPageHidden() {
        val pages = PageConfigOps.defaults().map { if (it.type == PageType.MEDIA) it.copy(visible = false) else it }
        val result = PageConfigOps.migrateMediaPage(pages, alreadyMigrated = false)
        assertFalse(result.pages.first { it.type == PageType.MEDIA }.visible)
        assertEquals(pages.size, result.pages.size)
    }

    @Test
    fun migrationDoesNothingOnceTheFlagIsSet() {
        // A user who removed the page after the migration ran must not get it back.
        val pages = stored("usage" to PageType.USAGE, "macros" to PageType.MACROS, "keyboard" to PageType.KEYBOARD)
        val result = PageConfigOps.migrateMediaPage(pages, alreadyMigrated = true)
        assertSame(pages, result.pages)
        assertTrue(result.migrated)
    }

    @Test
    fun migrationOnAnEmptyListAddsMediaFirst() {
        val result = PageConfigOps.migrateMediaPage(emptyList(), alreadyMigrated = false)
        assertEquals(listOf(PageConfig("media", PageType.MEDIA, "Media")), result.pages)
        assertTrue(result.migrated)
    }

    @Test
    fun migrationWithoutMacrosInsertsAfterTheFirstPage() {
        val before = stored(
            "keyboard" to PageType.KEYBOARD,
            "usage" to PageType.USAGE,
            "system" to PageType.SYSTEM,
        )
        val result = PageConfigOps.migrateMediaPage(before, alreadyMigrated = false)
        assertEquals(listOf("keyboard", "media", "usage", "system"), result.pages.map { it.id })
    }

    @Test
    fun migrationFollowsCustomOrderAndKeepsHiddenPages() {
        val before = listOf(
            PageConfig("system", PageType.SYSTEM, "System", visible = false),
            PageConfig("keyboard", PageType.KEYBOARD, "Keyboard"),
            PageConfig("macros", PageType.MACROS, "Macros", visible = false),
        )
        val result = PageConfigOps.migrateMediaPage(before, alreadyMigrated = false)
        assertEquals(listOf("system", "keyboard", "macros", "media"), result.pages.map { it.id })
        assertFalse(result.pages[0].visible)
        assertFalse(result.pages[2].visible)
        assertTrue(result.pages[3].visible)
    }

    @Test
    fun migratedLayoutSurvivesAnEncodeDecodeRoundTrip() {
        val before = stored("usage" to PageType.USAGE, "macros" to PageType.MACROS)
        val migrated = PageConfigOps.migrateMediaPage(before, alreadyMigrated = false).pages
        assertEquals(migrated, PageConfigOps.decode(PageConfigOps.encode(migrated)))
    }
}
