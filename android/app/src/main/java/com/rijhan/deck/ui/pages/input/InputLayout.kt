package com.rijhan.deck.ui.pages.input

/** Where the touchpad buttons sit relative to the pad. */
enum class TouchpadArrangement {
    PadAndSideButtons,
    PadAboveButtons,
}

private const val TWO_PANE_MIN_WIDTH_DP = 480
private const val WIDE_PANE_MIN_WIDTH_DP = 720

/** Landscape puts the buttons in a column beside the pad; anything else stacks them below. */
fun touchpadArrangement(widthDp: Int, heightDp: Int): TouchpadArrangement =
    if (widthDp > heightDp) {
        TouchpadArrangement.PadAndSideButtons
    } else {
        TouchpadArrangement.PadAboveButtons
    }

/** Keycap columns for the keyboard grids, chosen from the width the grid receives. */
fun keyGridColumns(availableWidthDp: Int): Int = when {
    availableWidthDp < TWO_PANE_MIN_WIDTH_DP -> 3
    availableWidthDp < WIDE_PANE_MIN_WIDTH_DP -> 4
    else -> 6
}
