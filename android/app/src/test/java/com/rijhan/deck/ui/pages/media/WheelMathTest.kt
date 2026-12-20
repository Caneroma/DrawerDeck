package com.rijhan.deck.ui.pages.media

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WheelMathTest {
    // ---- Drag mapping and clamping ----

    @Test
    fun dragMovesTheValueByPointEighteenPercentPerDp() {
        assertEquals(30f, WheelMath.dragDeltaPercent(100f), 0.0001f)
        assertEquals(-15f, WheelMath.dragDeltaPercent(-50f), 0.0001f)
        assertEquals(52f, WheelMath.dragTo(22f, 100f), 0.0001f)
    }

    @Test
    fun dragStopsAtZeroAndOneHundred() {
        assertEquals(100f, WheelMath.dragTo(95f, 100f), 0.0001f)
        assertEquals(0f, WheelMath.dragTo(5f, -100f), 0.0001f)
        assertEquals(100f, WheelMath.clampPercent(140f), 0.0001f)
        assertEquals(0f, WheelMath.clampPercent(-3f), 0.0001f)
        assertEquals(0f, WheelMath.clampPercent(Float.NaN), 0.0001f)
    }

    @Test
    fun fullRangeNeedsAboutThreeHundredThirtyThreeDpOfDrag() {
        assertEquals(100f, WheelMath.dragDeltaPercent(100f / WheelMath.PERCENT_PER_DP), 0.01f)
    }

    // ---- Ridge offset follows the value ----

    @Test
    fun ridgeOffsetIsTheValueInDp() {
        assertEquals(0f, WheelMath.ridgeOffsetDp(0f), 0.0001f)
        assertEquals(100f, WheelMath.ridgeOffsetDp(30f), 0.0001f)
        // A drag of d dp moves the ridges d dp, so the offset grows by the same amount.
        val before = WheelMath.ridgeOffsetDp(30f)
        val after = WheelMath.ridgeOffsetDp(WheelMath.dragTo(30f, 25f))
        assertEquals(25f, after - before, 0.001f)
    }

    // ---- Momentum projection (Apple form, decelerationRate 0.998) ----

    @Test
    fun projectionIsVelocityTimesRatioOfDeceleration() {
        // (1000 / 1000) * 0.998 / (1 - 0.998) = 499 dp
        assertEquals(499f, WheelMath.projectionDp(1000f), 0.01f)
        assertEquals(499f * 0.30f, WheelMath.projectionPercent(1000f), 0.01f)
        assertEquals(-499f, WheelMath.projectionDp(-1000f), 0.01f)
    }

    @Test
    fun momentumStopsInsideTheRangeWhereTheProjectionLands() {
        assertEquals(10f + 0.2f * 499f * 0.30f, WheelMath.momentumStopPercent(10f, 200f), 0.01f)
    }

    @Test
    fun momentumStopIsClampedAtTheEnds() {
        assertEquals(100f, WheelMath.momentumStopPercent(50f, 1000f), 0.0001f)
        assertEquals(0f, WheelMath.momentumStopPercent(50f, -1000f), 0.0001f)
    }

    @Test
    fun excessBeyondTheEndIsReportedInDp() {
        // 90 plus 149.7 points is 239.7; 139.7 points past the end is 465.7 dp of drag.
        assertEquals((90f + 499f * 0.30f - 100f) / 0.30f, WheelMath.momentumExcessDp(90f, 1000f), 0.05f)
        assertEquals(0f, WheelMath.momentumExcessDp(10f, 200f), 0.0001f)
        assertTrue(WheelMath.momentumExcessDp(10f, -1000f) < 0f)
    }

    @Test
    fun momentumTravelsFromStartTowardTheProjectionOverTime() {
        assertEquals(20f, WheelMath.momentumPercentAt(20f, 1000f, 0f), 0.0001f)
        val near = WheelMath.momentumPercentAt(0f, 1000f, 0.5f)
        val far = WheelMath.momentumPercentAt(0f, 1000f, 2f)
        assertTrue(near > 0f && near < far)
        assertEquals(499f * 0.30f, WheelMath.momentumPercentAt(0f, 1000f, 30f), 0.01f)
    }

    @Test
    fun momentumSettlesAfterAFewSeconds() {
        assertFalse(WheelMath.momentumSettled(1000f, 0.5f))
        assertTrue(WheelMath.momentumSettled(1000f, 6f))
        assertTrue(WheelMath.momentumSettled(0f, 0f))
    }

    // ---- Rubber band at the ends ----

    @Test
    fun rubberBandIsZeroWithoutExcessAndNeverExceedsTwelveDp() {
        assertEquals(0f, WheelMath.rubberBandTravelDp(0f), 0.0001f)
        var previous = 0f
        for (excess in listOf(1f, 5f, 20f, 100f, 1000f, 100000f)) {
            val travel = WheelMath.rubberBandTravelDp(excess)
            assertTrue("grows with excess at $excess", travel > previous)
            assertTrue("at most 12 dp at $excess", travel <= WheelMath.RUBBER_BAND_MAX_DP)
            previous = travel
        }
    }

    @Test
    fun rubberBandResistsFromTheStart() {
        // Small excess moves the ridges less than the finger did: roughly half a dp per dp.
        val small = WheelMath.rubberBandTravelDp(1f)
        assertTrue("resistance at 1 dp, was $small", small in 0.4f..0.6f)
    }

    @Test
    fun rubberBandKeepsTheDirectionOfTheExcess() {
        assertEquals(-WheelMath.rubberBandTravelDp(30f), WheelMath.rubberBandTravelDp(-30f), 0.0001f)
        assertTrue(WheelMath.rubberBandTravelDp(-30f) < 0f)
    }

    // ---- Haptic ticks ----

    @Test
    fun stepsCountEveryTwoPointsCrossedInEitherDirection() {
        assertEquals(1, WheelMath.stepsCrossed(1.9f, 2.1f))
        assertEquals(0, WheelMath.stepsCrossed(2.1f, 2.9f))
        assertEquals(3, WheelMath.stepsCrossed(0.5f, 6.5f))
        assertEquals(-3, WheelMath.stepsCrossed(6.5f, 0.5f))
    }

    @Test
    fun lightTickFiresOnAStepAndNotInside() {
        assertEquals(WheelTick.None, WheelMath.tickFor(50f, 50.5f))
        assertEquals(WheelTick.Light, WheelMath.tickFor(1.5f, 2.5f))
        assertEquals(WheelTick.Light, WheelMath.tickFor(2.5f, 1.5f))
    }

    @Test
    fun fastJumpAcrossSeveralStepsIsOneTickNotNone() {
        assertEquals(WheelTick.Light, WheelMath.tickFor(10f, 20f))
    }

    @Test
    fun reachingAnEndGivesTheFirmTick() {
        assertEquals(WheelTick.Firm, WheelMath.tickFor(0.5f, 0f))
        assertEquals(WheelTick.Firm, WheelMath.tickFor(99.5f, 100f))
        assertEquals(WheelTick.Firm, WheelMath.tickFor(3f, 0f))
        assertEquals(WheelTick.None, WheelMath.tickFor(0f, 0f))
        assertEquals(WheelTick.None, WheelMath.tickFor(100f, 100f))
    }

    @Test
    fun rateGateAllowsOneTickPerInterval() {
        val gate = RateGate(40L)
        assertTrue(gate.tryPass(1_000))
        assertFalse(gate.tryPass(1_039))
        assertTrue(gate.tryPass(1_040))
    }

    // ---- Unmute on drag: one explicit unmute per gesture, before the first volume write ----

    @Test
    fun aGestureStartedWhileMutedSendsOneUnmuteFirst() {
        val gesture = WheelGesture()
        assertEquals(listOf(WheelCommand.Unmute), gesture.onMove(muted = true))
        // The page now reports unmuted, or the host has not caught up yet: still no second unmute.
        assertTrue(gesture.onMove(muted = true).isEmpty())
        assertTrue(gesture.onMove(muted = false).isEmpty())
        assertTrue(gesture.onMove(muted = true).isEmpty())
    }

    @Test
    fun aGestureNotMutedSendsNothing() {
        val gesture = WheelGesture()
        repeat(20) { assertTrue(gesture.onMove(muted = false).isEmpty()) }
    }

    @Test
    fun draggingToZeroDoesNotMuteByItself() {
        val gesture = WheelGesture()
        var volume = 30f
        repeat(200) {
            volume = WheelMath.dragTo(volume, -10f)
            assertTrue(gesture.onMove(muted = false).isEmpty())
        }
        assertEquals(0f, volume, 0.0001f)
        assertEquals(listOf(WheelCommand.Unmute), WheelCommand.values().toList())
    }

    @Test
    fun aNewGestureMayUnmuteAgain() {
        val gesture = WheelGesture()
        assertEquals(listOf(WheelCommand.Unmute), gesture.onMove(muted = true))
        gesture.onEnd()
        assertEquals(listOf(WheelCommand.Unmute), gesture.onMove(muted = true))
    }

    // ---- Ridges and accessibility text ----

    @Test
    fun ridgesFadeTowardTheEnds() {
        assertEquals(1f, WheelMath.ridgeEmphasis(0f, 100f), 0.0001f)
        assertEquals(0.2f, WheelMath.ridgeEmphasis(100f, 100f), 0.0001f)
        assertTrue(WheelMath.ridgeEmphasis(30f, 100f) > WheelMath.ridgeEmphasis(60f, 100f))
    }

    @Test
    fun describesTheVolumeForTalkBack() {
        assertEquals("Volume, 49 percent", WheelMath.describeVolume(49.4f))
        assertEquals("Volume, 100 percent", WheelMath.describeVolume(120f))
    }
}
