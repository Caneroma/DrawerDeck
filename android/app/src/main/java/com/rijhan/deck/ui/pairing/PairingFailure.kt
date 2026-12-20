package com.rijhan.deck.ui.pairing

import com.rijhan.deck.ui.components.StateCopy

/** The kinds of pairing failure the phone tells apart, each with its own next step. */
enum class PairingFailureKind { INVALID_LINK, UNREACHABLE, SECURITY_MISMATCH, REFUSED, PROTOCOL, UNKNOWN }

/**
 * Sorts a failure reason from the connection into a kind. Reasons are matched by their words, so
 * a new or blank reason falls back to [PairingFailureKind.UNKNOWN] and still shows a next step.
 */
fun pairingFailureKind(reason: String): PairingFailureKind {
    val text = reason.trim().lowercase()
    return when {
        "pairing payload" in text || "pairing link" in text -> PairingFailureKind.INVALID_LINK
        "certificate" in text || "fingerprint" in text || "secure connection" in text ->
            PairingFailureKind.SECURITY_MISMATCH
        "denied" in text || "refused" in text -> PairingFailureKind.REFUSED
        "reach" in text || "connection lost" in text || "no host addresses" in text ->
            PairingFailureKind.UNREACHABLE
        "handshake" in text || "protocol" in text || "server hello" in text ||
            "pairing request" in text || "pairing decision" in text -> PairingFailureKind.PROTOCOL
        else -> PairingFailureKind.UNKNOWN
    }
}

/** The one-sentence message for [kind], naming the next step. */
fun pairingFailureMessage(kind: PairingFailureKind): String = when (kind) {
    PairingFailureKind.INVALID_LINK -> StateCopy.pairingLinkNotRead
    PairingFailureKind.UNREACHABLE -> StateCopy.pairingFailureUnreachable
    PairingFailureKind.SECURITY_MISMATCH -> StateCopy.pairingFailureSecurity
    PairingFailureKind.REFUSED -> StateCopy.pairingFailureRefused
    PairingFailureKind.PROTOCOL -> StateCopy.pairingFailureProtocol
    PairingFailureKind.UNKNOWN -> StateCopy.pairingFailureUnknown
}
