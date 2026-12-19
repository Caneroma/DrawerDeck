package com.rijhan.deck.core.net

/** Exponential reconnect backoff with full jitter: base 500 ms, cap 10 s. */
object Backoff {
    private const val BASE_MS = 500L
    private const val MAX_MS = 10_000L
    private const val MAX_SHIFT = 20

    /**
     * @param attempt zero-based attempt number; negative values behave like 0.
     * @param randomFraction jitter fraction in [0, 1]; clamped to that range.
     * @return delay in milliseconds in [0, cap] where cap = min(10_000, 500 * 2^attempt).
     */
    fun delayMs(attempt: Int, randomFraction: Double): Long {
        val shift = attempt.coerceIn(0, MAX_SHIFT)
        val cap = minOf(MAX_MS, BASE_MS shl shift)
        val fraction = if (randomFraction.isNaN()) {
            0.0
        } else {
            randomFraction.coerceIn(0.0, 1.0)
        }
        return (cap * fraction).toLong()
    }
}
