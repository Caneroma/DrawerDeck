package com.rijhan.deck.ui.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class ReorderMathTest {
    private val row = 52f

    @Test
    fun moveItemMovesDownAndUp() {
        val list = listOf("a", "b", "c", "d")
        assertEquals(listOf("b", "c", "a", "d"), moveItem(list, 0, 2))
        assertEquals(listOf("d", "a", "b", "c"), moveItem(list, 3, 0))
        assertEquals(listOf("a", "c", "b", "d"), moveItem(list, 2, 1))
    }

    @Test
    fun moveItemReturnsSameListForNoOpAndOutOfRange() {
        val list = listOf("a", "b", "c")
        assertSame(list, moveItem(list, 1, 1))
        assertSame(list, moveItem(list, -1, 0))
        assertSame(list, moveItem(list, 0, 3))
        val empty = emptyList<String>()
        assertSame(empty, moveItem(empty, 0, 0))
        assertEquals(listOf("a", "b", "c"), list)
    }

    @Test
    fun targetIndexRoundsToNearestSlot() {
        assertEquals(2, targetIndex(startIndex = 2, dragOffsetPx = 0f, rowHeightPx = row, count = 5))
        assertEquals(2, targetIndex(2, 25f, row, 5))
        assertEquals(3, targetIndex(2, 27f, row, 5))
        assertEquals(1, targetIndex(2, -27f, row, 5))
        assertEquals(4, targetIndex(2, 2.5f * row - 1f, row, 10))
        assertEquals(5, targetIndex(2, 2.5f * row, row, 10))
    }

    @Test
    fun targetIndexIsClampedToTheList() {
        assertEquals(0, targetIndex(1, -999f, row, 4))
        assertEquals(3, targetIndex(1, 999f, row, 4))
        assertEquals(0, targetIndex(0, -1f, row, 1))
        assertEquals(0, targetIndex(0, 0f, row, 0))
    }

    @Test
    fun slotOffsetShiftsRowsBetweenStartAndTargetWhenDraggingDown() {
        // Start 1, target 3: rows 2 and 3 move up one slot, the rest stay.
        assertEquals(0f, slotOffsetPx(0, 1, 3, row), 0f)
        assertEquals(0f, slotOffsetPx(1, 1, 3, row), 0f)
        assertEquals(-row, slotOffsetPx(2, 1, 3, row), 0f)
        assertEquals(-row, slotOffsetPx(3, 1, 3, row), 0f)
        assertEquals(0f, slotOffsetPx(4, 1, 3, row), 0f)
    }

    @Test
    fun slotOffsetShiftsRowsBetweenTargetAndStartWhenDraggingUp() {
        // Start 3, target 1: rows 1 and 2 move down one slot.
        assertEquals(0f, slotOffsetPx(0, 3, 1, row), 0f)
        assertEquals(row, slotOffsetPx(1, 3, 1, row), 0f)
        assertEquals(row, slotOffsetPx(2, 3, 1, row), 0f)
        assertEquals(0f, slotOffsetPx(3, 3, 1, row), 0f)
        assertEquals(0f, slotOffsetPx(4, 3, 1, row), 0f)
    }

    @Test
    fun slotOffsetIsZeroWhenTargetEqualsStart() {
        for (index in 0..4) assertEquals(0f, slotOffsetPx(index, 2, 2, row), 0f)
    }

    @Test
    fun dragStateReportsTheSlotChangeAndMovesOnRelease() {
        val drag = PageDragState(row)
        assertFalse(drag.isDragging)
        assertNull(drag.end())

        drag.start(index = 0, count = 5)
        assertTrue(drag.isDragging)
        assertEquals(0, drag.startIndex)
        assertEquals(0, drag.dropIndex)

        assertFalse(drag.drag(10f))
        assertTrue(drag.drag(20f))
        assertEquals(1, drag.dropIndex)
        assertFalse(drag.drag(4f))
        assertTrue(drag.drag(50f))
        assertEquals(2, drag.dropIndex)

        assertEquals(0 to 2, drag.end())
        assertFalse(drag.isDragging)
        assertEquals(-1, drag.dropIndex)
    }

    @Test
    fun dragStateReturnsNullWhenReleasedInItsStartSlot() {
        val drag = PageDragState(row)
        drag.start(index = 3, count = 5)
        drag.drag(10f)
        assertNull(drag.end())
    }

    @Test
    fun dragStateClampsTheDisplayedOffsetInsideTheList() {
        val drag = PageDragState(row)
        drag.start(index = 1, count = 3)
        drag.drag(-500f)
        assertEquals(-row, drag.displayOffsetPx(), 0f)
        assertEquals(0, drag.dropIndex)

        drag.drag(1000f)
        assertEquals(row, drag.displayOffsetPx(), 0f)
        assertEquals(2, drag.dropIndex)
    }

    @Test
    fun dragStateSlotOffsetsFollowTheDropIndex() {
        val drag = PageDragState(row)
        drag.start(index = 0, count = 4)
        drag.drag(2 * row)
        assertEquals(2, drag.dropIndex)
        assertEquals(0f, drag.slotOffsetFor(0), 0f)
        assertEquals(-row, drag.slotOffsetFor(1), 0f)
        assertEquals(-row, drag.slotOffsetFor(2), 0f)
        assertEquals(0f, drag.slotOffsetFor(3), 0f)
    }

    @Test
    fun cancelDropsTheDragWithoutAMove() {
        val drag = PageDragState(row)
        drag.start(index = 0, count = 3)
        drag.drag(2 * row)
        drag.cancel()
        assertFalse(drag.isDragging)
        assertNull(drag.end())
        assertEquals(0f, drag.slotOffsetFor(1), 0f)
    }

    @Test
    fun startIgnoresAnIndexOutsideTheList() {
        val drag = PageDragState(row)
        drag.start(index = 5, count = 3)
        assertFalse(drag.isDragging)
        assertFalse(drag.drag(100f))
    }
}
