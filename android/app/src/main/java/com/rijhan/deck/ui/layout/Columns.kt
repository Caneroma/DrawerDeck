package com.rijhan.deck.ui.layout

private const val MaxColumns = 3

/**
 * How many equal columns of at least [minCardDp] fit in [contentWidthDp].
 * Always between 1 and 3. Non-positive inputs fall back to a single column.
 */
fun columnsFor(contentWidthDp: Int, minCardDp: Int): Int {
    if (contentWidthDp <= 0 || minCardDp <= 0) return 1
    return (contentWidthDp / minCardDp).coerceIn(1, MaxColumns)
}
