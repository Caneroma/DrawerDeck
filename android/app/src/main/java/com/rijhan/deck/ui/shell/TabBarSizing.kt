package com.rijhan.deck.ui.shell

import com.rijhan.deck.ui.layout.TAB_SCROLL_WIDTH_DP

/** Smallest touch target for one tab or the Settings item, in dp. */
internal const val TAB_TARGET_MIN_DP = 48

/**
 * How the bottom bar lays out its items. When [scrolls] is false every item takes an equal share
 * of the width, [itemWidthDp] wide. When it is true the bar scrolls and each item is [itemWidthDp].
 */
internal data class TabBarSizing(val scrolls: Boolean, val itemWidthDp: Int)

/**
 * Sizing for [itemCount] items (the enabled PC pages plus Settings) in a bar [widthDp] wide.
 * Items share the bar only while each share stays at least [TAB_TARGET_MIN_DP]. Otherwise the bar
 * scrolls, so no target shrinks below the minimum.
 */
internal fun tabBarSizing(itemCount: Int, widthDp: Int): TabBarSizing {
    if (itemCount <= 0) return TabBarSizing(scrolls = false, itemWidthDp = 0)
    return if (itemCount * TAB_TARGET_MIN_DP <= widthDp) {
        TabBarSizing(scrolls = false, itemWidthDp = widthDp / itemCount)
    } else {
        TabBarSizing(scrolls = true, itemWidthDp = TAB_SCROLL_WIDTH_DP)
    }
}
