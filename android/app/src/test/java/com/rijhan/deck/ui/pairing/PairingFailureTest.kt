package com.rijhan.deck.ui.pairing

import com.rijhan.deck.ui.components.StateCopy
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PairingFailureTest {
    @Test
    fun reasonsFromTheConnectionMapToTheirKind() {
        val expected = mapOf(
            "Unsupported pairing payload." to PairingFailureKind.INVALID_LINK,
            "Invalid host certificate pin." to PairingFailureKind.SECURITY_MISMATCH,
            "Could not initialize secure connection." to PairingFailureKind.SECURITY_MISMATCH,
            "Server certificate does not match pinned fingerprint" to PairingFailureKind.SECURITY_MISMATCH,
            "Connection lost during pairing." to PairingFailureKind.UNREACHABLE,
            "Could not reach the host at any listed address." to PairingFailureKind.UNREACHABLE,
            "No host addresses available." to PairingFailureKind.UNREACHABLE,
            "Could not reach host" to PairingFailureKind.UNREACHABLE,
            "Pairing was denied." to PairingFailureKind.REFUSED,
            "Unexpected handshake message." to PairingFailureKind.PROTOCOL,
            "Invalid server hello." to PairingFailureKind.PROTOCOL,
            "Could not sign pairing request." to PairingFailureKind.PROTOCOL,
            "Invalid pairing decision." to PairingFailureKind.PROTOCOL,
            "Protocol error." to PairingFailureKind.PROTOCOL,
        )
        expected.forEach { (reason, kind) ->
            assertEquals(reason, kind, pairingFailureKind(reason))
        }
    }

    @Test
    fun anUnknownOrBlankReasonFallsBackToUnknown() {
        assertEquals(PairingFailureKind.UNKNOWN, pairingFailureKind(""))
        assertEquals(PairingFailureKind.UNKNOWN, pairingFailureKind("Something new happened."))
    }

    @Test
    fun everyKindHasACopyThatSaysWhatToDoNext() {
        val verbs = listOf("Scan", "Copy", "Check", "Restart")
        PairingFailureKind.entries.forEach { kind ->
            val message = pairingFailureMessage(kind)
            assertTrue("blank message for $kind", message.isNotBlank())
            assertTrue("no next step in '$message'", verbs.any { message.contains(it) })
            assertFalse("exclamation in '$message'", message.contains('!'))
            assertFalse("em dash in '$message'", message.contains('\u2014'))
            assertTrue("no full stop in '$message'", message.endsWith("."))
        }
    }

    @Test
    fun everyKindHasItsOwnMessage() {
        val messages = PairingFailureKind.entries.map { pairingFailureMessage(it) }
        assertEquals(messages.size, messages.toSet().size)
    }

    @Test
    fun pairingStatusLinesAreCopyFromStateCopy() {
        assertTrue(StateCopy.lines.contains(StateCopy.pairingConnecting))
        assertTrue(StateCopy.lines.contains(StateCopy.pairingAwaitingApproval))
    }
}
