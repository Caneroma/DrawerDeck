package com.rijhan.deck.core.net

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class PairingPayloadTest {
    private val fpLower = "0123456789abcdef".repeat(4)
    private val tokenLower = "fedcba9876543210".repeat(4)

    private fun uri(
        query: String = "v=1&host=host-123&name=Cane%20Desktop&addr=192.168.1.10%3A9443&fp=$fpLower&token=$tokenLower",
        scheme: String = "deck",
        authority: String = "pair",
        path: String = "",
        fragment: String = "",
    ): String = buildString {
        append(scheme).append("://").append(authority).append(path).append('?').append(query)
        if (fragment.isNotEmpty()) append('#').append(fragment)
    }

    @Test
    fun parsesValidUriWithPercentEncodedNameAndRepeatedAddresses() {
        val raw = uri(
            query = "v=1" +
                "&host=host-123" +
                "&name=Cane%20Desktop%20%E2%80%94%20PC" +
                "&addr=192.168.1.10%3A9443" +
                "&addr=%5B2001%3Adb8%3A%3A1%5D%3A9443" +
                "&addr=deck.local%3A8443" +
                "&fp=$fpLower" +
                "&token=$tokenLower",
        )

        val payload = parsePairingUri(raw)

        assertNotNull(payload)
        payload!!
        assertEquals(1, payload.version)
        assertEquals("host-123", payload.hostId)
        assertEquals("Cane Desktop — PC", payload.hostName)
        assertEquals(
            listOf("192.168.1.10:9443", "[2001:db8::1]:9443", "deck.local:8443"),
            payload.addresses,
        )
        assertEquals(fpLower, payload.fingerprintHex)
        assertEquals(tokenLower, payload.tokenHex)
    }

    @Test
    fun normalizesUppercaseHexForFingerprintAndToken() {
        val raw = uri(
            query = "v=1&host=h&name=n&addr=10.0.0.2%3A1&fp=${fpLower.uppercase()}&token=${tokenLower.uppercase()}",
        )

        val payload = parsePairingUri(raw)

        assertNotNull(payload)
        assertEquals(fpLower, payload!!.fingerprintHex)
        assertEquals(tokenLower, payload.tokenHex)
    }

    @Test
    fun acceptsBoundaryPortsIpv4Ipv6AndHostNames() {
        val raw = uri(
            query = "v=1&host=h&name=n" +
                "&addr=a.example.com%3A1" +
                "&addr=127.0.0.1%3A65535" +
                "&addr=%5B%3A%3A1%5D%3A443" +
                "&fp=$fpLower&token=$tokenLower",
        )

        val payload = parsePairingUri(raw)

        assertNotNull(payload)
        assertEquals(
            listOf("a.example.com:1", "127.0.0.1:65535", "[::1]:443"),
            payload!!.addresses,
        )
    }

    @Test
    fun ignoresUnknownExtraParametersAndPreservesPlusInValues() {
        val raw = uri(
            query = "v=1&host=h&name=Cane+Desktop&addr=10.0.0.2%3A1&extra=ignored&x=1&fp=$fpLower&token=$tokenLower",
        )

        val payload = parsePairingUri(raw)

        assertNotNull(payload)
        assertEquals("Cane+Desktop", payload!!.hostName)
    }

    @Test
    fun rejectsWrongSchemeHostPathOrFragment() {
        assertNull(parsePairingUri(uri(scheme = "https")))
        assertNull(parsePairingUri(uri(scheme = "deckx")))
        assertNull(parsePairingUri(uri(authority = "other")))
        assertNull(parsePairingUri(uri(authority = "user@pair")))
        assertNull(parsePairingUri(uri(path = "/")))
        assertNull(parsePairingUri(uri(path = "/pair")))
        assertNull(parsePairingUri(uri(fragment = "frag")))
        assertNull(parsePairingUri("deck:pair?v=1"))
        assertNull(parsePairingUri("not a uri"))
        assertNull(parsePairingUri(""))
    }

    @Test
    fun rejectsMissingOrInvalidVersion() {
        assertNull(parsePairingUri(uri(query = "host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "v=2&host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "v=&host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "v=01&host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower")))
        assertNull(
            parsePairingUri(
                uri(query = "v=1&v=1&host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower"),
            ),
        )
    }

    @Test
    fun rejectsMissingBlankOrDuplicateHostAndName() {
        val base = "v=1&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower"
        assertNull(parsePairingUri(uri(query = "$base&name=n")))
        assertNull(parsePairingUri(uri(query = "$base&host=&name=n")))
        assertNull(parsePairingUri(uri(query = "$base&host=%20%20&name=n")))
        assertNull(parsePairingUri(uri(query = "$base&host=h&host=h2&name=n")))
        assertNull(parsePairingUri(uri(query = "$base&host=h")))
        assertNull(parsePairingUri(uri(query = "$base&host=h&name=")))
        assertNull(parsePairingUri(uri(query = "$base&host=h&name=%09")))
        assertNull(parsePairingUri(uri(query = "$base&host=h&name=n&name=n2")))
    }

    @Test
    fun rejectsMissingOrMalformedAddresses() {
        val suffix = "&fp=$fpLower&token=$tokenLower"
        val badAddresses = listOf(
            "",
            "10.0.0.2",
            "10.0.0.2%3A",
            "10.0.0.2%3A0",
            "10.0.0.2%3A65536",
            "10.0.0.2%3Aabc",
            "10.0.0.2%3A-1",
            "10.0.0.2%3A80%3A90",
            "2001%3Adb8%3A%3A1%3A9443",
            "%3A9443",
            "host%20name%3A9443",
            "host%0A%3A9443",
            "%5B2001%3Adb8%3A%3A1%5D",
            "%5B%5D%3A9443",
            "%5B2001%3Adb8%3A%3A1%5D%3A0",
            "host%3A080a",
        )
        assertNull(parsePairingUri(uri(query = "v=1&host=h&name=n$suffix")))
        for (addr in badAddresses) {
            assertNull(
                "expected rejection for addr=$addr",
                parsePairingUri(uri(query = "v=1&host=h&name=n&addr=$addr$suffix")),
            )
        }
        // A valid address alongside an invalid one is still rejected.
        assertNull(
            parsePairingUri(
                uri(query = "v=1&host=h&name=n&addr=10.0.0.2%3A1&addr=bad$suffix"),
            ),
        )
    }

    @Test
    fun rejectsMissingMalformedOrDuplicateFingerprintAndToken() {
        val base = "v=1&host=h&name=n&addr=10.0.0.2%3A1"
        assertNull(parsePairingUri(uri(query = "$base&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower&token=$tokenLower&fp=$fpLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower&token=$tokenLower&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower&token=")))
        assertNull(parsePairingUri(uri(query = "$base&fp=${fpLower.dropLast(1)}&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=${fpLower}0&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=${"g".repeat(64)}&token=$tokenLower")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower&token=${tokenLower.dropLast(1)}")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower&token=${tokenLower}0")))
        assertNull(parsePairingUri(uri(query = "$base&fp=$fpLower&token=${"z".repeat(64)}")))
    }

    @Test
    fun rejectsMalformedPercentEncodingAndInvalidUtf8() {
        val base = "v=1&host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower"
        assertNull(parsePairingUri(uri(query = "$base&name=%")))
        assertNull(parsePairingUri(uri(query = "$base&name=%2")))
        assertNull(parsePairingUri(uri(query = "$base&name=%ZZ")))
        assertNull(parsePairingUri(uri(query = "$base&name=%FF%FE")))
        assertNull(parsePairingUri(uri(query = "v=1&host=h&name=%C3%28&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower")))
        assertNull(parsePairingUri("$base&"))
        assertNull(parsePairingUri("deck://pair?$base&&x=1"))
        assertNull(parsePairingUri("deck://pair?$base&noequals"))
    }

    @Test
    fun neverThrowsOnArbitraryInput() {
        val inputs = listOf(
            "deck://pair",
            "deck://pair?",
            "deck://pair???",
            "deck://pair?v=1&host=%&name=%&addr=%&fp=%&token=%",
            "\u0000",
            "deck://pair?v=1#%",
            "deck://pair?v=1&host=%F0%9F%98%80&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower",
        )
        for (input in inputs) {
            try {
                parsePairingUri(input)
            } catch (t: Throwable) {
                throw AssertionError("parsePairingUri threw for input: $input", t)
            }
        }
    }
}
