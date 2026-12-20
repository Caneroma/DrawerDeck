package com.rijhan.deck.ui.pages.macros

import kotlin.math.min

private const val MAX_KEY_DP = 120
private const val TABLET_MIN_DP = 600
private const val TABLET_PITCH_DP = 112
private const val PHONE_LANDSCAPE_WIDE_DP = 800
private const val PHONE_PORTRAIT_COLUMNS = 3
private const val PHONE_LANDSCAPE_COLUMNS = 5
private const val PHONE_LANDSCAPE_WIDE_COLUMNS = 6
private const val TABLET_MIN_COLUMNS = 4
private const val TABLET_MAX_COLUMNS = 6

/** Column count, square key edge and gap for the macro key grid, in dp. */
data class MacroGridSpec(
    val columns: Int,
    val keySizeDp: Int,
    val gapDp: Int,
) {
    companion object {
        /**
         * Column count for the space the grid has. A device is a tablet when its
         * shorter side is at least 600dp. Phones get three columns in portrait and
         * five or six in landscape. Tablets get four to six, following the width.
         */
        fun columns(widthDp: Int, heightDp: Int): Int {
            val tablet = min(widthDp, heightDp) >= TABLET_MIN_DP
            return when {
                tablet -> (widthDp / TABLET_PITCH_DP).coerceIn(TABLET_MIN_COLUMNS, TABLET_MAX_COLUMNS)
                widthDp > heightDp && widthDp >= PHONE_LANDSCAPE_WIDE_DP -> PHONE_LANDSCAPE_WIDE_COLUMNS
                widthDp > heightDp -> PHONE_LANDSCAPE_COLUMNS
                else -> PHONE_PORTRAIT_COLUMNS
            }
        }
    }
}

/**
 * Picks the grid for the space the page has. Keys are square and fill the
 * width between the gutters, capped at [MAX_KEY_DP]. The grid scrolls
 * vertically, so the height only decides orientation.
 */
fun macroGridSpec(
    widthDp: Int,
    heightDp: Int,
    gutterDp: Int = 16,
    gapDp: Int = 10,
): MacroGridSpec {
    val columns = MacroGridSpec.columns(widthDp, heightDp)
    val usableDp = widthDp - 2 * gutterDp
    val keySizeDp = ((usableDp - gapDp * (columns - 1)) / columns).coerceIn(1, MAX_KEY_DP)
    return MacroGridSpec(columns = columns, keySizeDp = keySizeDp, gapDp = gapDp)
}
