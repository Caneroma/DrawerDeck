package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig

/** Header title for the active page. Falls back to the app name when no page is visible. */
fun headerTitle(page: PageConfig?): String =
    page?.title?.takeIf { it.isNotBlank() } ?: "Open Deck"

private const val ActionHeaderRttMinWidthDp = 400

/**
 * Whether the header shows the round-trip time. A page action shares the header with the
 * title, status and gear, so the time is dropped below [ActionHeaderRttMinWidthDp].
 */
fun showRtt(widthDp: Int, hasAction: Boolean): Boolean =
    !(hasAction && widthDp < ActionHeaderRttMinWidthDp)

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
