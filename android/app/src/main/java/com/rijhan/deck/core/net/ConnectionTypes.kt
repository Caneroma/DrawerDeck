package com.rijhan.deck.core.net

import com.rijhan.deck.proto.Envelope

sealed interface ConnectionState {
    data object Disconnected : ConnectionState
    data object Connecting : ConnectionState
    data object Pairing : ConnectionState
    data object AwaitingApproval : ConnectionState
    data object Authenticating : ConnectionState
    data class Ready(val rttMs: Long? = null) : ConnectionState
    data class Reconnecting(val attempt: Int, val reason: String) : ConnectionState
    data class Failed(val reason: String) : ConnectionState
}

sealed interface ConnectionEvent {
    data class StateChanged(val state: ConnectionState) : ConnectionEvent
    data class Paired(val host: PairedHost) : ConnectionEvent
    data class Authenticated(
        val host: PairedHost,
        val announcedHostName: String = host.hostName,
    ) : ConnectionEvent
    data class EnvelopeReceived(val envelope: Envelope) : ConnectionEvent
}
