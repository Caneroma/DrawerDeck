package com.rijhan.deck.ui.shell

import java.util.Locale

/** Text, size and tracking for the label under the selected tab. */
internal data class TabLabelFit(val text: String, val sizeSp: Float, val trackingSp: Float)

/** Short names for the default page titles, used only when the full title does not fit. */
private val ShortTabTitles = mapOf("Keyboard" to "Keys", "Touchpad" to "Touch")

/** Size and tracking the label tries in order. The last step is the one that gets an ellipsis. */
private val LabelSteps = listOf(10f to 0.3f, 9f to 0f)

/** Conservative advance of one uppercase mono character, in em. */
private const val LABEL_CHAR_EM = 0.7f

/**
 * The label under a tab, or null when the tab draws no text. Only a selected tab with a label
 * draws one. The Settings item is icon only, so it is never labelled.
 */
internal fun tabLabelFor(
    title: String,
    selected: Boolean,
    labelled: Boolean,
    slotWidthDp: Float,
    fontScale: Float,
): TabLabelFit? = if (selected && labelled) fitTabLabel(title, slotWidthDp, fontScale) else null

/** Width estimate for [text] without a text measurer. Scales with the system font scale. */
internal fun tabLabelWidthDp(text: String, sizeSp: Float, trackingSp: Float, fontScale: Float): Float =
    text.length * (sizeSp * LABEL_CHAR_EM + trackingSp) * fontScale

/**
 * The label for a selected tab in a slot [slotWidthDp] wide. The full title is tried first at the
 * normal size, then with less tracking and a smaller size. A short name for a default page comes
 * after the full title, so the label reads in full before it is shortened.
 */
internal fun fitTabLabel(title: String, slotWidthDp: Float, fontScale: Float): TabLabelFit {
    val full = title.uppercase(Locale.US)
    val short = ShortTabTitles[title]?.uppercase(Locale.US)
    for (text in listOfNotNull(full, short)) {
        for ((size, tracking) in LabelSteps) {
            if (tabLabelWidthDp(text, size, tracking, fontScale) <= slotWidthDp) {
                return TabLabelFit(text, size, tracking)
            }
        }
    }
    val (size, tracking) = LabelSteps.last()
    return TabLabelFit(full, size, tracking)
}
