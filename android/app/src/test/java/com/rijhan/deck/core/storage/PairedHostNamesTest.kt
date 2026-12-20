package com.rijhan.deck.core.storage

import com.rijhan.deck.core.net.PairedHost
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertNotSame
import org.junit.Test

class PairedHostNamesTest {
    private val stored = PairedHost(
        hostId = "host-1",
        hostName = "Desk",
        fingerprintHex = "a".repeat(64),
        addresses = listOf("192.168.1.10:9443"),
        deviceId = "device-1",
        deviceName = "Test Phone",
        grantedScopeNumbers = listOf(1, 2),
    )

    @Test
    fun newNameReplacesOnlyTheName() {
        val refreshed = PairedHostNames.refreshed(stored, "Studio PC")

        assertNotSame(stored, refreshed)
        assertEquals(stored.copy(hostName = "Studio PC"), refreshed)
        assertEquals(stored.hostId, refreshed.hostId)
        assertEquals(stored.fingerprintHex, refreshed.fingerprintHex)
    }

    @Test
    fun blankAnnouncedNameKeepsStoredHost() {
        assertSame(stored, PairedHostNames.refreshed(stored, ""))
        assertSame(stored, PairedHostNames.refreshed(stored, "   "))
    }

    @Test
    fun announcedNameIsTrimmed() {
        val refreshed = PairedHostNames.refreshed(stored, "  Studio PC \t")

        assertEquals("Studio PC", refreshed.hostName)
    }

    @Test
    fun sameNameAfterTrimmingReturnsStoredInstance() {
        assertSame(stored, PairedHostNames.refreshed(stored, "  Desk  "))
    }
}
