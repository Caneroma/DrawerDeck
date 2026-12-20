package com.rijhan.deck.ui.layout

/** Side gutter of a grid page, in dp. Matches the screen gutter in [com.rijhan.deck.ui.theme.DeckSpacing]. */
const val GRID_GUTTER_DP = 20

/** Narrowest provider card on the Usage grid. */
const val USAGE_CARD_MIN_DP = 300

/** Narrowest section card on the System grid. */
const val SYSTEM_SECTION_MIN_DP = 300

/**
 * Column count for a card grid page at [layout]. Portrait fits as many cards of [minCardDp] as the
 * content width allows, between one and three. Landscape never drops below two columns, so the CPU
 * and GPU cards sit side by side. The content width is the window less the rail in landscape and
 * the gutters on both sides.
 */
fun cardGridColumns(layout: DeckLayout, minCardDp: Int): Int {
    val rail = if (layout.isLandscape) RAIL_WIDTH_DP else 0
    val contentWidthDp = layout.widthDp - rail - 2 * GRID_GUTTER_DP
    val fitted = columnsFor(contentWidthDp, minCardDp)
    return if (layout.isLandscape) maxOf(2, fitted) else fitted
}
