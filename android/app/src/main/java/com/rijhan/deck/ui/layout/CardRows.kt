package com.rijhan.deck.ui.layout

/**
 * Splits cards into rows for an equal-height card page. [spans] gives each card's width in
 * columns; a span below 1 counts as 1 and a span above [columns] is clamped to it. Cards fill a
 * row in order until the next one does not fit, then a new row starts. The result holds the card
 * indices of each row. Pure, so the rows can be tested without Compose.
 *
 * A row with fewer cards than columns is not padded here: the composable gives each card a weight
 * equal to its span, so the cards of a short row stretch to share the full width.
 */
fun assignCardRows(spans: List<Int>, columns: Int): List<List<Int>> {
    val cols = columns.coerceAtLeast(1)
    val rows = mutableListOf<List<Int>>()
    var current = mutableListOf<Int>()
    var used = 0
    spans.forEachIndexed { index, raw ->
        val span = clampedSpan(raw, cols)
        if (current.isNotEmpty() && used + span > cols) {
            rows += current
            current = mutableListOf()
            used = 0
        }
        current += index
        used += span
    }
    if (current.isNotEmpty()) rows += current
    return rows
}

/** A card's span in columns, kept between 1 and [columns]. */
fun clampedSpan(span: Int, columns: Int): Int = span.coerceIn(1, columns.coerceAtLeast(1))
