package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageConfigOps
import org.junit.Assert.assertEquals
import org.junit.Test

class TabPresenceTest {
    private val all = PageConfigOps.defaults()

    private fun without(vararg ids: String): List<PageConfig> = all.filter { it.id !in ids }

    private fun ids(tabs: List<PageConfig>): List<String> = tabs.map { it.id }

    @Test
    fun unchangedListIsReturnedAsIs() {
        assertEquals(ids(all), ids(mergeLeavingTabs(all, all)))
    }

    @Test
    fun removedTabStaysAtItsOldIndexWhileLeaving() {
        val merged = mergeLeavingTabs(all, without("media"))
        assertEquals(listOf("usage", "macros", "media", "system", "touchpad", "keyboard"), ids(merged))
    }

    @Test
    fun removedFirstAndLastTabsKeepTheirPlaces() {
        assertEquals(
            listOf("usage", "macros", "media", "system", "touchpad", "keyboard"),
            ids(mergeLeavingTabs(all, without("usage"))),
        )
        assertEquals(
            listOf("usage", "macros", "media", "system", "touchpad", "keyboard"),
            ids(mergeLeavingTabs(all, without("keyboard"))),
        )
    }

    @Test
    fun severalRemovedTabsKeepTheirOrder() {
        val merged = mergeLeavingTabs(all, without("macros", "touchpad"))
        assertEquals(listOf("usage", "macros", "media", "system", "touchpad", "keyboard"), ids(merged))
    }

    @Test
    fun addedTabsAppearInTheNewOrderAndNothingLeaves() {
        val reordered = listOf(all[5], all[0], all[1], all[2], all[3], all[4])
        assertEquals(ids(reordered), ids(mergeLeavingTabs(all, reordered)))
    }

    @Test
    fun leavingTabAndReturningTabInOneChangeKeepBothPositions() {
        val previous = without("touchpad")
        val next = without("system")
        val merged = mergeLeavingTabs(previous, next)
        assertEquals(listOf("usage", "macros", "media", "system", "touchpad", "keyboard"), ids(merged))
    }
}
