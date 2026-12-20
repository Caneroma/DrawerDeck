package com.rijhan.deck.ui.theme

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.abs

class DeckMotionTest {
    @Test
    fun settleIsCriticallyDampedWithA035sResponse() {
        val spec = DeckMotion.settle as DeckMotionSpec.Spring
        assertEquals(1f, spec.dampingRatio, 0f)
        val expected = (2 * PI / 0.35).let { it * it }
        assertTrue(abs(spec.stiffness - expected) < 0.01)
    }

    @Test
    fun stiffnessForResponseMatchesTheSpringPeriod() {
        // A 1 s response gives an angular frequency of 2 pi rad/s, so stiffness is (2 pi)^2.
        assertEquals((2 * PI * 2 * PI).toFloat(), DeckMotion.stiffnessForResponse(1f), 0.01f)
    }

    @Test
    fun flickIsLightlyBouncyAndKeepsTheSameResponse() {
        val flick = DeckMotion.flick as DeckMotionSpec.Spring
        val settle = DeckMotion.settle as DeckMotionSpec.Spring
        assertEquals(0.6f, flick.dampingRatio, 0f)
        assertTrue(flick.dampingRatio < 1f)
        assertEquals(settle.stiffness, flick.stiffness, 0f)
    }

    @Test
    fun fadesAndPressesAreShortTweens() {
        assertEquals(DeckMotionSpec.Tween(160), DeckMotion.fade)
        assertEquals(DeckMotionSpec.Tween(90), DeckMotion.press)
        assertTrue(DeckMotion.PRESS_MS < DeckMotion.FADE_MS)
        assertTrue(DeckMotion.FADE_MS <= 200)
    }

    @Test
    fun reduceMotionReplacesEveryMotionWithASnap() {
        for (spec in listOf(DeckMotion.settle, DeckMotion.flick, DeckMotion.fade, DeckMotion.press)) {
            assertEquals(DeckMotionSpec.Snap, DeckMotion.resolve(spec, reduceMotion = true))
        }
    }

    @Test
    fun withoutReduceMotionTheSpecIsKept() {
        for (spec in listOf(DeckMotion.settle, DeckMotion.flick, DeckMotion.fade, DeckMotion.press)) {
            assertEquals(spec, DeckMotion.resolve(spec, reduceMotion = false))
        }
    }

    @Test
    fun onlyAnAnimatorScaleOfZeroCountsAsReduceMotion() {
        assertTrue(isReduceMotionScale(0f))
        assertFalse(isReduceMotionScale(0.5f))
        assertFalse(isReduceMotionScale(1f))
        assertFalse(isReduceMotionScale(10f))
    }
}
