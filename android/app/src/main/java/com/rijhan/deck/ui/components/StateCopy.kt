package com.rijhan.deck.ui.components

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

/** A short title and one sentence on what to do next. Shown by [EmptyState]. */
data class StateText(val title: String, val body: String)

/** Copy for one confirm sheet: the question, one plain sentence, and the button that confirms it. */
data class ConfirmCopy(val title: String, val body: String, val confirm: String)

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
        title = "Nothing is playing",
        body = "Start music or a video on this PC and it shows up here.",
    )
    const val mediaUnavailableTitle = "Media unavailable"
    val mediaWaitingForPc = "Waiting for the PC to be ready."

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
    val systemWaitingForPc = "Waiting for the PC to be ready."
    val systemNoDisks = "No disks reported"

    /** Power group on the System page. Shown disabled with [powerHint] until the PC grants scope 6. */
    const val powerHint = "Turn on power controls for this phone on the PC to use them here."
    const val wakeButton = "Wake this PC"
    val powerOffConfirm = ConfirmCopy(
        title = "Power off this PC?",
        body = "The PC shuts down and anything open on it that is not saved may be lost.",
        confirm = "Power off",
    )
    val sleepConfirm = ConfirmCopy(
        title = "Sleep this PC?",
        body = "The PC goes to sleep and the connection closes until it wakes.",
        confirm = "Sleep",
    )
    val restartConfirm = ConfirmCopy(
        title = "Restart this PC?",
        body = "The PC restarts and anything open on it that is not saved may be lost.",
        confirm = "Restart",
    )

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

    val pairingFailedTitle = "Pairing failed"
    val pairingStepOne = "Open Deck on your PC."
    val pairingStepTwo = "Scan the code it shows, then approve this phone on the PC."
    val pairingFooter = "Pairing uses a one-time link over your local network."
    val pairingConnecting = "Connecting to your PC..."
    val pairingSecuring = "Securing the pairing..."
    val pairingAwaitingApproval = "Waiting for approval on your PC..."
    val pairingSigningIn = "Signing in..."
    val pairingApprovalHint = "Approve this phone in Open Deck on your PC."
    val pairingLinkNotRead = "Open Deck could not read that link. Copy the pairing link again from Open Deck on your PC."
    val pairingAlreadyPaired = "This phone is already paired with this PC."
    val pairingAlreadyPairedOtherPc =
        "This phone is already paired with another PC. Remove the current PC in Settings first."
    val pairingFailureUnreachable =
        "Could not reach your PC. Check that Open Deck is open on it and that both are on the same network."
    val pairingFailureSecurity = "The PC did not match the code you scanned. Scan a new code from Open Deck on your PC."
    val pairingFailureRefused = "Open Deck on your PC did not approve this phone. Scan a new code and approve it on the PC."
    val pairingFailureProtocol =
        "The PC and this phone could not agree on a pairing. Restart Open Deck on your PC, then scan a new code."
    val pairingFailureUnknown = "Pairing did not finish. Scan a new code from Open Deck on your PC and try again."

    val scanHint = "Scanning. Point the camera at the code Open Deck shows on your PC."
    val scanNotPairingCode = "Open Deck could not read that code. Scan the code shown by Open Deck on your PC."
    val cameraAllowTitle = "Allow camera access"
    val cameraDeniedTitle = "Camera access is off"
    val cameraDeniedBody =
        "Open Deck needs the camera to scan the pairing code. Allow camera access in system settings, or enter the pairing link manually."
    val cameraRationale = "Open Deck uses the camera to scan the one-time pairing code shown on your PC. Nothing is uploaded."
    val cameraStartFailed = "Could not start the camera. Enter the pairing link manually instead."

    /** Single lines shown inside a page, not as a whole empty state. */
    val lines: List<String> = listOf(
        mediaWaitingForPc,
        usageNoLimits,
        systemWaitingForPc,
        systemNoDisks,
        powerHint,
        wakeButton,
        openSettings,
        pairingStepOne,
        pairingStepTwo,
        pairingFooter,
        pairingConnecting,
        pairingSecuring,
        pairingAwaitingApproval,
        pairingSigningIn,
        pairingApprovalHint,
        pairingLinkNotRead,
        pairingAlreadyPaired,
        pairingAlreadyPairedOtherPc,
        pairingFailureUnreachable,
        pairingFailureSecurity,
        pairingFailureRefused,
        pairingFailureProtocol,
        pairingFailureUnknown,
        scanHint,
        scanNotPairingCode,
        cameraDeniedBody,
        cameraRationale,
        cameraStartFailed,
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
