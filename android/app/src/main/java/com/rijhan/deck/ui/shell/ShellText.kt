package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig

/** Name of the active page, read by TalkBack as the page heading. Falls back to the app name. */
fun headerTitle(page: PageConfig?): String =
    page?.title?.takeIf { it.isNotBlank() } ?: "Open Deck"

/** Connection label short enough for the header on a 360 dp phone. */
fun shortStatusLabel(connection: ConnectionState): String = when (connection) {
    ConnectionState.Disconnected -> "Offline"
    ConnectionState.Connecting -> "Connecting"
    ConnectionState.Authenticating -> "Connecting"
    ConnectionState.Pairing -> "Pairing"
    ConnectionState.AwaitingApproval -> "Pairing"
    is ConnectionState.Ready -> "Connected"
    is ConnectionState.Reconnecting -> "Reconnecting"
    is ConnectionState.Failed -> "Failed"
}
