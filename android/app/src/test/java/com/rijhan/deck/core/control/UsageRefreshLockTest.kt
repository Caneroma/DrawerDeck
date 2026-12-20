package com.rijhan.deck.core.control

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class UsageRefreshLockTest {
    @Test
    fun remainingSecondsRoundUpAndStopAtZero() {
        assertEquals(0, refreshLockRemainingSeconds(nowMs = 1_000L, lockedUntilMs = 1_000L))
        assertEquals(0, refreshLockRemainingSeconds(nowMs = 1_000L, lockedUntilMs = 900L))
        assertEquals(1, refreshLockRemainingSeconds(nowMs = 1_000L, lockedUntilMs = 1_001L))
        assertEquals(41, refreshLockRemainingSeconds(nowMs = 1_000L, lockedUntilMs = 42_000L))
        assertEquals(42, refreshLockRemainingSeconds(nowMs = 1_000L, lockedUntilMs = 42_001L))
    }

    @Test
    fun retryAfterIsReadFromTheHostMessage() {
        assertEquals(42, parseRetryAfterSeconds("Refresh rate limited; try again in 42s."))
        assertEquals(1, parseRetryAfterSeconds("Refresh rate limited; try again in 1s."))
        assertEquals(7, parseRetryAfterSeconds("Refresh rate limited; Try Again In 7s."))
        assertEquals(42, parseRetryAfterSeconds("Refresh rate limited; try again in 42s"))
    }

    @Test
    fun retryAfterIsNullWhenTheMessageHasNoWait() {
        assertNull(parseRetryAfterSeconds("Refresh is cooling down."))
        assertNull(parseRetryAfterSeconds("Refresh rate limited; try again shortly"))
        assertNull(parseRetryAfterSeconds(""))
    }

    @Test
    fun rateLimitedNoticeUsesPlainCopy() {
        val notice = rateLimitedNotice(42)
        assertEquals("Checked recently. Try again in 42s.", notice)
        assertEquals(false, notice.contains('!'))
        assertEquals(false, notice.contains('\u2014'))
    }

    @Test
    fun locksStartAtTheTapAndNeverShortenOnRateLimit() {
        assertEquals(31_000L, lockUntilAfterTap(nowMs = 1_000L))
        assertEquals(43_000L, lockUntilAfterRateLimit(nowMs = 1_000L, retryAfterSeconds = 42, currentLockedUntilMs = 0L))
        assertEquals(50_000L, lockUntilAfterRateLimit(nowMs = 1_000L, retryAfterSeconds = 10, currentLockedUntilMs = 50_000L))
    }

    @Test
    fun unlockedTargetsKeepOnlyThoseWhoseLockHasPassed() {
        val locks = mapOf("claude" to 31_000L, "opencode" to 5_000L)
        assertEquals(
            listOf("opencode", "antigravity"),
            refreshUnlockedTargets(listOf("claude", "opencode", "antigravity"), locks, nowMs = 10_000L),
        )
    }

    @Test
    fun pullCooldownOnlyWhenEveryTargetIsLockedAndEndsWithTheFirstUnlock() {
        val locks = mapOf("claude" to 31_000L, "opencode" to 25_000L)
        assertEquals(25_000L, pullCooldownUntil(listOf("claude", "opencode"), locks, nowMs = 10_000L))
        assertEquals(0L, pullCooldownUntil(listOf("claude", "antigravity"), locks, nowMs = 10_000L))
        assertEquals(0L, pullCooldownUntil(emptyList(), locks, nowMs = 10_000L))
    }
}
