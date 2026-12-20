package com.rijhan.deck.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/** A short title and one sentence on what to do next. Shown by [EmptyState]. */
data class StateText(val title: String, val body: String)

/**
 * Every empty, loading, error and offline message the app shows. One file, so the tone can be
 * reviewed in one place. Plain sentences, no exclamation marks, and never blame the user.
 */
object StateCopy {
    val macrosLoading = StateText(
        title = "Loading macros",
        body = "Keep this page open while your PC sends its macro list.",
    )
    val macrosEmpty = StateText(
        title = "No macros on this PC yet",
        body = "Make buttons in Open Deck on your PC and they show up here.",
    )
    val macrosGroupEmpty = StateText(
        title = "No macros in this group",
        body = "Change a macro's group in Open Deck on your PC to show it here.",
    )

    val mediaLoading = StateText(
        title = "Looking for media on this PC",
        body = "Keep this page open while Open Deck checks for a player.",
    )
    val mediaNothingPlaying = StateText(
        title = "Nothing playing",
        body = "Start music or a video on this PC and it shows up here.",
    )
    const val mediaUnavailableTitle = "Media unavailable"
    val mediaWaitingForPc = "Waiting for the host connection to become ready."

    val usageEmpty = StateText(
        title = "No usage yet",
        body = "Keep this page open while connected, and usage appears once the PC refreshes.",
    )
    val usageNoProviders = StateText(
        title = "No providers reported",
        body = "Set up a usage provider in Open Deck on your PC, then refresh.",
    )
    val usageNoLimits = "No limits reported."

    val systemWaiting = StateText(
        title = "Waiting for PC metrics",
        body = "Live CPU, memory, network and hardware readings appear while this page is open.",
    )
    val systemWaitingForPc = "Waiting for the host connection to become ready."
    val systemNoDisks = "No disks reported"

    val noPagesVisible = StateText(
        title = "No pages visible",
        body = "Open Settings to show a page again.",
    )
    val openSettings = "Open settings"

    val all: List<StateText> = listOf(
        macrosLoading,
        macrosEmpty,
        macrosGroupEmpty,
        mediaLoading,
        mediaNothingPlaying,
        usageEmpty,
        usageNoProviders,
        systemWaiting,
        noPagesVisible,
    )

    /** Single lines shown inside a page, not as a whole empty state. */
    val lines: List<String> = listOf(
        mediaWaitingForPc,
        usageNoLimits,
        systemWaitingForPc,
        systemNoDisks,
        openSettings,
    )
}

/** Shows [state] with the shared empty-state layout. */
@Composable
fun EmptyState(
    state: StateText,
    modifier: Modifier = Modifier,
    leading: (@Composable () -> Unit)? = null,
    action: (@Composable () -> Unit)? = null,
) {
    EmptyState(
        title = state.title,
        body = state.body,
        modifier = modifier,
        leading = leading,
        action = action,
    )
}
