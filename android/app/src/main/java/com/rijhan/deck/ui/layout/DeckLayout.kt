package com.rijhan.deck.ui.layout

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration

/** Window size in dp plus the shell rules derived from it. */
data class DeckLayout(val widthDp: Int, val heightDp: Int) {
    val isLandscape: Boolean
        get() = widthDp > heightDp

    val isCompactHeight: Boolean
        get() = heightDp < COMPACT_HEIGHT_DP

    private companion object {
        const val COMPACT_HEIGHT_DP = 480
    }
}

fun deckLayoutFor(widthDp: Int, heightDp: Int): DeckLayout = DeckLayout(widthDp, heightDp)

@Composable
fun rememberDeckLayout(): DeckLayout {
    val configuration = LocalConfiguration.current
    return remember(configuration.screenWidthDp, configuration.screenHeightDp) {
        deckLayoutFor(configuration.screenWidthDp, configuration.screenHeightDp)
    }
}

/**
 * True when tabs with these widths fit in one row without horizontal scrolling.
 * Tabs are drawn with equal weight, so the widest slot decides the fit.
 */
fun tabsFitSideBySide(requiredPx: List<Int>, availablePx: Int): Boolean =
    requiredPx.sum() <= availablePx

/**
 * Horizontal scroll offset that centres the tab starting at [tabStartPx] inside
 * a viewport of [viewportPx], clamped to the scrollable range of [contentPx].
 */
fun tabScrollTarget(tabStartPx: Int, tabWidthPx: Int, viewportPx: Int, contentPx: Int): Int {
    val maxScroll = (contentPx - viewportPx).coerceAtLeast(0)
    val centred = tabStartPx + tabWidthPx / 2 - viewportPx / 2
    return centred.coerceIn(0, maxScroll)
}

/** Minimum width of one tab in dp when every tab shares the bar equally. */
const val TAB_EQUAL_MIN_DP = 56

/** Width of each tab in dp when the bar scrolls. */
const val TAB_SCROLL_WIDTH_DP = 64

/**
 * True when every tab can take an equal share of [availableDp] at least
 * [TAB_EQUAL_MIN_DP] wide. Otherwise the bar scrolls with [TAB_SCROLL_WIDTH_DP] tabs.
 */
fun tabsFitEqualWeight(tabCount: Int, availableDp: Int): Boolean =
    tabCount * TAB_EQUAL_MIN_DP <= availableDp
