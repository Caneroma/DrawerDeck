package com.rijhan.deck.ui.pages.macros

private const val MIN_KEY_DP = 84
private const val MAX_KEY_DP = 120
private const val MIN_COLUMNS = 3
private const val MAX_COLUMNS = 8

/** Column count, square key edge and gap for the macro key grid, in dp. */
data class MacroGridSpec(
    val columns: Int,
    val keySizeDp: Int,
    val gapDp: Int,
)

/**
 * Picks a column count and square key size for the space the page has.
 * Columns follow the width so keys stay near [MIN_KEY_DP] and never pass
 * [MAX_KEY_DP]. [heightDp] and [count] are accepted so callers pass the space
 * they have, but the grid scrolls vertically, so neither changes the result.
 */
@Suppress("UNUSED_PARAMETER")
fun macroGridSpec(
    widthDp: Int,
    heightDp: Int,
    count: Int,
    gutterDp: Int = 16,
    gapDp: Int = 10,
): MacroGridSpec {
    val usableDp = widthDp - 2 * gutterDp
    val columns = ((usableDp + gapDp) / (MIN_KEY_DP + gapDp)).coerceIn(MIN_COLUMNS, MAX_COLUMNS)
    val keySizeDp = ((usableDp - gapDp * (columns - 1)) / columns).coerceIn(1, MAX_KEY_DP)
    return MacroGridSpec(columns = columns, keySizeDp = keySizeDp, gapDp = gapDp)
}

/**
 * Icon glyph size in dp. Short host icons such as `>_` stay large; longer
 * text steps down so it stays on one line inside a key.
 */
fun macroIconSizeDp(icon: String): Int = when (icon.codePointCount(0, icon.length)) {
    in 0..2 -> 24
    3 -> 18
    else -> 14
}
