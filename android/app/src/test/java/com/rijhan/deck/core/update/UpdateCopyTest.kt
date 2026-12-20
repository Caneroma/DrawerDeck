package com.rijhan.deck.ui.settings

import com.rijhan.deck.core.update.AppVersion
import com.rijhan.deck.core.update.CheckResult
import com.rijhan.deck.core.update.LatestRelease
import com.rijhan.deck.core.update.UpdateUiState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class UpdateCopyTest {
    private val newer = LatestRelease(AppVersion(1, 2, 0), "", "https://github.com/Caneroma/deck/releases/tag/v1.2.0")

    @Test
    fun resultLineFollowsTheLastManualCheck() {
        assertEquals("You're up to date", updateResultLine(UpdateUiState(lastManual = CheckResult.UpToDate)))
        assertEquals(
            "Version 1.2.0 is available",
            updateResultLine(UpdateUiState(lastManual = CheckResult.Available(newer), available = newer)),
        )
        assertEquals("Couldn't check for updates", updateResultLine(UpdateUiState(lastManual = CheckResult.Failed)))
        assertEquals("Checking for updates", updateResultLine(UpdateUiState(checking = true)))
    }

    @Test
    fun knownUpdateShowsWithoutAManualCheck() {
        assertEquals("Version 1.2.0 is available", updateResultLine(UpdateUiState(available = newer)))
    }

    @Test
    fun nothingShownBeforeAnyCheck() {
        assertNull(updateResultLine(UpdateUiState()))
    }

    @Test
    fun copyHasNoExclamationMarksOrEmDashes() {
        val lines = listOf(
            updateResultLine(UpdateUiState(lastManual = CheckResult.UpToDate)),
            updateResultLine(UpdateUiState(lastManual = CheckResult.Failed)),
            updateResultLine(UpdateUiState(checking = true)),
            UpdateCopy.GET_UPDATE,
            UpdateCopy.CHECK_FOR_UPDATES,
            UpdateCopy.RELEASE_HINT,
            UpdateCopy.SHOW_NOTES,
            UpdateCopy.HIDE_NOTES,
            UpdateCopy.NO_NOTES,
            UpdateCopy.SETTINGS_DOT,
        )
        lines.forEach { line ->
            assertFalse(line.orEmpty().contains('!'))
            assertFalse(line.orEmpty().contains('\u2014'))
        }
    }
}
