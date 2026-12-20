package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.net.ConnectionState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class ConnectionIndicatorTest {
    @Test
    fun readyIsConnected() {
        assertEquals(LinkLevel.CONNECTED, connectionIndicator(ConnectionState.Ready(rttMs = 12)).level)
        assertEquals(LinkLevel.CONNECTED, connectionIndicator(ConnectionState.Ready()).level)
    }

    @Test
    fun reconnectingAndSigningInStatesAreAmber() {
        assertEquals(LinkLevel.RECONNECTING, connectionIndicator(ConnectionState.Reconnecting(2, "timeout")).level)
        assertEquals(LinkLevel.RECONNECTING, connectionIndicator(ConnectionState.Connecting).level)
        assertEquals(LinkLevel.RECONNECTING, connectionIndicator(ConnectionState.Authenticating).level)
        assertEquals(LinkLevel.RECONNECTING, connectionIndicator(ConnectionState.Pairing).level)
        assertEquals(LinkLevel.RECONNECTING, connectionIndicator(ConnectionState.AwaitingApproval).level)
    }

    @Test
    fun offlineAndFailedAreRed() {
        assertEquals(LinkLevel.OFFLINE, connectionIndicator(ConnectionState.Disconnected).level)
        assertEquals(LinkLevel.OFFLINE, connectionIndicator(ConnectionState.Failed("refused")).level)
    }

    @Test
    fun everyIndicatorCarriesWords() {
        val states = listOf(
            ConnectionState.Disconnected,
            ConnectionState.Connecting,
            ConnectionState.Pairing,
            ConnectionState.AwaitingApproval,
            ConnectionState.Authenticating,
            ConnectionState.Ready(),
            ConnectionState.Reconnecting(1, "reset"),
            ConnectionState.Failed("refused"),
        )
        for (state in states) {
            assertFalse(connectionIndicator(state).label.isBlank())
        }
        assertEquals("Connected", connectionIndicator(ConnectionState.Ready()).label)
        assertEquals("Offline", connectionIndicator(ConnectionState.Disconnected).label)
    }

    @Test
    fun bannerShowsOnlyWhileReconnectingOrOffline() {
        assertEquals("Reconnecting to Desk PC", connectionBannerText(ConnectionState.Reconnecting(1, "reset"), "Desk PC"))
        assertEquals("Offline. Desk PC is not connected", connectionBannerText(ConnectionState.Disconnected, "Desk PC"))
        assertNull(connectionBannerText(ConnectionState.Ready(), "Desk PC"))
        assertNull(connectionBannerText(ConnectionState.Connecting, "Desk PC"))
        // A refused sign-in has its own banner on the home screen.
        assertNull(connectionBannerText(ConnectionState.Failed("refused"), "Desk PC"))
    }

    @Test
    fun summaryAddsRoundTripOnlyWhenReady() {
        assertEquals("Connected, 24 ms", connectionSummary(ConnectionState.Ready(rttMs = 24), 24))
        assertEquals("Connected", connectionSummary(ConnectionState.Ready(), null))
        assertEquals("Offline", connectionSummary(ConnectionState.Disconnected, 24))
    }
}
