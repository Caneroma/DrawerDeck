package com.rijhan.deck.ui.settings

import com.rijhan.deck.core.update.AppVersion
import com.rijhan.deck.core.update.CheckResult
import com.rijhan.deck.core.update.UpdateUiState

/** Plain UI copy for the update rows. No exclamation marks, no em dashes. */
object UpdateCopy {
    const val CHECK_FOR_UPDATES = "Check for updates"
    const val CHECKING = "Checking for updates"
    const val UP_TO_DATE = "You're up to date"
    const val FAILED = "Couldn't check for updates"
    const val GET_UPDATE = "Get the update"
    const val RELEASE_HINT = "Opens the release page in your browser."
    const val SHOW_NOTES = "Show what's new"
    const val HIDE_NOTES = "Hide what's new"
    const val NO_NOTES = "The release has no notes."
    const val SETTINGS_DOT = "update available"

    fun available(version: AppVersion): String = "Version $version is available"
}

/**
 * The one result line under the check button, or null when nothing is known yet. A check running
 * now wins, then the last manual answer, then a newer release found earlier.
 */
fun updateResultLine(state: UpdateUiState): String? {
    if (state.checking) return UpdateCopy.CHECKING
    return when (val last = state.lastManual) {
        CheckResult.UpToDate -> UpdateCopy.UP_TO_DATE
        CheckResult.Failed -> UpdateCopy.FAILED
        is CheckResult.Available -> UpdateCopy.available(last.release.version)
        null -> state.available?.let { UpdateCopy.available(it.version) }
    }
}
