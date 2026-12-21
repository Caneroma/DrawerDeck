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
    fun acceptsValidHostnamesIpv4AndIpv6Addresses() {
        val raw = uri(
            query = "v=1&host=h&name=n" +
                "&addr=host-1.example%3A9443" +
                "&addr=example%3A8443" +
                "&addr=0.0.0.0%3A1" +
                "&addr=255.255.255.255%3A65535" +
                "&addr=%5B2001%3Adb8%3A%3A1%5D%3A9443" +
                "&fp=$fpLower&token=$tokenLower",
        )

        val payload = parsePairingUri(raw)

        assertNotNull(payload)
        assertEquals(
            listOf(
                "host-1.example:9443",
                "example:8443",
                "0.0.0.0:1",
                "255.255.255.255:65535",
                "[2001:db8::1]:9443",
            ),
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
            // Characters that could alter URL authority/path/query/fragment.
            "user%40host%3A9443",
            "host%2Fpath%3A9443",
            "host%3Fquery%3A9443",
            "host%23fragment%3A9443",
            "host%5Cbackslash%3A9443",
            "host%25percent%3A9443",
            "host_name%3A9443",
            // Invalid DNS label shapes.
            "-leading.example%3A9443",
            "trailing-.example%3A9443",
            ".leadingdot%3A9443",
            "trailingdot.%3A9443",
            "double..dot%3A9443",
            "${"a".repeat(64)}.example%3A9443",
            "${("a".repeat(63) + ".").repeat(4)}example%3A9443",
            // All-numeric hosts must be strict dotted-quad IPv4 literals.
            "1.2.3%3A9443",
            "1.2.3.4.5%3A9443",
            "256.1.1.1%3A9443",
            "1.2.3.999%3A9443",
            "01.2.3.4%3A9443",
            "2130706433%3A9443",
            // Malformed bracketed IPv6 literals.
            "%5B%3A%3A%3A%3A%5D%3A9443",
            "%5B1%3A2%3A3%3A4%3A5%3A6%3A7%3A8%3A9%5D%3A9443",
            "%5B12345%3A%3A1%5D%3A9443",
            "%5B1%3A%3A2%3A%3A3%5D%3A9443",
            "%5Bfe80%3A%3A1%25eth0%5D%3A9443",
            "%5Bfe80%3A%3A1%25%5D%3A9443",
            "%5B2001%3Adb8%3A%3A1%5Dextra%3A9443",
            "%5Bnotipv6%5D%3A9443",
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

    private fun webLink(
        host: String = "192.168.1.10:9443",
        fragment: String =
            "pair=$tokenLower&fp=$fpLower&host=host-123&name=Cane%20Desktop%20%E2%80%94%20PC" +
                "&addr=192.168.1.10%3A9443&addr=%5B2001%3Adb8%3A%3A1%5D%3A9443",
        scheme: String = "https",
        path: String = "/",
        query: String = "",
    ): String = "$scheme://$host$path" + (if (query.isEmpty()) "" else "?$query") + "#$fragment"

    @Test
    fun fullWebLinkParsesToTheSamePayloadAsTheDeckLink() {
        val deckRaw = uri(
            query = "v=1&host=host-123&name=Cane%20Desktop%20%E2%80%94%20PC" +
                "&addr=192.168.1.10%3A9443&addr=%5B2001%3Adb8%3A%3A1%5D%3A9443" +
                "&fp=$fpLower&token=$tokenLower",
        )
        val webRaw = webLink()

        val fromDeck = parsePairingUri(deckRaw)
        val fromWeb = parsePairingWebLink(webRaw)

        assertNotNull(fromDeck)
        assertNotNull(fromWeb)
        assertEquals(fromDeck, fromWeb)
        assertEquals(listOf("192.168.1.10:9443", "[2001:db8::1]:9443"), fromWeb!!.addresses)
    }

    @Test
    fun webLinkKeepsPunctuationInThePcNameAndUnknownFragmentKeysIgnored() {
        val name = "Rijhan%27s%20PC%20%26%20Co"
        val raw = webLink(
            fragment = "pair=$tokenLower&fp=$fpLower&host=host-123&name=$name" +
                "&addr=10.0.0.2%3A1&extra=ignored&other=1",
        )

        val payload = parsePairingWebLink(raw)

        assertNotNull(payload)
        assertEquals("Rijhan's PC & Co", payload!!.hostName)
        assertEquals(listOf("10.0.0.2:1"), payload.addresses)
    }

    @Test
    fun webLinkAcceptsHttpAndFallsBackToItsOwnAuthorityWhenNoAddrIsGiven() {
        val raw = webLink(
            host = "10.0.0.2:9443",
            scheme = "http",
            fragment = "pair=$tokenLower&fp=$fpLower&host=host-123&name=Cane",
        )

        val payload = parsePairingWebLink(raw)

        assertNotNull(payload)
        assertEquals(listOf("10.0.0.2:9443"), payload!!.addresses)
        assertEquals("Cane", payload.hostName)
        assertEquals(1, payload.version)
    }

    @Test
    fun webLinkFallsBackToABracketedIpv6Authority() {
        val raw = webLink(
            host = "[2001:db8::1]:9443",
            fragment = "pair=$tokenLower&fp=$fpLower&host=host-123&name=Cane",
        )

        val payload = parsePairingWebLink(raw)

        assertNotNull(payload)
        assertEquals(listOf("[2001:db8::1]:9443"), payload!!.addresses)
    }

    @Test
    fun webLinkUsesFragmentAddressesInsteadOfTheAuthority() {
        val raw = webLink(
            host = "192.168.1.10:9443",
            fragment = "pair=$tokenLower&fp=$fpLower&host=host-123&name=Cane&addr=10.9.8.7%3A8443",
        )

        val payload = parsePairingWebLink(raw)

        assertNotNull(payload)
        assertEquals(listOf("10.9.8.7:8443"), payload!!.addresses)
    }

    @Test
    fun webLinkRejectsMalformedFields() {
        // Short, long, non-hex and missing fingerprints.
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=${fpLower.dropLast(1)}&host=h&name=n&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=${fpLower}0&host=h&name=n&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=${"g".repeat(64)}&host=h&name=n&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(parsePairingWebLink(webLink(fragment = "pair=$tokenLower&host=h&name=n&addr=10.0.0.2%3A1")))
        // Missing or blank names.
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=$fpLower&host=h&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=$fpLower&host=h&name=%20%20&addr=10.0.0.2%3A1"),
            ),
        )
        // Missing token, blank host, duplicate values, malformed encoding.
        assertNull(parsePairingWebLink(webLink(fragment = "fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1")))
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=$fpLower&host=&name=n&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=$fpLower&host=h&name=n&name=n2&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=$fpLower&host=h&name=%ZZ&addr=10.0.0.2%3A1"),
            ),
        )
        // Duplicate token and invalid addresses.
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1"),
            ),
        )
        assertNull(
            parsePairingWebLink(
                webLink(fragment = "pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2"),
            ),
        )
        // Missing port in the authority when no addr is supplied.
        assertNull(
            parsePairingWebLink(
                webLink(host = "192.168.1.10", fragment = "pair=$tokenLower&fp=$fpLower&host=h&name=n"),
            ),
        )
    }

    @Test
    fun webLinkNormalizesHexAndRejectsGarbageWithoutThrowing() {
        val upper = webLink(
            fragment = "pair=${tokenLower.uppercase()}&fp=${fpLower.uppercase()}&host=h&name=n&addr=10.0.0.2%3A1",
        )
        val payload = parsePairingWebLink(upper)
        assertNotNull(payload)
        assertEquals(fpLower, payload!!.fingerprintHex)
        assertEquals(tokenLower, payload.tokenHex)

        val garbage = listOf(
            "",
            "not a uri",
            "https://192.168.1.10:9443/",
            "https://192.168.1.10:9443/#",
            "https://192.168.1.10:9443/#pair=$tokenLower",
            "https://192.168.1.10:9443/#$fpLower",
            "ftp://192.168.1.10:9443/#${"pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1"}",
            "deck://pair?v=1&host=h&name=n&addr=10.0.0.2%3A1&fp=$fpLower&token=$tokenLower",
            "https://192.168.1.10:9443/somewhere#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1",
            "https://192.168.1.10:9443/?x=1#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1",
            "https://user@192.168.1.10:9443/#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1",
            "https://192.168.1.10:9443/#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1&",
            "https://192.168.1.10:9443/#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1&&x=1",
            "https://192.168.1.10:9443/#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1&noequals",
            "https://[::1/#pair=$tokenLower&fp=$fpLower&host=h&name=n&addr=10.0.0.2%3A1",
        )
        for (input in garbage) {
            assertNull("expected null for $input", parsePairingWebLink(input))
        }
    }
}
