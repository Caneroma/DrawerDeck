package com.rijhan.deck.ui.shell

import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.pages.PageConfig
import com.rijhan.deck.core.pages.PageType
import org.junit.Assert.assertEquals
import org.junit.Test

class ShellTextTest {
    @Test
    fun headerTitleIsTheActivePageTitle() {
        assertEquals("System", headerTitle(PageConfig("system", PageType.SYSTEM, "System")))
        assertEquals("Macros", headerTitle(PageConfig("macros", PageType.MACROS, "Macros")))
    }

    @Test
    fun headerTitleFallsBackToTheAppNameWithoutAPage() {
        assertEquals("Open Deck", headerTitle(null))
        assertEquals("Open Deck", headerTitle(PageConfig("blank", PageType.USAGE, "   ")))
    }

    @Test
    fun shortStatusLabelCoversEveryConnectionState() {
        assertEquals("Offline", shortStatusLabel(ConnectionState.Disconnected))
        assertEquals("Connecting", shortStatusLabel(ConnectionState.Connecting))
        assertEquals("Connecting", shortStatusLabel(ConnectionState.Authenticating))
        assertEquals("Pairing", shortStatusLabel(ConnectionState.Pairing))
        assertEquals("Pairing", shortStatusLabel(ConnectionState.AwaitingApproval))
        assertEquals("Connected", shortStatusLabel(ConnectionState.Ready(rttMs = 12L)))
        assertEquals("Connected", shortStatusLabel(ConnectionState.Ready()))
        assertEquals("Reconnecting", shortStatusLabel(ConnectionState.Reconnecting(attempt = 2, reason = "x")))
        assertEquals("Failed", shortStatusLabel(ConnectionState.Failed(reason = "x")))
    }
}
