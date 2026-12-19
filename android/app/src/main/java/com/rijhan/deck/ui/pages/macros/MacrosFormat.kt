package com.rijhan.deck.ui.pages.macros

import androidx.compose.ui.graphics.Color
import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MacroRunState
import java.util.Locale

/** Pure formatting and selection helpers for the Macros page. */
object MacrosFormat {
    private val HEX_COLOR = Regex("^#[0-9a-fA-F]{6}$")

    fun formatDuration(ms: Long): String {
        val clamped = ms.coerceAtLeast(0L)
        if (clamped < 60_000L) {
            return String.format(Locale.US, "%.1fs", clamped / 1_000.0)
        }
        val totalMinutes = clamped / 60_000L
        val seconds = (clamped % 60_000L) / 1_000L
        return String.format(Locale.US, "%dm %02ds", totalMinutes, seconds)
    }

    fun statusLabel(state: MacroRunState): String = when (state) {
        MacroRunState.MACRO_RUN_STATE_RUNNING -> "Running"
        MacroRunState.MACRO_RUN_STATE_SUCCEEDED -> "Succeeded"
        MacroRunState.MACRO_RUN_STATE_FAILED -> "Failed"
        MacroRunState.MACRO_RUN_STATE_TIMED_OUT -> "Timed out"
        MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
        MacroRunState.UNRECOGNIZED,
        -> "Unknown"
    }

    fun runSummary(run: MacroRun): String {
        val state = run.state
        if (state == MacroRunState.MACRO_RUN_STATE_RUNNING) return "Running"
        val durationMs = (run.finishedAtMs - run.startedAtMs).coerceAtLeast(0L)
        val base = "${statusLabel(state)} · ${formatDuration(durationMs)}"
        return if (state == MacroRunState.MACRO_RUN_STATE_FAILED && run.hasExitCode()) {
            "$base · exit ${run.exitCode}"
        } else {
            base
        }
    }

    fun latestRun(runs: List<MacroRun>): MacroRun? = runs.maxByOrNull { it.startedAtMs }

    fun latestFinished(runs: List<MacroRun>, macroId: String): MacroRun? =
        runs.filter { run -> run.macroId == macroId && isTerminal(run.state) }
            .maxByOrNull { it.startedAtMs }

    fun isRunning(runs: List<MacroRun>, macroId: String): Boolean =
        runs.any { run ->
            run.macroId == macroId && run.state == MacroRunState.MACRO_RUN_STATE_RUNNING
        }

    /** Parses a strict `#RRGGBB` host color; returns null for anything else. */
    fun parseHexColor(hex: String): Color? {
        val trimmed = hex.trim()
        if (!HEX_COLOR.matches(trimmed)) return null
        val rgb = trimmed.substring(1).toLong(16)
        return Color(0xFF000000L or rgb)
    }

    private fun isTerminal(state: MacroRunState): Boolean = when (state) {
        MacroRunState.MACRO_RUN_STATE_SUCCEEDED,
        MacroRunState.MACRO_RUN_STATE_FAILED,
        MacroRunState.MACRO_RUN_STATE_TIMED_OUT,
        -> true
        MacroRunState.MACRO_RUN_STATE_RUNNING,
        MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
        MacroRunState.UNRECOGNIZED,
        -> false
    }
}
