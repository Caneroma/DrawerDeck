package com.rijhan.deck.ui.pages.media

import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.floor
import kotlin.math.ln
import kotlin.math.roundToInt
import kotlin.math.sign

/** What a volume wheel position crossing should feel like. */
enum class WheelTick { None, Light, Firm }

/** A command the wheel asks the page to send before its volume writes. */
enum class WheelCommand { Unmute }

/**
 * Decides what one wheel gesture sends to the PC, for the state the page sends. A gesture that
 * moves the wheel while muted sends one unmute, through the same path as the mute button, before
 * its first volume update. Momentum is part of the same gesture, so it sends nothing more. The
 * wheel never mutes by itself: dragging to zero only changes the volume. [onEnd] starts the next
 * gesture, which may unmute again.
 */
class WheelGesture {
    private var unmuteSent = false

    /** Commands for a move of the wheel, given whether the page is muted when it happens. */
    fun onMove(muted: Boolean): List<WheelCommand> =
        if (muted && !unmuteSent) {
            unmuteSent = true
            listOf(WheelCommand.Unmute)
        } else {
            emptyList()
        }

    fun onEnd() {
        unmuteSent = false
    }
}

/** Limits an event to one per [intervalMs]. Used for haptic ticks. */
class RateGate(private val intervalMs: Long) {
    private var lastPassMs: Long? = null

    fun tryPass(nowMs: Long): Boolean {
        val last = lastPassMs
        if (last != null && nowMs - last < intervalMs) return false
        lastPassMs = nowMs
        return true
    }
}

/**
 * Pure maths for the volume thumbwheel. Values are volume in percentage points (0 to 100). Drag,
 * travel and velocity are in dp, and velocity is dp per second.
 */
object WheelMath {
    /** Volume points moved per dp of horizontal drag. A full range is about 333 dp of drag. */
    const val PERCENT_PER_DP = 0.30f

    /** Ridge spacing along the wheel, in dp. */
    const val RIDGE_SPACING_DP = 8f

    /** Apple's UIScrollView deceleration rate, per millisecond. */
    const val DECELERATION_RATE = 0.998

    /** Most ridge travel past an end during the rubber band. */
    const val RUBBER_BAND_MAX_DP = 12f

    /** Volume points between light ticks. */
    const val HAPTIC_STEP_PERCENT = 2f

    /** A release slower than this stops at once, with no momentum. */
    const val MIN_MOMENTUM_DP_PER_S = 50f

    /** Momentum counts as stopped once less than this many dp of travel is left. */
    const val SETTLE_DP = 0.1f

    /** Ridges at the far ends keep this share of their centre strength. */
    const val RIDGE_EDGE_EMPHASIS = 0.2f

    private const val FULL_PERCENT = 100f
    private const val RUBBER_SLOPE = 0.55f
    private const val PROJECTION_BASE_MS = 1000.0

    private val projectionFactor: Double = DECELERATION_RATE / (1.0 - DECELERATION_RATE)

    /** How fast the momentum decays per second: the velocity falls by the deceleration rate each millisecond. */
    private val decayPerSecond: Double = -ln(DECELERATION_RATE) * 1000.0

    fun clampPercent(value: Float): Float =
        if (value.isNaN()) 0f else value.coerceIn(0f, FULL_PERCENT)

    fun dragDeltaPercent(dragDp: Float): Float = dragDp * PERCENT_PER_DP

    /** The volume after a drag of [dragDp] from [current], clamped to the range. */
    fun dragTo(current: Float, dragDp: Float): Float = clampPercent(current + dragDeltaPercent(dragDp))

    /** Ridge offset in dp for a volume. The ridges move exactly with the value. */
    fun ridgeOffsetDp(percent: Float): Float = percent / PERCENT_PER_DP

    /** Distance a release at [velocityDpPerSec] carries, in dp: (v / 1000) * d / (1 - d). */
    fun projectionDp(velocityDpPerSec: Float): Float =
        ((velocityDpPerSec / PROJECTION_BASE_MS) * projectionFactor).toFloat()

    fun projectionPercent(velocityDpPerSec: Float): Float = projectionDp(velocityDpPerSec) * PERCENT_PER_DP

    /** Where momentum comes to rest, clamped to the range. */
    fun momentumStopPercent(startPercent: Float, velocityDpPerSec: Float): Float =
        clampPercent(startPercent + projectionPercent(velocityDpPerSec))

    /**
     * How far past an end the momentum would carry the wheel, in dp of drag. Zero when it stops
     * inside the range. Negative past zero.
     */
    fun momentumExcessDp(startPercent: Float, velocityDpPerSec: Float): Float {
        val raw = startPercent + projectionPercent(velocityDpPerSec)
        return when {
            raw > FULL_PERCENT -> (raw - FULL_PERCENT) / PERCENT_PER_DP
            raw < 0f -> raw / PERCENT_PER_DP
            else -> 0f
        }
    }

    /** The unclamped volume [elapsedSeconds] into the momentum. */
    fun momentumPercentAt(startPercent: Float, velocityDpPerSec: Float, elapsedSeconds: Float): Float =
        startPercent + projectionPercent(velocityDpPerSec) *
            (1.0 - exp(-decayPerSecond * elapsedSeconds)).toFloat()

    /** True once the momentum has less than [SETTLE_DP] of travel left. */
    fun momentumSettled(velocityDpPerSec: Float, elapsedSeconds: Float): Boolean =
        abs(projectionDp(velocityDpPerSec)) * exp(-decayPerSecond * elapsedSeconds).toFloat() < SETTLE_DP

    /**
     * Ridge travel past an end for an [excessDp] beyond it. It resists from the start and never
     * passes [RUBBER_BAND_MAX_DP]. The sign of the excess is kept.
     */
    fun rubberBandTravelDp(excessDp: Float): Float {
        val size = abs(excessDp)
        val magnitude = RUBBER_BAND_MAX_DP * (1f - 1f / (size * RUBBER_SLOPE / RUBBER_BAND_MAX_DP + 1f))
        return magnitude * sign(excessDp)
    }

    /** Volume points crossed from [from] to [to]: positive going up, negative going down. */
    fun stepsCrossed(from: Float, to: Float, step: Float = HAPTIC_STEP_PERCENT): Int =
        (floor(to / step) - floor(from / step)).toInt()

    /** Firm at either end, light on a step, none otherwise. A fast jump across steps is one tick. */
    fun tickFor(from: Float, to: Float): WheelTick = when {
        (from > 0f && to <= 0f) || (from < FULL_PERCENT && to >= FULL_PERCENT) -> WheelTick.Firm
        stepsCrossed(from, to) != 0 -> WheelTick.Light
        else -> WheelTick.None
    }

    /** Ridge strength from 1 at the centre to [RIDGE_EDGE_EMPHASIS] at the half width. */
    fun ridgeEmphasis(distanceFromCentreDp: Float, halfWidthDp: Float): Float {
        if (halfWidthDp <= 0f) return 1f
        val t = (abs(distanceFromCentreDp) / halfWidthDp).coerceIn(0f, 1f)
        return 1f - (1f - RIDGE_EDGE_EMPHASIS) * t * t
    }

    /** TalkBack text for the wheel, for example "Volume, 49 percent". */
    fun describeVolume(percent: Float): String =
        "Volume, ${clampPercent(percent).roundToInt()} percent"
}
