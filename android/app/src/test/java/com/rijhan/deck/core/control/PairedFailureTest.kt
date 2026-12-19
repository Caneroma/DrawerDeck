package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PairedFailureTest {
    private val paired = PairedHost(
        hostId = "host-1",
        hostName = "Studio PC",
        fingerprintHex = "ab".repeat(32),
        addresses = listOf("192.168.1.20:47653"),
        deviceId = "device-1",
        deviceName = "Pixel",
        grantedScopeNumbers = emptyList(),
    )

    @Test
    fun refusalWordingFromTheHostIsRecognised() {
        assertTrue(isAuthRefusal("Authentication failed"))
        assertTrue(isAuthRefusal("Authentication failed."))
        assertTrue(isAuthRefusal("  authentication FAILED  "))
        assertFalse(isAuthRefusal("Could not reach host"))
        assertFalse(isAuthRefusal("Could not sign in on this phone."))
    }

    @Test
    fun pairedHostRefusedShowsTheForgetGuidance() {
        val message = pairedFailureMessage(ConnectionState.Failed("Authentication failed"), paired)
        assertEquals(
            "This PC does not recognise this phone. Forget this PC and pair again.",
            message,
        )
    }

    @Test
    fun unpairedOrOtherFailuresDoNotShowTheGuidance() {
        assertNull(pairedFailureMessage(ConnectionState.Failed("Authentication failed"), null))
        assertNull(pairedFailureMessage(ConnectionState.Failed("No host addresses available."), paired))
        assertNull(pairedFailureMessage(ConnectionState.Ready(), paired))
        assertNull(pairedFailureMessage(ConnectionState.Disconnected, paired))
    }
}
