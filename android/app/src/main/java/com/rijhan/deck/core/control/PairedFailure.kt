package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost

/** Shown when a PC that paired before refuses this phone's sign-in. */
const val PAIRED_AUTH_FAILURE_MESSAGE =
    "This PC does not recognise this phone. Forget this PC and pair again."

/**
 * True when the host answered a sign-in with its generic refusal. The host uses
 * the same wording for every factor, so this never says which factor failed.
 */
fun isAuthRefusal(reason: String): Boolean =
    reason.trim().trimEnd('.').equals("Authentication failed", ignoreCase = true)

/**
 * Message for a previously paired PC whose sign-in was refused, or null when no
 * message applies. Unpaired failures are shown on the pairing screen instead.
 */
fun pairedFailureMessage(connection: ConnectionState, pairedHost: PairedHost?): String? {
    val failed = connection as? ConnectionState.Failed ?: return null
    if (pairedHost == null) return null
    return if (isAuthRefusal(failed.reason)) PAIRED_AUTH_FAILURE_MESSAGE else null
}
