package com.rijhan.deck.ui.shell

import com.rijhan.deck.ui.layout.TAB_SCROLL_WIDTH_DP

/** Smallest touch target for one tab or the Settings item, in dp. */
internal const val TAB_TARGET_MIN_DP = 48

/**
 * How the bottom bar lays out its items. When [scrolls] is false every item, Settings included,
 * takes an equal share of the width, [itemWidthDp] wide. When it is true the page items scroll,
 * each [itemWidthDp] wide, and Settings stays pinned at the end, [settingsWidthDp] wide.
 */
internal data class TabBarSizing(
    val scrolls: Boolean,
    val itemWidthDp: Int,
    val settingsWidthDp: Int,
)

/**
 * Sizing for [itemCount] items in a bar [widthDp] wide. The count includes the pinned Settings
 * item. Items share the bar only while each share stays at least [TAB_TARGET_MIN_DP]. Otherwise
 * the pages scroll and Settings keeps a fixed width at the end, so no target shrinks below the
 * minimum and Settings never scrolls out of view.
 */
internal fun tabBarSizing(itemCount: Int, widthDp: Int): TabBarSizing {
    if (itemCount <= 0) return TabBarSizing(scrolls = false, itemWidthDp = 0, settingsWidthDp = 0)
    return if (itemCount * TAB_TARGET_MIN_DP <= widthDp) {
        val share = widthDp / itemCount
        TabBarSizing(scrolls = false, itemWidthDp = share, settingsWidthDp = share)
    } else {
        TabBarSizing(scrolls = true, itemWidthDp = TAB_SCROLL_WIDTH_DP, settingsWidthDp = TAB_SCROLL_WIDTH_DP)
    }
}
