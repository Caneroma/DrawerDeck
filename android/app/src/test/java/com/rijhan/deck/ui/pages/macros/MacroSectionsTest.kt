package com.rijhan.deck.ui.pages.macros

import com.rijhan.deck.proto.Macro
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class MacroSectionsTest {
    private fun macro(id: String, group: String = "") = Macro.newBuilder()
        .setId(id)
        .setLabel(id)
        .setGroup(group)
        .build()

    @Test
    fun emptyCatalogHasNoSections() {
        assertTrue(macroSections(emptyList()).isEmpty())
    }

    @Test
    fun ungroupedMacrosStayTogetherAtTopWithoutHeading() {
        val sections = macroSections(
            listOf(macro("a", "Dev"), macro("b"), macro("c", "Dev"), macro("d")),
        )
        assertEquals(2, sections.size)
        assertEquals("", sections[0].group)
        assertEquals(listOf("b", "d"), sections[0].macros.map { it.id })
        assertEquals("Dev", sections[1].group)
        assertEquals(listOf("a", "c"), sections[1].macros.map { it.id })
    }

    @Test
    fun groupsFollowFirstAppearanceAndKeepHostOrderInside() {
        val sections = macroSections(
            listOf(
                macro("z1", "Work"),
                macro("a1", "Media"),
                macro("z2", "Work"),
                macro("m1", "Chat"),
                macro("a2", "Media"),
            ),
        )
        assertEquals(listOf("Work", "Media", "Chat"), sections.map { it.group })
        assertEquals(listOf("z1", "z2"), sections[0].macros.map { it.id })
        assertEquals(listOf("a1", "a2"), sections[1].macros.map { it.id })
        assertEquals(listOf("m1"), sections[2].macros.map { it.id })
    }

    @Test
    fun onlyUngroupedMacrosProduceOneSectionWithNoHeading() {
        val sections = macroSections(listOf(macro("a"), macro("b")))
        assertEquals(1, sections.size)
        assertEquals("", sections[0].group)
        assertEquals(listOf("a", "b"), sections[0].macros.map { it.id })
    }

    @Test
    fun blankOrWhitespaceGroupCountsAsUngrouped() {
        val sections = macroSections(listOf(macro("a", "   "), macro("b", "Dev")))
        assertEquals(listOf("", "Dev"), sections.map { it.group })
    }

    @Test
    fun groupNamesAreTrimmedBeforeGrouping() {
        val sections = macroSections(listOf(macro("a", " Dev"), macro("b", "Dev ")))
        assertEquals(1, sections.size)
        assertEquals("Dev", sections[0].group)
        assertEquals(listOf("a", "b"), sections[0].macros.map { it.id })
    }
}
