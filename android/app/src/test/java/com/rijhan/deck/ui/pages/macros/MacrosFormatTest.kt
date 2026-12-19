package com.rijhan.deck.ui.pages.macros

import androidx.compose.ui.graphics.Color
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MacroRunState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MacrosFormatTest {
    private fun run(
        macroId: String = "open_terminal",
        state: MacroRunState = MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
        startedAtMs: Long = 1_000L,
        finishedAtMs: Long = 2_000L,
        exitCode: Int? = null,
    ): MacroRun = MacroRun.newBuilder()
        .setRunId("run-$macroId-$startedAtMs")
        .setMacroId(macroId)
        .setMacroLabel("Run Terminal")
        .apply {
            if (state == MacroRunState.UNRECOGNIZED) {
                setStateValue(99)
            } else {
                setState(state)
            }
        }
        .apply { if (exitCode != null) setExitCode(exitCode) }
        .setStartedAtMs(startedAtMs)
        .setFinishedAtMs(finishedAtMs)
        .build()

    @Test
    fun formatDurationHandlesZeroNegativeSecondsAndMinutes() {
        assertEquals("0.0s", MacrosFormat.formatDuration(0))
        assertEquals("0.0s", MacrosFormat.formatDuration(-1))
        assertEquals("0.0s", MacrosFormat.formatDuration(-5_000))
        assertEquals("0.8s", MacrosFormat.formatDuration(800))
        assertEquals("12.3s", MacrosFormat.formatDuration(12_345))
        assertEquals("60.0s", MacrosFormat.formatDuration(59_999))
        assertEquals("1m 00s", MacrosFormat.formatDuration(60_000))
        assertEquals("1m 05s", MacrosFormat.formatDuration(65_000))
        assertEquals("60m 00s", MacrosFormat.formatDuration(3_600_000))
        assertEquals("61m 01s", MacrosFormat.formatDuration(3_661_000))
    }

    @Test
    fun statusLabelMapsEveryState() {
        assertEquals("Running", MacrosFormat.statusLabel(MacroRunState.MACRO_RUN_STATE_RUNNING))
        assertEquals("Succeeded", MacrosFormat.statusLabel(MacroRunState.MACRO_RUN_STATE_SUCCEEDED))
        assertEquals("Failed", MacrosFormat.statusLabel(MacroRunState.MACRO_RUN_STATE_FAILED))
        assertEquals("Timed out", MacrosFormat.statusLabel(MacroRunState.MACRO_RUN_STATE_TIMED_OUT))
        assertEquals("Unknown", MacrosFormat.statusLabel(MacroRunState.MACRO_RUN_STATE_UNSPECIFIED))
        assertEquals("Unknown", MacrosFormat.statusLabel(MacroRunState.UNRECOGNIZED))
    }

    @Test
    fun runSummaryFormatsRunningSucceededFailedAndTimedOut() {
        assertEquals(
            "Running",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_RUNNING,
                    startedAtMs = 1_000,
                    finishedAtMs = 6_000,
                ),
            ),
        )
        assertEquals(
            "Succeeded · 1.2s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
                    startedAtMs = 0,
                    finishedAtMs = 1_200,
                    exitCode = 0,
                ),
            ),
        )
        assertEquals(
            "Succeeded · 1.2s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
                    startedAtMs = 0,
                    finishedAtMs = 1_200,
                    exitCode = 7,
                ),
            ),
        )
        assertEquals(
            "Failed · 0.8s · exit 2",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_FAILED,
                    startedAtMs = 0,
                    finishedAtMs = 800,
                    exitCode = 2,
                ),
            ),
        )
        assertEquals(
            "Failed · 0.8s · exit 0",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_FAILED,
                    startedAtMs = 0,
                    finishedAtMs = 800,
                    exitCode = 0,
                ),
            ),
        )
        assertEquals(
            "Failed · 0.8s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_FAILED,
                    startedAtMs = 0,
                    finishedAtMs = 800,
                    exitCode = null,
                ),
            ),
        )
        assertEquals(
            "Timed out · 1.0s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_TIMED_OUT,
                    startedAtMs = 0,
                    finishedAtMs = 1_000,
                    exitCode = 1,
                ),
            ),
        )
        assertEquals(
            "Timed out · 1.0s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_TIMED_OUT,
                    startedAtMs = 0,
                    finishedAtMs = 1_000,
                    exitCode = null,
                ),
            ),
        )
        assertEquals(
            "Failed · 0.0s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_FAILED,
                    startedAtMs = 5_000,
                    finishedAtMs = 1_000,
                ),
            ),
        )
        assertEquals(
            "Unknown · 0.5s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
                    startedAtMs = 1_000,
                    finishedAtMs = 1_500,
                ),
            ),
        )
        assertEquals(
            "Unknown · 0.5s",
            MacrosFormat.runSummary(
                run(
                    state = MacroRunState.UNRECOGNIZED,
                    startedAtMs = 1_000,
                    finishedAtMs = 1_500,
                ),
            ),
        )
    }

    @Test
    fun latestRunPicksHighestStartedAtMs() {
        assertNull(MacrosFormat.latestRun(emptyList()))
        val older = run(startedAtMs = 100, finishedAtMs = 200)
        val newer = run(startedAtMs = 300, finishedAtMs = 400)
        val middle = run(startedAtMs = 200, finishedAtMs = 250)
        assertEquals(newer, MacrosFormat.latestRun(listOf(older, newer, middle)))
        assertEquals(
            newer,
            MacrosFormat.latestRun(listOf(older, newer)),
        )
    }

    @Test
    fun latestFinishedFiltersByMacroAndExcludesRunning() {
        assertNull(MacrosFormat.latestFinished(emptyList(), "open_terminal"))
        val running = run(
            macroId = "open_terminal",
            state = MacroRunState.MACRO_RUN_STATE_RUNNING,
            startedAtMs = 900,
            finishedAtMs = 0,
        )
        val finished = run(
            macroId = "open_terminal",
            state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
            startedAtMs = 100,
            finishedAtMs = 200,
        )
        val olderFailed = run(
            macroId = "open_terminal",
            state = MacroRunState.MACRO_RUN_STATE_FAILED,
            startedAtMs = 50,
            finishedAtMs = 80,
        )
        val otherMacro = run(
            macroId = "lock_screen",
            state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
            startedAtMs = 800,
            finishedAtMs = 850,
        )
        val unspecified = run(
            macroId = "open_terminal",
            state = MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
            startedAtMs = 950,
            finishedAtMs = 960,
        )
        val unrecognized = run(
            macroId = "open_terminal",
            state = MacroRunState.UNRECOGNIZED,
            startedAtMs = 990,
            finishedAtMs = 991,
        )
        val runs = listOf(running, finished, olderFailed, otherMacro, unspecified, unrecognized)
        assertEquals(finished, MacrosFormat.latestFinished(runs, "open_terminal"))
        assertEquals(otherMacro, MacrosFormat.latestFinished(runs, "lock_screen"))
        assertNull(MacrosFormat.latestFinished(runs, "missing"))
        assertNull(MacrosFormat.latestFinished(listOf(running), "open_terminal"))
        assertNull(MacrosFormat.latestFinished(listOf(unspecified, unrecognized), "open_terminal"))
    }

    @Test
    fun isRunningChecksMacroIdAndRunningState() {
        assertFalse(MacrosFormat.isRunning(emptyList(), "open_terminal"))
        val running = run(
            macroId = "open_terminal",
            state = MacroRunState.MACRO_RUN_STATE_RUNNING,
            startedAtMs = 100,
            finishedAtMs = 0,
        )
        val finished = run(
            macroId = "lock_screen",
            state = MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
            startedAtMs = 100,
            finishedAtMs = 200,
        )
        assertTrue(MacrosFormat.isRunning(listOf(running, finished), "open_terminal"))
        assertFalse(MacrosFormat.isRunning(listOf(running, finished), "lock_screen"))
        assertFalse(MacrosFormat.isRunning(listOf(finished), "open_terminal"))
    }

    @Test
    fun parseHexColorAcceptsStrictSixDigitRgb() {
        assertEquals(Color(0xFF5EEAD4), MacrosFormat.parseHexColor("#5EEAD4"))
        assertEquals(Color(0xFF5EEAD4), MacrosFormat.parseHexColor("#5eead4"))
        assertEquals(Color(0xFFA1B2C3), MacrosFormat.parseHexColor("#A1b2C3"))
        assertEquals(Color(0xFF5EEAD4), MacrosFormat.parseHexColor("  #5EEAD4  "))
        assertNull(MacrosFormat.parseHexColor(""))
        assertNull(MacrosFormat.parseHexColor("   "))
        assertNull(MacrosFormat.parseHexColor("5EEAD4"))
        assertNull(MacrosFormat.parseHexColor("#5EEAD"))
        assertNull(MacrosFormat.parseHexColor("#5EEAD4FF"))
        assertNull(MacrosFormat.parseHexColor("#GGGGGG"))
        assertNull(MacrosFormat.parseHexColor("#12345G"))
        assertNull(MacrosFormat.parseHexColor("red"))
    }
}
