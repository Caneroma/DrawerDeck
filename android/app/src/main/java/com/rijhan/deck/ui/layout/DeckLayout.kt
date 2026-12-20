package com.rijhan.deck.ui.layout

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalConfiguration

/** Width of the rail that sits beside the content in landscape, in dp. */
const val RAIL_WIDTH_DP = 88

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
 * Horizontal scroll offset that centres the tab starting at [tabStartPx] inside
 * a viewport of [viewportPx], clamped to the scrollable range of [contentPx].
 */
fun tabScrollTarget(tabStartPx: Int, tabWidthPx: Int, viewportPx: Int, contentPx: Int): Int {
    val maxScroll = (contentPx - viewportPx).coerceAtLeast(0)
    val centred = tabStartPx + tabWidthPx / 2 - viewportPx / 2
    return centred.coerceIn(0, maxScroll)
}

/** Width of each tab in dp when the bar scrolls. */
const val TAB_SCROLL_WIDTH_DP = 64
