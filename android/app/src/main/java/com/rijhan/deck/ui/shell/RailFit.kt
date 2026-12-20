package com.rijhan.deck.ui.shell

/** One rail item (a page or Settings), in dp. Matches the 48 dp touch target, which is never shrunk. */
internal const val RAIL_ITEM_HEIGHT_DP = TAB_TARGET_MIN_DP

/** Padding above and below the rail column, in dp (the same as DeckSpacing.sm). */
internal const val RAIL_PADDING_DP = 8

/** Hairline between the page list and Settings, in dp. */
internal const val RAIL_DIVIDER_DP = 1

/**
 * Whether the page list of the rail fits its height. [pageAreaDp] is the height left for the page
 * list once padding, the divider and the pinned Settings item are taken away.
 */
internal data class RailFit(val pagesScroll: Boolean, val pageAreaDp: Int)

/**
 * Fit for [pageCount] pages in a rail [railHeightDp] tall. Pages never shrink below
 * [RAIL_ITEM_HEIGHT_DP]; when they do not all fit, the page list scrolls and shows a hint.
 */
internal fun railFit(railHeightDp: Int, pageCount: Int): RailFit {
    val pageArea = (railHeightDp - 2 * RAIL_PADDING_DP - RAIL_ITEM_HEIGHT_DP - RAIL_DIVIDER_DP).coerceAtLeast(0)
    val needed = pageCount.coerceAtLeast(0) * RAIL_ITEM_HEIGHT_DP
    return RailFit(pagesScroll = needed > pageArea, pageAreaDp = pageArea)
}
