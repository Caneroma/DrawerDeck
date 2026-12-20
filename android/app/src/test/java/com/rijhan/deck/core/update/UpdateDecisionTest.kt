package com.rijhan.deck.core.update

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateDecisionTest {
    private val day = 24L * 60 * 60 * 1000
    private val now = 10 * day

    @Test
    fun firstLaunchAlwaysChecks() {
        assertTrue(shouldAutoCheck(lastCheckMs = null, nowMs = now))
    }

    @Test
    fun checksAgainOnlyAfterTwentyFourHours() {
        assertFalse(shouldAutoCheck(lastCheckMs = now - 1000, nowMs = now))
        assertFalse(shouldAutoCheck(lastCheckMs = now - day + 1, nowMs = now))
        assertTrue(shouldAutoCheck(lastCheckMs = now - day, nowMs = now))
        assertTrue(shouldAutoCheck(lastCheckMs = now - 3 * day, nowMs = now))
    }

    @Test
    fun clockMovedBackwardsCountsAsDue() {
        assertTrue(shouldAutoCheck(lastCheckMs = now + day, nowMs = now))
    }

    @Test
    fun updateAvailableOnlyForANewerVersion() {
        val newer = release("1.2.0")
        assertTrue(isUpdateAvailable(AppVersion(0, 1, 0), newer))
        assertFalse(isUpdateAvailable(AppVersion(1, 2, 0), newer))
        assertFalse(isUpdateAvailable(AppVersion(1, 3, 0), newer))
        assertFalse(isUpdateAvailable(AppVersion(0, 1, 0), null))
        assertFalse(isUpdateAvailable(null, newer))
    }

    private fun release(version: String) = LatestRelease(
        version = AppVersion.parse(version)!!,
        notes = "",
        pageUrl = "https://github.com/Caneroma/deck/releases/tag/v$version",
    )
}
