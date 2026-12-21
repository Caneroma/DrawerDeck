package com.rijhan.deck.ui.pairing

import com.rijhan.deck.core.net.parsePairingUri
import com.rijhan.deck.core.net.parsePairingWebLink
import com.rijhan.deck.ui.components.StateCopy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

class PairingLinkRoutingTest {
    private val fp = "0123456789abcdef".repeat(4)
    private val token = "fedcba9876543210".repeat(4)
    private val deckLink =
        "deck://pair?v=1&host=host-123&name=Cane%20PC&addr=192.168.1.10%3A9443&fp=$fp&token=$token"
    private val webLink =
        "https://192.168.1.10:9443/#pair=$token&fp=$fp&host=host-123&name=Cane%20PC&addr=192.168.1.10%3A9443"

    @Test
    fun unpairedRoutesAnIncomingLinkToThePairingScreenWithThePayload() {
        val deckRoute = routePairingLink(deckLink, pairedHostId = null)
        assertTrue(deckRoute is PairingLinkRoute.Pair)
        val deckPayload = (deckRoute as PairingLinkRoute.Pair).payload
        assertEquals(parsePairingUri(deckLink), deckPayload)
        assertEquals("host-123", deckPayload.hostId)

        val webRoute = routePairingLink(webLink, pairedHostId = null)
        assertTrue(webRoute is PairingLinkRoute.Pair)
        assertEquals(parsePairingWebLink(webLink), (webRoute as PairingLinkRoute.Pair).payload)
        assertNotNull(webRoute.payload)
    }

    @Test
    fun pairedWithTheSameHostShowsTheAlreadyPairedNoteAndStartsNoPairing() {
        val route = routePairingLink(webLink, pairedHostId = "host-123")

        assertEquals(PairingLinkRoute.Note(StateCopy.pairingAlreadyPaired), route)
        assertFalse(route is PairingLinkRoute.Pair)
    }

    @Test
    fun pairedWithAnotherHostAsksToRemoveTheCurrentPcFirstAndStartsNoPairing() {
        val route = routePairingLink(deckLink, pairedHostId = "other-host")

        assertEquals(PairingLinkRoute.Note(StateCopy.pairingAlreadyPairedOtherPc), route)
        assertFalse(route is PairingLinkRoute.Pair)
    }

    @Test
    fun malformedOrMissingLinksNeverStartPairing() {
        assertEquals(
            PairingLinkRoute.Note(StateCopy.pairingLinkNotRead),
            routePairingLink("https://192.168.1.10:9443/#pair=bad", pairedHostId = null),
        )
        assertEquals(
            PairingLinkRoute.Note(StateCopy.pairingLinkNotRead),
            routePairingLink(
                "https://192.168.1.10:9443/#pair=$token&fp=${fp.dropLast(1)}&host=h&name=n",
                pairedHostId = "host-123",
            ),
        )
        assertEquals(PairingLinkRoute.None, routePairingLink(null, pairedHostId = null))
        assertEquals(PairingLinkRoute.None, routePairingLink("", pairedHostId = "host-123"))
        assertEquals(PairingLinkRoute.None, routePairingLink("   ", pairedHostId = "host-123"))
    }

    @Test
    fun theIncomingLinkNotesUsePlainCopy() {
        val notes = listOf(StateCopy.pairingAlreadyPaired, StateCopy.pairingAlreadyPairedOtherPc)
        notes.forEach { note ->
            assertTrue("blank note", note.isNotBlank())
            assertTrue("note should end with a period: '$note'", note.endsWith("."))
            assertFalse("exclamation in '$note'", note.contains('!'))
            assertFalse("em dash in '$note'", note.contains('\u2014'))
            assertFalse("en dash in '$note'", note.contains('\u2013'))
        }
        assertTrue(StateCopy.lines.contains(StateCopy.pairingAlreadyPaired))
        assertTrue(StateCopy.lines.contains(StateCopy.pairingAlreadyPairedOtherPc))
    }
}
