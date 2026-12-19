package com.rijhan.deck

import com.google.protobuf.ByteString
import com.rijhan.deck.proto.PingRequest
import com.rijhan.deck.proto.Request
import com.rijhan.deck.proto.Scope
import com.rijhan.deck.proto.ServerHello
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ProtocolSmokeTest {
    @Test
    fun serverHelloRoundTrips() {
        val hello = ServerHello.newBuilder()
            .setProtocolVersion(1)
            .setHostId("host-123")
            .setHostName("cane-desktop")
            .setServerNonce(ByteString.copyFrom(byteArrayOf(1, 2, 3, 4)))
            .setServerTimeMs(1_700_000_000_000L)
            .build()

        val parsed = ServerHello.parseFrom(hello.toByteArray())

        assertEquals(hello, parsed)
        assertEquals(1, parsed.protocolVersion)
        assertEquals("host-123", parsed.hostId)
        assertEquals("cane-desktop", parsed.hostName)
        assertArrayEquals(byteArrayOf(1, 2, 3, 4), parsed.serverNonce.toByteArray())
        assertEquals(1_700_000_000_000L, parsed.serverTimeMs)
    }

    @Test
    fun requestWithPingRoundTrips() {
        val request = Request.newBuilder()
            .setId(42)
            .setPing(
                PingRequest.newBuilder()
                    .setClientTimeMs(1_700_000_123_456L),
            )
            .build()

        assertTrue(request.hasPing())
        assertEquals(Request.BodyCase.PING, request.bodyCase)

        val parsed = Request.parseFrom(request.toByteArray())

        assertEquals(request, parsed)
        assertEquals(42L, parsed.id)
        assertEquals(Request.BodyCase.PING, parsed.bodyCase)
        assertEquals(1_700_000_123_456L, parsed.ping.clientTimeMs)
    }

    @Test
    fun scopeEnumNumbersMatchWireContract() {
        assertEquals(1, Scope.SCOPE_USAGE_READ.number)
    }
}
