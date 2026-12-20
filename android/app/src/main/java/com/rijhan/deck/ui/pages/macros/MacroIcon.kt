package com.rijhan.deck.ui.pages.macros

import java.util.Locale
import kotlin.math.roundToInt

private const val MIN_ICON_DP = 10

/**
 * Text drawn in a key. The host icon is used as written (an emoji or a short
 * symbol). When it is blank, the first letter of the label is used, then the
 * first letter of the id, then a question mark.
 */
fun macroIconText(icon: String, label: String, id: String): String {
    val trimmed = icon.trim()
    if (trimmed.isNotEmpty()) return trimmed
    return firstLetter(label) ?: firstLetter(id) ?: "?"
}

/**
 * Icon size in dp for a key of [keySizeDp]. One symbol fills about 42% of the
 * key. Longer text steps down so it stays on one line.
 */
fun macroIconSizeDp(icon: String, keySizeDp: Int): Int {
    val length = icon.codePointCount(0, icon.length)
    val fraction = when (length) {
        0, 1 -> 0.42
        2 -> 0.34
        3 -> 0.28
        else -> 0.22
    }
    return (keySizeDp * fraction).roundToInt().coerceAtLeast(MIN_ICON_DP)
}

private fun firstLetter(text: String): String? {
    val trimmed = text.trim()
    if (trimmed.isEmpty()) return null
    val codePoint = trimmed.codePointAt(0)
    return String(Character.toChars(codePoint)).uppercase(Locale.US)
}
