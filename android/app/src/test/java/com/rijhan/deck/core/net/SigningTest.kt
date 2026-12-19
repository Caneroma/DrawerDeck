package com.rijhan.deck.core.net

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.charset.StandardCharsets
import java.util.Base64

class SigningTest {
    private val serverNonce = byteArrayOf(0x00, 0x0f, 0xa5.toByte(), 0xff.toByte())

    // Chosen so standard base64 is "+/+/ABCD/n8=" (contains '+', '/', and '='),
    // while base64url without padding is "-_-_ABCD_n8".
    private val spkiBytes = byteArrayOf(
        0xfb.toByte(), 0xff.toByte(), 0xbf.toByte(), 0x00,
        0x10, 0x83.toByte(), 0xfe.toByte(), 0x7f,
    )

    @Test
    fun pairingTranscriptMatchesExactLiteralBytes() {
        val expected = "deck-pair-v1\ntok-123\n000fa5ff\n-_-_ABCD_n8"
        val actual = Signing.pairingSigningBytes("tok-123", serverNonce, spkiBytes)

        assertArrayEquals(expected.toByteArray(StandardCharsets.UTF_8), actual)
        assertEquals(expected, String(actual, StandardCharsets.UTF_8))
        assertEquals(3, actual.count { it == 0x0a.toByte() })
        assertFalse(actual.last() == 0x0a.toByte())
    }

    @Test
    fun authTranscriptMatchesExactLiteralBytes() {
        val clientNonce = byteArrayOf(0xde.toByte(), 0xad.toByte(), 0xbe.toByte(), 0xef.toByte(), 0x00, 0x7f)
        val expected = "deck-auth-v1\ndevice-uuid-1\n000fa5ff\ndeadbeef007f"
        val actual = Signing.authSigningBytes("device-uuid-1", serverNonce, clientNonce)

        assertArrayEquals(expected.toByteArray(StandardCharsets.UTF_8), actual)
        assertEquals(3, actual.count { it == 0x0a.toByte() })
        assertFalse(actual.last() == 0x0a.toByte())
    }

    @Test
    fun transcriptsEncodeFieldsAsUtf8() {
        val clientNonce = byteArrayOf(0xde.toByte(), 0xad.toByte(), 0xbe.toByte(), 0xef.toByte(), 0x00, 0x7f)
        val authExpectedHex =
            "6465636b2d617574682d76310a6465762dc3a92de29c930a30303066613566660a646561646265656630303766"
        val auth = Signing.authSigningBytes("dev-é-✓", serverNonce, clientNonce)
        assertEquals(authExpectedHex, Signing.hex(auth))

        val pairingExpectedHex =
            "6465636b2d706169722d76310a74c3b86b656e2de29c930a30303066613566660a2d5f2d5f414243445f6e38"
        val pairing = Signing.pairingSigningBytes("tøken-✓", serverNonce, spkiBytes)
        assertEquals(pairingExpectedHex, Signing.hex(pairing))
    }

    @Test
    fun hexIsLowercaseZeroPaddedAndHandlesEmpty() {
        assertEquals("", Signing.hex(ByteArray(0)))
        assertEquals("000fa5ff", Signing.hex(serverNonce))
        assertEquals("000102030405060708090a0b0c0d0e0f", Signing.hex(ByteArray(16) { it.toByte() }))
        assertEquals("8081828384858687", Signing.hex(ByteArray(8) { (0x80 + it).toByte() }))
    }

    @Test
    fun base64UrlNoPadUsesUrlAlphabetWithoutPadding() {
        val standard = Base64.getEncoder().encodeToString(spkiBytes)
        assertEquals("+/+/ABCD/n8=", standard)
        assertTrue(standard.contains('+'))
        assertTrue(standard.contains('/'))
        assertTrue(standard.endsWith("="))

        val encoded = Signing.base64UrlNoPad(spkiBytes)
        assertEquals("-_-_ABCD_n8", encoded)
        assertFalse(encoded.contains('+'))
        assertFalse(encoded.contains('/'))
        assertFalse(encoded.contains('='))
        assertEquals("", Signing.base64UrlNoPad(ByteArray(0)))
        assertEquals("AA", Signing.base64UrlNoPad(byteArrayOf(0)))
        assertEquals("AAA", Signing.base64UrlNoPad(byteArrayOf(0, 0)))
        assertEquals("AAAA", Signing.base64UrlNoPad(byteArrayOf(0, 0, 0)))
    }
}
