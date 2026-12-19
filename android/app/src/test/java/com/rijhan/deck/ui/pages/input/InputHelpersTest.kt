package com.rijhan.deck.ui.pages.input

import com.rijhan.deck.proto.Modifier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class InputHelpersTest {
    private val allowedKeys: Set<String> = buildSet {
        for (c in 'a'..'z') add(c.toString())
        for (c in '0'..'9') add(c.toString())
        addAll(
            listOf(
                "enter", "escape", "tab", "backspace", "delete", "insert",
                "home", "end", "page_up", "page_down", "up", "down", "left",
                "right", "space",
            )
        )
        for (i in 1..12) add("f$i")
    }

    @Test
    fun addMoveTruncatesTowardZeroAndKeepsRemainders() {
        val acc = PointerAccumulator()
        assertEquals(0 to 0, acc.addMove(0.4f, -0.4f))
        assertEquals(1 to -1, acc.addMove(0.8f, -0.8f))
        // Remainders are ±0.2 after emitting (1, -1).
        assertEquals(0 to 0, acc.addMove(0.1f, -0.1f))
        assertEquals(1 to -1, acc.addMove(0.8f, -0.8f))
    }

    @Test
    fun addMoveClampsAndDropsExcess() {
        val acc = PointerAccumulator()
        assertEquals(1000 to -1000, acc.addMove(5000f, -5000f))
        assertEquals(0 to 0, acc.addMove(0f, 0f))

        val neg = PointerAccumulator()
        assertEquals(-1000 to 1000, neg.addMove(-5000f, 5000f))
        assertEquals(0 to 0, neg.addMove(0f, 0f))
    }

    @Test
    fun addMoveIgnoresNonFiniteInputs() {
        val acc = PointerAccumulator()
        assertEquals(0 to 0, acc.addMove(Float.NaN, Float.POSITIVE_INFINITY))
        assertEquals(0 to 0, acc.addMove(Float.NEGATIVE_INFINITY, Float.NaN))
        assertEquals(0 to 0, acc.addMove(0f, 0f))
        assertEquals(3 to 4, acc.addMove(3f, 4f))
    }

    @Test
    fun addScrollAccumulatesToNotchesWithDirection() {
        val acc = PointerAccumulator()
        assertEquals(0 to 0, acc.addScroll(0f, 25f, 40f))
        assertEquals(0 to -1, acc.addScroll(0f, 20f, 40f))
        // +5px remainder carried; adding 35px reaches 40px.
        assertEquals(0 to -1, acc.addScroll(0f, 35f, 40f))
        assertEquals(0 to 0, acc.addScroll(0f, 0f, 40f))
    }

    @Test
    fun addScrollNegativeAndHorizontalDirections() {
        val down = PointerAccumulator()
        assertEquals(0 to 1, down.addScroll(0f, -45f, 40f))
        assertEquals(0 to 0, down.addScroll(0f, 0f, 40f))

        val left = PointerAccumulator()
        assertEquals(1 to 0, left.addScroll(-45f, 0f, 40f))

        val right = PointerAccumulator()
        assertEquals(-1 to 0, right.addScroll(45f, 0f, 40f))

        val freshBelowThreshold = PointerAccumulator()
        assertEquals(0 to 0, freshBelowThreshold.addScroll(0f, 35f, 40f))
        assertEquals(0 to -1, freshBelowThreshold.addScroll(0f, 5f, 40f))
    }

    @Test
    fun addScrollClampsAndDropsExcess() {
        val acc = PointerAccumulator()
        assertEquals(20 to -20, acc.addScroll(-5000f, 5000f, 40f))
        assertEquals(0 to 0, acc.addScroll(0f, 0f, 40f))

        val pos = PointerAccumulator()
        assertEquals(-20 to 20, pos.addScroll(5000f, -5000f, 40f))
        assertEquals(0 to 0, pos.addScroll(0f, 0f, 40f))
    }

    @Test
    fun addScrollGuardsBadNotchAndNonFiniteDeltas() {
        val acc = PointerAccumulator()
        assertEquals(0 to 0, acc.addScroll(0f, 100f, 0f))
        assertEquals(0 to 0, acc.addScroll(0f, 100f, -40f))
        assertEquals(0 to 0, acc.addScroll(0f, 100f, Float.NaN))
        assertEquals(0 to 0, acc.addScroll(0f, 100f, Float.POSITIVE_INFINITY))
        assertEquals(0 to 0, acc.addScroll(Float.NaN, 100f, 40f))
        assertEquals(0 to 0, acc.addScroll(100f, Float.NEGATIVE_INFINITY, 40f))
        // Guards must not accumulate pixels.
        assertEquals(0 to 0, acc.addScroll(0f, 39f, 40f))
        assertEquals(0 to -1, acc.addScroll(0f, 1f, 40f))
    }

    @Test
    fun scrollRemainderDoesNotLeakIntoMove() {
        val acc = PointerAccumulator()
        assertEquals(0 to 0, acc.addScroll(0f, 35f, 40f))
        assertEquals(0 to 1, acc.addMove(0f, 1f))
        assertEquals(0 to 0, acc.addMove(0f, 0f))

        val neg = PointerAccumulator()
        assertEquals(0 to 0, neg.addScroll(0f, -35f, 40f))
        assertEquals(2 to 0, neg.addMove(2f, 0f))
        assertEquals(0 to 0, neg.addMove(0f, 0f))
    }

    @Test
    fun moveRemainderDoesNotLeakIntoScroll() {
        val acc = PointerAccumulator()
        assertEquals(0 to 0, acc.addMove(0.5f, -0.5f))
        assertEquals(0 to 1, acc.addScroll(0f, -40f, 40f))
        assertEquals(0 to 0, acc.addMove(0f, 0f))
        assertEquals(1 to -1, acc.addMove(0.5f, -0.5f))
    }

    @Test
    fun resetClearsBothAccumulators() {
        val acc = PointerAccumulator()
        acc.addMove(0.5f, -0.5f)
        acc.addScroll(0f, 30f, 40f)
        acc.reset()
        assertEquals(0 to 0, acc.addMove(0f, 0f))
        assertEquals(0 to 0, acc.addScroll(0f, 0f, 40f))
        assertEquals(0 to 0, acc.addMove(0.4f, -0.4f))
        assertEquals(0 to 0, acc.addScroll(0f, 39f, 40f))
    }

    @Test
    fun commonShortcutsMatchExpectedOrderLabelsAndKeys() {
        val expected = listOf(
            Triple("Copy", listOf(Modifier.MODIFIER_CTRL), "c"),
            Triple("Paste", listOf(Modifier.MODIFIER_CTRL), "v"),
            Triple("Cut", listOf(Modifier.MODIFIER_CTRL), "x"),
            Triple("Undo", listOf(Modifier.MODIFIER_CTRL), "z"),
            Triple("Redo", listOf(Modifier.MODIFIER_CTRL), "y"),
            Triple("Select All", listOf(Modifier.MODIFIER_CTRL), "a"),
            Triple("Save", listOf(Modifier.MODIFIER_CTRL), "s"),
            Triple("Find", listOf(Modifier.MODIFIER_CTRL), "f"),
            Triple("Alt+Tab", listOf(Modifier.MODIFIER_ALT), "tab"),
        )
        assertEquals(9, commonShortcuts.size)
        assertEquals(expected.size, commonShortcuts.size)
        expected.zip(commonShortcuts).forEach { (want, actual) ->
            assertEquals(want.first, actual.label)
            assertEquals(want.second, actual.modifiers)
            assertEquals(want.third, actual.key)
        }
        commonShortcuts.forEach { shortcut ->
            assertTrue(
                "Unsupported key ${shortcut.key}",
                shortcut.key in allowedKeys,
            )
        }
    }

    @Test
    fun backspaceActionRemovesLastCodePointOrSendsHostBackspace() {
        assertEquals(BackspaceAction.SendHostBackspace, backspaceAction(""))
        assertEquals(BackspaceAction.EditBuffer("ab"), backspaceAction("abc"))
        assertEquals(BackspaceAction.EditBuffer("a"), backspaceAction("a😀"))
        assertEquals(BackspaceAction.EditBuffer(""), backspaceAction("😀"))
        assertEquals(BackspaceAction.EditBuffer("a"), backspaceAction("a\uD83D\uDE00"))
        assertEquals(BackspaceAction.EditBuffer("line1\nline"), backspaceAction("line1\nline2"))
        assertEquals(BackspaceAction.EditBuffer("  "), backspaceAction("   "))
    }

    @Test
    fun sendTextActionReturnsNullOnlyForEmptyBuffer() {
        assertNull(sendTextAction(""))
        assertEquals("abc", sendTextAction("abc"))
        assertEquals("  hello\nworld  ", sendTextAction("  hello\nworld  "))
        assertEquals("😀", sendTextAction("😀"))
        assertEquals("   ", sendTextAction("   "))
    }

    @Test
    fun mediaKeysMapLabelsToExactKeyNamesInOrder() {
        assertEquals(
            listOf(
                MediaKey("Previous", "prev_track"),
                MediaKey("Play/Pause", "play_pause"),
                MediaKey("Next", "next_track"),
                MediaKey("Vol down", "volume_down"),
                MediaKey("Vol up", "volume_up"),
                MediaKey("Mute", "mute"),
            ),
            mediaKeys,
        )
    }

    @Test
    fun mediaKeyNamesAreLowercaseAndUnique() {
        val names = mediaKeys.map { it.key }
        assertEquals(names.size, names.toSet().size)
        for (name in names) {
            assertEquals("key $name must be lowercase", name.lowercase(), name)
            assertTrue("key $name must use snake_case", name.matches(Regex("[a-z_]+")))
        }
    }
}
