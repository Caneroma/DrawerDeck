package com.rijhan.deck.ui.pages.input

import com.rijhan.deck.proto.Modifier

/**
 * Pure JVM accumulator converting raw touch deltas in pixels into the integer
 * relative pointer and wheel-notch deltas carried by the wire protocol.
 *
 * Fractional remainders are kept between calls; overflow past the protocol clamp
 * is dropped and resets the affected axis accumulator.
 */
class PointerAccumulator {
    private var moveX = 0.0
    private var moveY = 0.0
    private var scrollX = 0.0
    private var scrollY = 0.0

    fun addMove(dxPx: Float, dyPx: Float): Pair<Int, Int> {
        val dx = if (dxPx.isFinite()) dxPx.toDouble() else 0.0
        val dy = if (dyPx.isFinite()) dyPx.toDouble() else 0.0
        moveX += dx
        moveY += dy

        val rawX = moveX.toInt()
        val outX: Int
        if (rawX > MAX_MOVE) {
            outX = MAX_MOVE
            moveX = 0.0
        } else if (rawX < -MAX_MOVE) {
            outX = -MAX_MOVE
            moveX = 0.0
        } else {
            outX = rawX
            moveX -= outX
        }

        val rawY = moveY.toInt()
        val outY: Int
        if (rawY > MAX_MOVE) {
            outY = MAX_MOVE
            moveY = 0.0
        } else if (rawY < -MAX_MOVE) {
            outY = -MAX_MOVE
            moveY = 0.0
        } else {
            outY = rawY
            moveY -= outY
        }

        return outX to outY
    }

    fun addScroll(dxPx: Float, dyPx: Float, notchPx: Float): Pair<Int, Int> {
        if (!dxPx.isFinite() || !dyPx.isFinite() || !notchPx.isFinite() || notchPx <= 0f) {
            return 0 to 0
        }
        val notch = notchPx.toDouble()
        scrollX += dxPx.toDouble()
        scrollY += dyPx.toDouble()

        val rawX = (-(scrollX / notch)).toInt()
        val outX: Int
        if (rawX > MAX_SCROLL) {
            outX = MAX_SCROLL
            scrollX = 0.0
        } else if (rawX < -MAX_SCROLL) {
            outX = -MAX_SCROLL
            scrollX = 0.0
        } else {
            outX = rawX
            scrollX += outX * notch
        }

        val rawY = (-(scrollY / notch)).toInt()
        val outY: Int
        if (rawY > MAX_SCROLL) {
            outY = MAX_SCROLL
            scrollY = 0.0
        } else if (rawY < -MAX_SCROLL) {
            outY = -MAX_SCROLL
            scrollY = 0.0
        } else {
            outY = rawY
            scrollY += outY * notch
        }

        return outX to outY
    }

    fun reset() {
        moveX = 0.0
        moveY = 0.0
        scrollX = 0.0
        scrollY = 0.0
    }

    private companion object {
        const val MAX_MOVE = 1000
        const val MAX_SCROLL = 20
    }
}

data class Shortcut(
    val label: String,
    val modifiers: List<Modifier>,
    val key: String,
)

val commonShortcuts: List<Shortcut> = listOf(
    Shortcut("Copy", listOf(Modifier.MODIFIER_CTRL), "c"),
    Shortcut("Paste", listOf(Modifier.MODIFIER_CTRL), "v"),
    Shortcut("Cut", listOf(Modifier.MODIFIER_CTRL), "x"),
    Shortcut("Undo", listOf(Modifier.MODIFIER_CTRL), "z"),
    Shortcut("Redo", listOf(Modifier.MODIFIER_CTRL), "y"),
    Shortcut("Select All", listOf(Modifier.MODIFIER_CTRL), "a"),
    Shortcut("Save", listOf(Modifier.MODIFIER_CTRL), "s"),
    Shortcut("Find", listOf(Modifier.MODIFIER_CTRL), "f"),
    Shortcut("Alt+Tab", listOf(Modifier.MODIFIER_ALT), "tab"),
)

/** A consumer media key. The key string is the wire name the host maps to a media key code. */
data class MediaKey(
    val label: String,
    val key: String,
)

val mediaKeys: List<MediaKey> = listOf(
    MediaKey("Previous", "prev_track"),
    MediaKey("Play/Pause", "play_pause"),
    MediaKey("Next", "next_track"),
    MediaKey("Vol down", "volume_down"),
    MediaKey("Vol up", "volume_up"),
    MediaKey("Mute", "mute"),
)

sealed interface BackspaceAction {
    data class EditBuffer(val text: String) : BackspaceAction
    data object SendHostBackspace : BackspaceAction
}

fun backspaceAction(buffer: String): BackspaceAction {
    if (buffer.isEmpty()) return BackspaceAction.SendHostBackspace
    val start = buffer.offsetByCodePoints(buffer.length, -1)
    return BackspaceAction.EditBuffer(buffer.substring(0, start))
}

fun sendTextAction(buffer: String): String? = if (buffer.isEmpty()) null else buffer
