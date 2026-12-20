package com.rijhan.deck.core.control

import com.rijhan.deck.proto.MacroRun
import com.rijhan.deck.proto.MacroRunState

/**
 * The notice for a macro run: running while the host works, then its final state. A new state is a
 * new notice, so the final state gets its own clock. Pure Kotlin.
 */
object RunNotice {
    /** Kind of notice for a run state, or null when the state has no notice. */
    fun kindOf(stateValue: Int): NoticeKind? = when (MacroRunState.forNumber(stateValue)) {
        MacroRunState.MACRO_RUN_STATE_RUNNING -> NoticeKind.RUNNING
        MacroRunState.MACRO_RUN_STATE_SUCCEEDED -> NoticeKind.INFO
        MacroRunState.MACRO_RUN_STATE_FAILED,
        MacroRunState.MACRO_RUN_STATE_TIMED_OUT,
        -> NoticeKind.ERROR
        MacroRunState.MACRO_RUN_STATE_UNSPECIFIED,
        MacroRunState.UNRECOGNIZED,
        null,
        -> null
    }

    /** Clock key for one state of one run. */
    fun key(run: MacroRun): String = "${run.runId}:${run.stateValue}"

    /** Deadline after which the run's notice must be gone, or null when the run has no notice. */
    fun expiresAtMs(run: MacroRun, clock: NoticeClock, nowMs: Long): Long? {
        val kind = kindOf(run.stateValue) ?: return null
        return NoticePolicy.expiresAtMs(kind, clock.shownAtMs(key(run), nowMs))
    }
}
