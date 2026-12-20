package com.rijhan.deck.core.control

/** Pull to refresh rules. Pure Kotlin, no Android types. */

/** The pages that take a pull to refresh. Keyboard and Touchpad never do. */
enum class RefreshPage { USAGE, SYSTEM, MACROS, MEDIA }

/** Why a pull did not start a refresh. */
enum class RefreshSkip { OFFLINE, COOLDOWN, TOO_SOON, NOTHING_TO_REFRESH }

sealed interface RefreshDecision {
    /** Start the refresh. The spinner stops after [timeoutMs] at the latest, or sooner when data arrives. */
    data class Start(val timeoutMs: Long) : RefreshDecision

    /** Do not refresh and finish the gesture at once. [waitMs] is the cooldown left, zero otherwise. */
    data class Skip(val reason: RefreshSkip, val waitMs: Long = 0L) : RefreshDecision
}

object RefreshPolicy {
    /** The spinner never runs longer than this. */
    const val SPINNER_TIMEOUT_MS = 4_000L

    /** A pull this soon after the last started refresh is ignored. */
    const val MIN_INTERVAL_MS = 1_000L

    /**
     * Decides what a released pull does. [lastRefreshAt] is when the last refresh started on this
     * phone (0 when none has), [cooldownUntil] is the usage lock end time (0 when none applies),
     * [ready] is whether the PC connection is ready, and [hasTargets] is whether the page has
     * anything to refresh. The cooldown only applies to Usage.
     */
    fun decide(
        page: RefreshPage,
        lastRefreshAt: Long,
        now: Long,
        cooldownUntil: Long,
        ready: Boolean,
        hasTargets: Boolean,
    ): RefreshDecision {
        if (!ready) return RefreshDecision.Skip(RefreshSkip.OFFLINE)
        if (page == RefreshPage.USAGE && !hasTargets) {
            return RefreshDecision.Skip(RefreshSkip.NOTHING_TO_REFRESH)
        }
        if (page == RefreshPage.USAGE && cooldownUntil > now) {
            return RefreshDecision.Skip(RefreshSkip.COOLDOWN, waitMs = cooldownUntil - now)
        }
        val sinceLastStart = now - lastRefreshAt
        if (lastRefreshAt > 0L && sinceLastStart in 0 until MIN_INTERVAL_MS) {
            return RefreshDecision.Skip(RefreshSkip.TOO_SOON)
        }
        return RefreshDecision.Start(timeoutMs = SPINNER_TIMEOUT_MS)
    }

    /**
     * Milliseconds the spinner still runs after a refresh that started at [startedAt]. It is zero
     * once [currentKey] differs from [startKey] (fresh data arrived) or the timeout has passed.
     */
    fun spinnerRemainingMs(startedAt: Long, now: Long, startKey: Any?, currentKey: Any?): Long {
        if (currentKey != startKey) return 0L
        val elapsed = now - startedAt
        return (SPINNER_TIMEOUT_MS - elapsed).coerceIn(0L, SPINNER_TIMEOUT_MS)
    }

    /** Whole seconds for a cooldown wait, rounded up and never below one. */
    fun cooldownSeconds(waitMs: Long): Int = ((waitMs + 999L) / 1_000L).coerceAtLeast(1L).toInt()
}
