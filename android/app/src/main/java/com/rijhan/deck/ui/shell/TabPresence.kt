package com.rijhan.deck.ui.shell

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.ui.theme.DeckMotion
import kotlinx.coroutines.delay

/** How long a tab that the PC turned off stays in the bar while it shrinks away. Matches its fade. */
internal const val TAB_PRESENCE_MS = DeckMotion.FADE_MS

/** A tab in the bar. [present] is false while the tab is entering or leaving. */
internal data class TabSlot(val page: PageConfig, val present: Boolean)

/**
 * The tabs to draw during a change. Tabs in [next] keep their order. A tab that is in
 * [previous] but not in [next] is put back at its old index, so it can animate out in place.
 */
internal fun mergeLeavingTabs(previous: List<PageConfig>, next: List<PageConfig>): List<PageConfig> {
    val nextIds = next.mapTo(HashSet()) { it.id }
    val result = next.toMutableList()
    previous.forEachIndexed { index, page ->
        if (page.id !in nextIds) {
            result.add(index.coerceAtMost(result.size), page)
        }
    }
    return result
}

/**
 * Slots for the tab bar. A new [tabs] list animates: leaving tabs fade and shrink out, entering
 * tabs fade and grow in. With [reduceMotion] the list changes at once.
 */
@Composable
internal fun rememberTabSlots(tabs: List<PageConfig>, reduceMotion: Boolean): List<TabSlot> {
    var slots by remember { mutableStateOf(tabs.map { TabSlot(it, present = true) }) }
    LaunchedEffect(tabs, reduceMotion) {
        val nextIds = tabs.mapTo(HashSet()) { it.id }
        if (reduceMotion) {
            slots = tabs.map { TabSlot(it, present = true) }
            return@LaunchedEffect
        }
        val shownIds = slots.filter { it.present }.mapTo(HashSet()) { it.page.id }
        val merged = mergeLeavingTabs(slots.map { it.page }, tabs)
        slots = merged.map { TabSlot(it, present = it.id in nextIds && it.id in shownIds) }
        if (tabs.any { it.id !in shownIds }) {
            // Let the entering tabs exist once at present = false, so the change animates in.
            withFrameNanos { }
            slots = merged.map { TabSlot(it, present = it.id in nextIds) }
        }
        if (merged.size > tabs.size) {
            delay(TAB_PRESENCE_MS.toLong())
            slots = tabs.map { TabSlot(it, present = true) }
        }
    }
    return slots
}
