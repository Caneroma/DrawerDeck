package com.rijhan.deck.core.net

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class BackoffTest {
    @Test
    fun zeroFractionAlwaysReturnsZero() {
        for (attempt in -2..30) {
            assertEquals(0L, Backoff.delayMs(attempt, 0.0))
        }
    }

    @Test
    fun doublesFromBaseWithZeroBasedAttempts() {
        assertEquals(250L, Backoff.delayMs(0, 0.5))
        assertEquals(500L, Backoff.delayMs(0, 1.0))
        assertEquals(500L, Backoff.delayMs(1, 0.5))
        assertEquals(1000L, Backoff.delayMs(1, 1.0))
        assertEquals(2000L, Backoff.delayMs(2, 1.0))
        assertEquals(4000L, Backoff.delayMs(3, 1.0))
        assertEquals(8000L, Backoff.delayMs(4, 1.0))
        assertEquals(10_000L, Backoff.delayMs(5, 1.0))
    }

    @Test
    fun capsAtTenSecondsForLargeAttempts() {
        for (attempt in listOf(5, 6, 10, 20, 31, 63, 100, Int.MAX_VALUE)) {
            assertEquals(10_000L, Backoff.delayMs(attempt, 1.0))
            assertEquals(5_000L, Backoff.delayMs(attempt, 0.5))
            assertTrue(Backoff.delayMs(attempt, 0.999999) <= 10_000L)
        }
    }

    @Test
    fun fractionIsClampedAndNearOneStaysWithinCap() {
        assertEquals(0L, Backoff.delayMs(3, -1.0))
        assertEquals(0L, Backoff.delayMs(3, -100.0))
        assertEquals(4000L, Backoff.delayMs(3, 1.5))
        assertEquals(4000L, Backoff.delayMs(3, 1.0))
        assertEquals(0L, Backoff.delayMs(3, Double.NaN))
        val nearOne = Backoff.delayMs(10, 0.999999)
        assertTrue(nearOne in 1..10_000)
    }

    @Test
    fun negativeAttemptsBehaveLikeAttemptZero() {
        assertEquals(500L, Backoff.delayMs(-1, 1.0))
        assertEquals(250L, Backoff.delayMs(-1, 0.5))
        assertEquals(500L, Backoff.delayMs(Int.MIN_VALUE, 1.0))
        assertEquals(0L, Backoff.delayMs(-1, 0.0))
    }

    @Test
    fun delaysNeverExceedTheExponentialCap() {
        for (attempt in 0..8) {
            val cap = minOf(10_000L, 500L shl attempt)
            for (step in 0..100) {
                val fraction = step / 100.0
                val delay = Backoff.delayMs(attempt, fraction)
                assertTrue(delay in 0..cap)
                assertEquals((cap * fraction).toLong(), delay)
            }
        }
    }
}
