package com.rijhan.deck.core.control

/** Lock and wait rules for the Usage page refresh buttons. Pure Kotlin, no Android types. */

/** How long a refresh button stays locked after a tap. */
const val USAGE_TAP_LOCK_MS = 30_000L

/** Wait used when a RATE_LIMITED reply does not say how long to wait. */
const val USAGE_DEFAULT_RETRY_AFTER_SECONDS = 60

private val RETRY_AFTER_PATTERN = Regex("try again in (\\d+)s", RegexOption.IGNORE_CASE)

/** Whole seconds left on a lock, rounded up. Zero once the lock has passed. */
fun refreshLockRemainingSeconds(nowMs: Long, lockedUntilMs: Long): Int {
    val remainingMs = lockedUntilMs - nowMs
    if (remainingMs <= 0L) return 0
    return ((remainingMs + 999L) / 1_000L).toInt()
}

/**
 * Reads the wait from a RATE_LIMITED message such as
 * "Refresh rate limited; try again in 42s." Returns null when no wait is present.
 */
fun parseRetryAfterSeconds(message: String): Int? =
    RETRY_AFTER_PATTERN.find(message)?.groupValues?.get(1)?.toIntOrNull()

/** Snackbar text for a refresh that the host rate limited. */
fun rateLimitedNotice(seconds: Int): String = "Checked recently. Try again in ${seconds}s."

/** Lock end time after a tap. */
fun lockUntilAfterTap(nowMs: Long): Long = nowMs + USAGE_TAP_LOCK_MS

/** Lock end time after a rate-limited reply: the later of the existing lock and the host wait. */
fun lockUntilAfterRateLimit(nowMs: Long, retryAfterSeconds: Int, currentLockedUntilMs: Long): Long =
    maxOf(currentLockedUntilMs, nowMs + retryAfterSeconds * 1_000L)

/** Provider ids a pull refreshes: the targets whose lock has passed at [nowMs]. */
fun refreshUnlockedTargets(targetIds: List<String>, locks: Map<String, Long>, nowMs: Long): List<String> =
    targetIds.filter { refreshLockRemainingSeconds(nowMs, locks[it] ?: 0L) == 0 }

/**
 * Lock end time that stops a pull: the earliest of the targets' locks when every target is still
 * locked at [nowMs], otherwise zero (a pull can refresh the free ones).
 */
fun pullCooldownUntil(targetIds: List<String>, locks: Map<String, Long>, nowMs: Long): Long {
    if (targetIds.isEmpty()) return 0L
    if (refreshUnlockedTargets(targetIds, locks, nowMs).isNotEmpty()) return 0L
    return targetIds.minOf { locks[it] ?: 0L }
}
