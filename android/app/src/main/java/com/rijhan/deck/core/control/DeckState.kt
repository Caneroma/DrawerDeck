package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.proto.HostConfig
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.proto.UsageSnapshot

/**
 * Immutable snapshot of everything the UI needs from [DeckController].
 * All fields default to the unpaired, empty state.
 */
data class DeckState(
    val connection: ConnectionState = ConnectionState.Disconnected,
    val pairedHost: PairedHost? = null,
    val pairingError: String? = null,
    val usage: UsageSnapshot? = null,
    val system: SystemSnapshot? = null,
    val macros: MacroList? = null,
    /**
     * The PC's page layout from the live session. Null until it arrives, and again while
     * disconnected. An empty layout means the PC sent none, so the phone shows the defaults.
     */
    val hostConfig: HostConfig? = null,
    /** The last layout this PC sent, kept on the phone. The tabs use it while offline. */
    val cachedHostConfig: HostConfig? = null,
    val media: MediaSnapshot? = null,
    /** Local clock (epoch ms) when [media] arrived. Position estimates extrapolate from here, never from the PC clock. */
    val mediaReceivedAtMs: Long = 0L,
    val rttMs: Long? = null,
    /** True while the PC is being searched for on the local network. */
    val discovering: Boolean = false,
    /** Lock end times (epoch ms) per usage refresh target: a provider id, or [USAGE_ALL_LOCK_KEY]. */
    val usageRefreshLocks: Map<String, Long> = emptyMap(),
)
