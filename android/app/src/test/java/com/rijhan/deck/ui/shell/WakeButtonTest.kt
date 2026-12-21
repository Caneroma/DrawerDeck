package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.WakeTarget
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class WakeButtonTest {
    private val target = WakeTarget(mac = "aa:bb:cc:dd:ee:01", broadcast = "192.168.1.255")

    private fun host(wakeTargets: List<WakeTarget>) = PairedHost(
        hostId = "host-1",
        hostName = "Desk",
        fingerprintHex = "a".repeat(64),
        addresses = listOf("192.168.1.10:9443"),
        deviceId = "device-1",
        deviceName = "Test Phone",
        grantedScopeNumbers = listOf(1, 2, 3, 4, 5),
        wakeTargets = wakeTargets,
    )

    @Test
    fun buttonShowsForPairedHostWithTargetsWhileTheConnectionIsDown() {
        val host = host(listOf(target))

        assertTrue(wakeButtonVisible(host, ConnectionState.Disconnected))
        assertTrue(wakeButtonVisible(host, ConnectionState.Reconnecting(attempt = 2, reason = "timeout")))
        assertTrue(wakeButtonVisible(host, ConnectionState.Failed("Could not reach host")))
    }

    @Test
    fun buttonIsHiddenWhileConnectedOrStillConnecting() {
        val host = host(listOf(target))

        assertFalse(wakeButtonVisible(host, ConnectionState.Ready()))
        assertFalse(wakeButtonVisible(host, ConnectionState.Connecting))
        assertFalse(wakeButtonVisible(host, ConnectionState.Authenticating))
        assertFalse(wakeButtonVisible(host, ConnectionState.Pairing))
        assertFalse(wakeButtonVisible(host, ConnectionState.AwaitingApproval))
    }

    @Test
    fun buttonIsHiddenWithoutPairedHostOrStoredTargets() {
        assertFalse(wakeButtonVisible(null, ConnectionState.Disconnected))
        assertFalse(wakeButtonVisible(host(emptyList()), ConnectionState.Disconnected))
    }
}
