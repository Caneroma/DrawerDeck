package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.ConnectionEvent
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.PairingPayload
import com.rijhan.deck.proto.Envelope
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * Narrow, platform-free view of the connection layer used by [DeckController].
 * The real implementation is `core.net.DeckConnection`; tests can substitute a
 * deterministic fake without touching sockets or Android.
 */
interface DeckTransport {
    val state: StateFlow<ConnectionState>
    val events: SharedFlow<ConnectionEvent>
    fun startPairing(payload: PairingPayload, deviceName: String)
    fun connect(host: PairedHost)
    fun send(envelope: Envelope): Boolean
    fun stop()
}
