package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost

/**
 * True when the Wake this PC button should show: a paired host with stored wake
 * targets while the connection is down (offline, reconnecting or failed).
 */
internal fun wakeButtonVisible(pairedHost: PairedHost?, connection: ConnectionState): Boolean {
    if (pairedHost == null || pairedHost.wakeTargets.isEmpty()) return false
    return connection == ConnectionState.Disconnected ||
        connection is ConnectionState.Reconnecting ||
        connection is ConnectionState.Failed
}
