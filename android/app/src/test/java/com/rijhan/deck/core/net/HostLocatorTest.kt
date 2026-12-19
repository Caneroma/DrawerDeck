package com.rijhan.deck.core.net

import java.net.InetAddress
import org.junit.Assert.assertEquals
import org.junit.Test

class HostLocatorTest {
    private val hostId = "3f9c2a10-7d4e-4b8a-9c11-5e6f7a8b9c0d"

    private fun v4(a: Int, b: Int, c: Int, d: Int): InetAddress =
        InetAddress.getByAddress(byteArrayOf(a.toByte(), b.toByte(), c.toByte(), d.toByte()))

    private fun v6(): InetAddress = InetAddress.getByAddress(ByteArray(16) { if (it == 15) 1 else 0 })

    @Test
    fun matchingIdAndIpv4AddressProducesOneEndpoint() {
        val endpoints = matchingEndpoints(
            idAttribute = hostId.toByteArray(Charsets.UTF_8),
            host = v4(192, 168, 1, 20),
            port = 47653,
            hostId = hostId,
        )

        assertEquals(listOf("192.168.1.20:47653"), endpoints)
    }

    @Test
    fun otherHostIdsAndMissingIdsAreIgnored() {
        assertEquals(
            emptyList<String>(),
            matchingEndpoints("someone-else".toByteArray(), v4(192, 168, 1, 20), 47653, hostId),
        )
        assertEquals(emptyList<String>(), matchingEndpoints(null, v4(192, 168, 1, 20), 47653, hostId))
    }

    @Test
    fun invalidUtf8IdDoesNotThrowAndDoesNotMatch() {
        val endpoints = matchingEndpoints(
            idAttribute = byteArrayOf(0xff.toByte(), 0xfe.toByte()),
            host = v4(192, 168, 1, 20),
            port = 47653,
            hostId = hostId,
        )

        assertEquals(emptyList<String>(), endpoints)
    }

    @Test
    fun ipv6_loopback_linkLocal_unspecified_and_missing_hosts_are_skipped() {
        assertEquals(null, ipv4Endpoint(v6(), 47653))
        assertEquals(null, ipv4Endpoint(v4(127, 0, 0, 1), 47653))
        assertEquals(null, ipv4Endpoint(v4(169, 254, 10, 20), 47653))
        assertEquals(null, ipv4Endpoint(v4(0, 0, 0, 0), 47653))
        assertEquals(null, ipv4Endpoint(null, 47653))
    }

    @Test
    fun ports_outside_the_valid_range_are_skipped() {
        assertEquals(null, ipv4Endpoint(v4(10, 0, 0, 5), 0))
        assertEquals(null, ipv4Endpoint(v4(10, 0, 0, 5), 65536))
        assertEquals("10.0.0.5:65535", ipv4Endpoint(v4(10, 0, 0, 5), 65535))
    }
}
