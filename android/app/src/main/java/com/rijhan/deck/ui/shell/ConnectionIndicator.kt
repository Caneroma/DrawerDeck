package com.rijhan.deck.ui.shell

import androidx.compose.ui.graphics.Color
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.ui.theme.DeckDanger
import com.rijhan.deck.ui.theme.DeckSuccess
import com.rijhan.deck.ui.theme.DeckWarning

/** The three colours of the connection dot. The words always come with them. */
internal enum class LinkLevel { CONNECTED, RECONNECTING, OFFLINE }

/** Level for the dot, and the word shown next to it in About and the dot's description. */
internal data class ConnectionIndicator(val level: LinkLevel, val label: String)

/** Dot and banner colour for each level. Green, amber and red, always paired with words. */
internal fun linkLevelColor(level: LinkLevel): Color = when (level) {
    LinkLevel.CONNECTED -> DeckSuccess
    LinkLevel.RECONNECTING -> DeckWarning
    LinkLevel.OFFLINE -> DeckDanger
}

/**
 * Green when connected, amber while the phone is still reaching the PC (connecting, signing in,
 * pairing or reconnecting), red when it is offline or failed.
 */
internal fun connectionIndicator(state: ConnectionState): ConnectionIndicator {
    val level = when (state) {
        is ConnectionState.Ready -> LinkLevel.CONNECTED
        is ConnectionState.Reconnecting,
        ConnectionState.Connecting,
        ConnectionState.Authenticating,
        ConnectionState.Pairing,
        ConnectionState.AwaitingApproval,
        -> LinkLevel.RECONNECTING
        ConnectionState.Disconnected,
        is ConnectionState.Failed,
        -> LinkLevel.OFFLINE
    }
    return ConnectionIndicator(level = level, label = shortStatusLabel(state))
}

/**
 * Text for the slim banner over the page, or null when no banner shows. The banner only shows while
 * the phone is reconnecting or offline. A refused sign-in has its own banner on the home screen.
 */
internal fun connectionBannerText(state: ConnectionState, hostName: String): String? = when (state) {
    is ConnectionState.Reconnecting -> "Reconnecting to $hostName"
    ConnectionState.Disconnected -> "Offline. $hostName is not connected"
    else -> null
}

/** One line for About: the connection word, and the round trip when the link is ready. */
internal fun connectionSummary(state: ConnectionState, rttMs: Long?): String {
    val label = shortStatusLabel(state)
    return if (state is ConnectionState.Ready && rttMs != null) "$label, $rttMs ms" else label
}
