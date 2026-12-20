package com.rijhan.deck.core.control

/**
 * The notices the phone shows. Every notice leaves on its own, on the phone's clock, so none can
 * stay on screen after its time has passed. Pure Kotlin, no Android types.
 */
enum class NoticeKind { INFO, ERROR, RUNNING }

/** One line for the notice area, with the kind that decides how long it stays. */
data class Notice(val message: String, val kind: NoticeKind)

/** Time bounds for every notice: info 4 s, errors 6 s, a running notice 15 s at most. */
object NoticePolicy {
    const val INFO_MS = 4_000L
    const val ERROR_MS = 6_000L
    const val RUNNING_MAX_MS = 15_000L

    fun lifetimeMs(kind: NoticeKind): Long = when (kind) {
        NoticeKind.INFO -> INFO_MS
        NoticeKind.ERROR -> ERROR_MS
        NoticeKind.RUNNING -> RUNNING_MAX_MS
    }

    fun expiresAtMs(kind: NoticeKind, shownAtMs: Long): Long = shownAtMs + lifetimeMs(kind)

    fun isShowing(kind: NoticeKind, shownAtMs: Long, nowMs: Long): Boolean =
        nowMs < expiresAtMs(kind, shownAtMs)
}

/**
 * Remembers the first time each notice key was shown on this phone. It lives longer than the
 * screen that shows the notice, so leaving a page and coming back does not restart the clock.
 */
class NoticeClock {
    private val firstShownAt = mutableMapOf<String, Long>()

    /** When the notice with [key] first appeared. The first call records [nowMs]. */
    fun shownAtMs(key: String, nowMs: Long): Long = firstShownAt.getOrPut(key) { nowMs }

    /** Forgets every key not in [keys], so the clock does not grow with the session. */
    fun keepOnly(keys: Set<String>) {
        firstShownAt.keys.retainAll(keys)
    }
}
