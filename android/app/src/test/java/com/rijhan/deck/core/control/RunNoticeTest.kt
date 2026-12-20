package com.rijhan.deck.core.control

import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MacroRunState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RunNoticeTest {
    private fun run(
        runId: String = "run-1",
        state: MacroRunState = MacroRunState.MACRO_RUN_STATE_RUNNING,
    ): MacroRun = MacroRun.newBuilder()
        .setRunId(runId)
        .setMacroId("open_link")
        .setMacroLabel("Open link")
        .setState(state)
        .setStartedAtMs(1_000L)
        .build()

    @Test
    fun runningRunIsANoticeForFifteenSecondsWhenTheHostNeverFinishes() {
        val clock = NoticeClock()
        val running = run(state = MacroRunState.MACRO_RUN_STATE_RUNNING)

        assertEquals(25_000L, RunNotice.expiresAtMs(running, clock, nowMs = 10_000L))
        assertTrue(RunNotice.expiresAtMs(running, clock, nowMs = 24_999L)!! > 24_999L)
        assertFalse(RunNotice.expiresAtMs(running, clock, nowMs = 25_000L)!! > 25_000L)
    }

    @Test
    fun finalStateReplacesTheRunningNoticeAndLeavesAfterFourSeconds() {
        val clock = NoticeClock()
        RunNotice.expiresAtMs(run(state = MacroRunState.MACRO_RUN_STATE_RUNNING), clock, nowMs = 10_000L)

        val finished = run(state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED)
        assertEquals(16_000L, RunNotice.expiresAtMs(finished, clock, nowMs = 12_000L))
    }

    @Test
    fun finishedRunStopsBeingANoticeOnceItsTimeHasPassed() {
        // The reported bug: a finished run stayed on screen with no time limit.
        val clock = NoticeClock()
        val succeeded = run(state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED)
        val deadline = RunNotice.expiresAtMs(succeeded, clock, nowMs = 1_000L)!!

        assertFalse(deadline > 5_000L)
        // Coming back to the page later must not show it again.
        assertFalse(RunNotice.expiresAtMs(succeeded, clock, nowMs = 90_000L)!! > 90_000L)
    }

    @Test
    fun failedAndTimedOutRunsUseTheErrorLifetime() {
        val clock = NoticeClock()
        assertEquals(
            7_000L,
            RunNotice.expiresAtMs(run(runId = "a", state = MacroRunState.MACRO_RUN_STATE_FAILED), clock, nowMs = 1_000L),
        )
        assertEquals(
            7_000L,
            RunNotice.expiresAtMs(run(runId = "b", state = MacroRunState.MACRO_RUN_STATE_TIMED_OUT), clock, nowMs = 1_000L),
        )
    }

    @Test
    fun unknownStatesHaveNoNotice() {
        val clock = NoticeClock()
        assertNull(RunNotice.expiresAtMs(run(state = MacroRunState.MACRO_RUN_STATE_UNSPECIFIED), clock, nowMs = 1_000L))
        val unknownNumber = MacroRun.newBuilder().setRunId("run-x").setStateValue(99).build()
        assertNull(RunNotice.expiresAtMs(unknownNumber, clock, nowMs = 1_000L))
    }

    @Test
    fun keyChangesWhenTheStateChanges() {
        val running = run(state = MacroRunState.MACRO_RUN_STATE_RUNNING)
        val finished = run(state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED)
        assertFalse(RunNotice.key(running) == RunNotice.key(finished))
    }
}
