package com.rijhan.deck.core.control

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NoticePolicyTest {
    @Test
    fun infoNoticeLeavesAfterFourSeconds() {
        assertEquals(4_000L, NoticePolicy.lifetimeMs(NoticeKind.INFO))
        assertEquals(5_000L, NoticePolicy.expiresAtMs(NoticeKind.INFO, shownAtMs = 1_000L))
        assertTrue(NoticePolicy.isShowing(NoticeKind.INFO, shownAtMs = 1_000L, nowMs = 4_999L))
        assertFalse(NoticePolicy.isShowing(NoticeKind.INFO, shownAtMs = 1_000L, nowMs = 5_000L))
    }

    @Test
    fun errorNoticeLeavesAfterSixSeconds() {
        assertEquals(6_000L, NoticePolicy.lifetimeMs(NoticeKind.ERROR))
        assertTrue(NoticePolicy.isShowing(NoticeKind.ERROR, shownAtMs = 1_000L, nowMs = 6_999L))
        assertFalse(NoticePolicy.isShowing(NoticeKind.ERROR, shownAtMs = 1_000L, nowMs = 7_000L))
    }

    @Test
    fun runningNoticeLeavesAfterFifteenSeconds() {
        assertEquals(15_000L, NoticePolicy.lifetimeMs(NoticeKind.RUNNING))
        assertTrue(NoticePolicy.isShowing(NoticeKind.RUNNING, shownAtMs = 1_000L, nowMs = 15_999L))
        assertFalse(NoticePolicy.isShowing(NoticeKind.RUNNING, shownAtMs = 1_000L, nowMs = 16_000L))
    }

    @Test
    fun noNoticeIsEverShownPastItsLifetime() {
        for (kind in NoticeKind.entries) {
            val longAfter = NoticePolicy.lifetimeMs(kind) + 1L
            assertFalse(kind.name, NoticePolicy.isShowing(kind, shownAtMs = 0L, nowMs = longAfter))
        }
    }

    @Test
    fun clockKeepsTheFirstTimeAKeyWasShown() {
        val clock = NoticeClock()
        assertEquals(1_000L, clock.shownAtMs("run-a:1", nowMs = 1_000L))
        assertEquals(1_000L, clock.shownAtMs("run-a:1", nowMs = 9_000L))
        assertEquals(9_000L, clock.shownAtMs("run-a:2", nowMs = 9_000L))
    }

    @Test
    fun clockForgetsKeysThatAreNoLongerKept() {
        val clock = NoticeClock()
        clock.shownAtMs("run-a:1", nowMs = 1_000L)
        clock.shownAtMs("run-b:1", nowMs = 2_000L)
        clock.keepOnly(setOf("run-b:1"))
        assertEquals(7_000L, clock.shownAtMs("run-a:1", nowMs = 7_000L))
        assertEquals(2_000L, clock.shownAtMs("run-b:1", nowMs = 7_000L))
    }
}
