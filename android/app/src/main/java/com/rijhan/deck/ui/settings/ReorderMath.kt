package com.rijhan.deck.ui.settings

import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import kotlin.math.roundToInt

/** Returns [list] with the item at [from] moved so it ends at index [to]. Out of range input returns [list]. */
fun <T> moveItem(list: List<T>, from: Int, to: Int): List<T> {
    if (from !in list.indices || to !in list.indices || from == to) return list
    val mutable = list.toMutableList()
    val item = mutable.removeAt(from)
    mutable.add(to, item)
    return mutable
}

/**
 * Slot the dragged row would land in. The offset is rounded to the nearest
 * whole row, then clamped to the list.
 */
fun targetIndex(startIndex: Int, dragOffsetPx: Float, rowHeightPx: Float, count: Int): Int {
    if (count <= 0) return 0
    val slots = if (rowHeightPx > 0f) (dragOffsetPx / rowHeightPx).roundToInt() else 0
    return (startIndex + slots).coerceIn(0, count - 1)
}

/**
 * Vertical offset of a row that is not being dragged. Rows between the start
 * and the target slide one row height to make room.
 */
fun slotOffsetPx(index: Int, startIndex: Int, targetIndex: Int, rowHeightPx: Float): Float = when {
    index == startIndex || startIndex == targetIndex -> 0f
    startIndex < targetIndex && index in (startIndex + 1)..targetIndex -> -rowHeightPx
    startIndex > targetIndex && index in targetIndex until startIndex -> rowHeightPx
    else -> 0f
}

/**
 * Gesture state for one drag of a page row. Holds the start slot, the finger
 * offset and the slot the row would drop into. Pure except for the state cells,
 * so the maths can be tested on the JVM without a composition.
 */
class PageDragState(private val rowHeightPx: Float) {
    private val startCell = mutableIntStateOf(NOT_DRAGGING)
    private val targetCell = mutableIntStateOf(NOT_DRAGGING)
    private val countCell = mutableIntStateOf(0)
    private val offsetCell = mutableFloatStateOf(0f)

    /** Slot the drag began in, or -1 when no drag is running. */
    val startIndex: Int get() = startCell.intValue

    /** Slot the row would drop into if released now, or -1 when no drag is running. */
    val dropIndex: Int get() = targetCell.intValue

    /** Raw finger offset since the drag began. */
    val dragOffsetPx: Float get() = offsetCell.floatValue

    val isDragging: Boolean get() = startCell.intValue != NOT_DRAGGING

    fun start(index: Int, count: Int) {
        if (index !in 0 until count) return
        startCell.intValue = index
        targetCell.intValue = index
        countCell.intValue = count
        offsetCell.floatValue = 0f
    }

    /**
     * Adds a finger movement in pixels. Returns true when the target slot changed,
     * which is the moment to give a haptic tick.
     */
    fun drag(deltaPx: Float): Boolean {
        if (!isDragging) return false
        offsetCell.floatValue += deltaPx
        val next = targetIndex(startIndex, offsetCell.floatValue, rowHeightPx, countCell.intValue)
        if (next == targetCell.intValue) return false
        targetCell.intValue = next
        return true
    }

    /** Offset to draw the dragged row at, clamped so it stays inside the list. */
    fun displayOffsetPx(): Float {
        if (!isDragging) return 0f
        val minOffset = -startIndex * rowHeightPx
        val maxOffset = (countCell.intValue - 1 - startIndex) * rowHeightPx
        return offsetCell.floatValue.coerceIn(minOffset, maxOffset)
    }

    /** Offset of a row that is not the dragged one, while a drag runs. */
    fun slotOffsetFor(index: Int): Float =
        if (!isDragging) 0f else slotOffsetPx(index, startIndex, dropIndex, rowHeightPx)

    /** Ends the drag. Returns the (from, to) pair when the slot changed, otherwise null. */
    fun end(): Pair<Int, Int>? {
        val result = if (isDragging && dropIndex != startIndex) startIndex to dropIndex else null
        reset()
        return result
    }

    fun cancel() = reset()

    private fun reset() {
        startCell.intValue = NOT_DRAGGING
        targetCell.intValue = NOT_DRAGGING
        countCell.intValue = 0
        offsetCell.floatValue = 0f
    }

    private companion object {
        const val NOT_DRAGGING = -1
    }
}
