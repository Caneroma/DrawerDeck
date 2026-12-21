package com.rijhan.deck.ui.pairing

import com.rijhan.deck.core.net.PairingPayload
import com.rijhan.deck.core.net.parsePairingLink
import com.rijhan.deck.ui.components.StateCopy

/** What the app does with an incoming pairing link. */
sealed interface PairingLinkRoute {
    /** Unpaired: go to the pairing screen and start pairing with [payload]. */
    data class Pair(val payload: PairingPayload) : PairingLinkRoute

    /** Show a plain note and do not start pairing. */
    data class Note(val message: String) : PairingLinkRoute

    /** Nothing to do (no link was supplied). */
    data object None : PairingLinkRoute
}

/**
 * Pure routing rule for an incoming pairing link. It accepts both link forms and never starts
 * pairing while the phone is already paired.
 */
fun routePairingLink(rawLink: String?, pairedHostId: String?): PairingLinkRoute {
    val raw = rawLink?.takeIf { it.isNotBlank() } ?: return PairingLinkRoute.None
    val payload = parsePairingLink(raw) ?: return PairingLinkRoute.Note(StateCopy.pairingLinkNotRead)
    if (pairedHostId == null) return PairingLinkRoute.Pair(payload)
    val message = if (payload.hostId == pairedHostId) {
        StateCopy.pairingAlreadyPaired
    } else {
        StateCopy.pairingAlreadyPairedOtherPc
    }
    return PairingLinkRoute.Note(message)
}
