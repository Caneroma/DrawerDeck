package com.rijhan.deck.core.update

/** The automatic check runs at most once per this many milliseconds. */
const val AUTO_CHECK_INTERVAL_MS: Long = 24L * 60 * 60 * 1000

/**
 * True when an automatic check should run now: never checked before, the last check is at least a
 * day old, or the clock went backwards (the saved time is in the future).
 */
fun shouldAutoCheck(lastCheckMs: Long?, nowMs: Long): Boolean {
    if (lastCheckMs == null) return true
    if (lastCheckMs > nowMs) return true
    return nowMs - lastCheckMs >= AUTO_CHECK_INTERVAL_MS
}

/** An update shows only when the installed version is known and the release is strictly newer. */
fun isUpdateAvailable(current: AppVersion?, latest: LatestRelease?): Boolean {
    if (current == null || latest == null) return false
    return latest.version > current
}
