package com.rijhan.deck.ui.components

import org.junit.Assert.assertEquals
import org.junit.Test

class ReconnectingLabelTest {
    @Test
    fun namesTheSearchOnlyWhileDiscoveryIsActive() {
        assertEquals("Reconnecting", reconnectingLabel(discovering = false))
        assertEquals("Looking for this PC on your network", reconnectingLabel(discovering = true))
    }
}
