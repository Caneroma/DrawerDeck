package com.rijhan.deck.core.net

import com.google.protobuf.ByteString
import com.rijhan.deck.core.crypto.DeviceSigner
import com.rijhan.deck.proto.AuthResult
import com.rijhan.deck.proto.Envelope
import com.rijhan.deck.proto.PairDecision
import com.rijhan.deck.proto.PairPending
import com.rijhan.deck.proto.Scope
import com.rijhan.deck.proto.ServerHello
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString as OkioByteString
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.SecureRandom

@OptIn(ExperimentalCoroutinesApi::class)
class DeckConnectionWatchdogTest {
    private class FakeSigner : DeviceSigner {
        override fun publicKeySpki(): ByteArray = byteArrayOf(1, 2, 3)
        override fun sign(message: ByteArray): ByteArray = byteArrayOf(4, 5, 6)
    }

    private class FixedRandom(private val fraction: Double = 0.5) : SecureRandom() {
        override fun nextBytes(bytes: ByteArray) {
            bytes.fill(7)
        }

        override fun nextDouble(): Double = fraction
    }

    private class FakeWebSocket(
        private val request: Request,
        private val listener: WebSocketListener,
    ) : WebSocket {
        val sentBytes = mutableListOf<ByteArray>()
        var closed = false
        var canceled = false

        override fun request(): Request = request

        override fun queueSize(): Long = 0L

        override fun send(text: String): Boolean = true

        override fun send(bytes: OkioByteString): Boolean {
            sentBytes += bytes.toByteArray()
            return true
        }

        override fun close(code: Int, reason: String?): Boolean {
            closed = true
            return true
        }

        override fun cancel() {
            canceled = true
        }

        fun open() {
            val response = Response.Builder()
                .request(request)
                .protocol(Protocol.HTTP_1_1)
                .code(101)
                .message("Switching Protocols")
                .build()
            listener.onOpen(this, response)
        }

        fun receive(envelope: Envelope) {
            listener.onMessage(this, OkioByteString.of(*envelope.toByteArray()))
        }
    }

    private class FakeOkHttpClient : OkHttpClient() {
        val sockets = mutableListOf<FakeWebSocket>()

        override fun newWebSocket(request: Request, listener: WebSocketListener): WebSocket {
            val socket = FakeWebSocket(request, listener)
            sockets += socket
            return socket
        }
    }

    private val pin = "ab".repeat(32)
    private val token = "cd".repeat(32)
    private val timeoutMs = 1_000L

    private fun payload(addresses: List<String>, hostId: String = "host-1") = PairingPayload(
        version = 1,
        hostId = hostId,
        hostName = "Desk",
        addresses = addresses,
        fingerprintHex = pin,
        tokenHex = token,
    )

    private fun host(addresses: List<String> = listOf("127.0.0.1:9443")) = PairedHost(
        hostId = "host-1",
        hostName = "Desk",
        fingerprintHex = pin,
        addresses = addresses,
        deviceId = "device-1",
        deviceName = "Phone",
        grantedScopeNumbers = listOf(Scope.SCOPE_USAGE_READ.number),
    )

    private fun serverHello(hostId: String = "host-1"): Envelope =
        Envelope.newBuilder()
            .setProtocolVersion(1)
            .setServerHello(
                ServerHello.newBuilder()
                    .setProtocolVersion(1)
                    .setHostId(hostId)
                    .setHostName("Desk")
                    .setServerNonce(ByteString.copyFrom(ByteArray(32) { 7 }))
                    .setServerTimeMs(1_700_000_000_000L)
                    .build(),
            )
            .build()

    private fun pairPending(): Envelope =
        Envelope.newBuilder()
            .setProtocolVersion(1)
            .setPairPending(PairPending.getDefaultInstance())
            .build()

    private fun pairAccepted(): Envelope =
        Envelope.newBuilder()
            .setProtocolVersion(1)
            .setPairDecision(
                PairDecision.newBuilder()
                    .setAccepted(true)
                    .setDeviceId("device-1")
                    .addGrantedScopes(Scope.SCOPE_USAGE_READ)
                    .build(),
            )
            .build()

    private fun authOk(): Envelope =
        Envelope.newBuilder()
            .setProtocolVersion(1)
            .setAuthResult(
                AuthResult.newBuilder()
                    .setOk(true)
                    .addGrantedScopes(Scope.SCOPE_USAGE_READ)
                    .setServerTimeMs(1_700_000_000_000L)
                    .build(),
            )
            .build()

    private fun TestScope.newConnectionScope(): CoroutineScope =
        CoroutineScope(SupervisorJob() + StandardTestDispatcher(testScheduler))

    private fun runConnectionTest(
        block: suspend TestScope.(CoroutineScope) -> Unit,
    ) = runTest {
        val connectionScope = newConnectionScope()
        try {
            block(connectionScope)
        } finally {
            connectionScope.cancel()
        }
    }

    private fun TestScope.newConnection(client: FakeOkHttpClient, scope: CoroutineScope): DeckConnection =
        DeckConnection(
            signer = FakeSigner(),
            scope = scope,
            random = FixedRandom(),
            clientFactory = { client },
            handshakeTimeoutMs = timeoutMs,
        )

    @Test
    fun stalledPairingAttemptTimesOutRotatesCandidatesThenFails() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.startPairing(payload(addresses = listOf("a:9443", "b:9443")), "Phone")
        runCurrent()
        assertEquals(ConnectionState.Connecting, connection.state.value)
        assertEquals(1, client.sockets.size)

        advanceTimeBy(timeoutMs - 1)
        runCurrent()
        assertEquals(1, client.sockets.size)
        assertFalse(client.sockets[0].canceled)

        advanceTimeBy(1)
        runCurrent()
        assertTrue(client.sockets[0].canceled)
        assertEquals(2, client.sockets.size)
        assertEquals(ConnectionState.Connecting, connection.state.value)

        advanceTimeBy(timeoutMs)
        runCurrent()
        assertTrue(client.sockets[1].canceled)
        assertEquals(
            ConnectionState.Failed("Could not reach the host at any listed address."),
            connection.state.value,
        )
    }

    @Test
    fun pairingStalledAwaitingPairResponseTimesOutAndFailsCleanly() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.startPairing(payload(addresses = listOf("a:9443")), "Phone")
        runCurrent()
        val socket = client.sockets.single()
        socket.open()
        socket.receive(serverHello())
        assertEquals(ConnectionState.Pairing, connection.state.value)
        assertEquals(1, socket.sentBytes.size)

        advanceTimeBy(timeoutMs)
        runCurrent()
        assertTrue(socket.canceled || socket.closed)
        assertEquals(
            ConnectionState.Failed("Connection lost during pairing."),
            connection.state.value,
        )
    }

    @Test
    fun pairingWaitsUnboundedForHostApprovalAfterPairPending() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.startPairing(payload(addresses = listOf("a:9443")), "Phone")
        runCurrent()
        val socket = client.sockets.single()
        socket.open()
        socket.receive(serverHello())
        socket.receive(pairPending())
        assertEquals(ConnectionState.AwaitingApproval, connection.state.value)

        advanceTimeBy(timeoutMs * 10)
        runCurrent()
        assertEquals(ConnectionState.AwaitingApproval, connection.state.value)
        assertFalse(socket.canceled)
        assertFalse(socket.closed)

        // The still-open socket can finish pairing after the long approval wait.
        socket.receive(pairAccepted())
        assertTrue(socket.closed)
        assertEquals(ConnectionState.AwaitingApproval, connection.state.value)
    }

    @Test
    fun pairedAttemptStalledBeforeSocketOpenBacksOffAndReconnects() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.connect(host())
        runCurrent()
        assertEquals(ConnectionState.Connecting, connection.state.value)
        assertEquals(1, client.sockets.size)

        advanceTimeBy(timeoutMs)
        runCurrent()
        assertTrue(client.sockets[0].canceled)
        assertEquals(
            ConnectionState.Reconnecting(1, "Could not reach host"),
            connection.state.value,
        )
        assertEquals(1, client.sockets.size)

        // Full-jitter backoff with FixedRandom(0.5) is 250 ms for attempt zero.
        advanceTimeBy(250)
        runCurrent()
        assertEquals(2, client.sockets.size)
        assertEquals(
            ConnectionState.Reconnecting(1, "Could not reach host"),
            connection.state.value,
        )
    }

    @Test
    fun pairedAttemptStalledAwaitingAuthResultReconnectsWithBackoff() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.connect(host())
        runCurrent()
        val socket = client.sockets.single()
        socket.open()
        socket.receive(serverHello())
        assertEquals(ConnectionState.Authenticating, connection.state.value)
        assertEquals(1, socket.sentBytes.size)

        advanceTimeBy(timeoutMs)
        runCurrent()
        assertTrue(socket.canceled)
        assertEquals(
            ConnectionState.Reconnecting(1, "Connection lost"),
            connection.state.value,
        )
    }

    @Test
    fun phaseProgressCancelsOldWatchdogAndRearmsForNextPhase() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.connect(host())
        runCurrent()
        val socket = client.sockets.single()
        advanceTimeBy(timeoutMs - 100)
        runCurrent()

        socket.open()
        socket.receive(serverHello())
        assertEquals(ConnectionState.Authenticating, connection.state.value)

        // The original deadline passes here; it must not fire after progress.
        advanceTimeBy(500)
        runCurrent()
        assertEquals(ConnectionState.Authenticating, connection.state.value)
        assertFalse(socket.canceled)

        // The re-armed deadline for AwaitingAuthResult is 1000 ms after ServerHello.
        advanceTimeBy(timeoutMs - 500)
        runCurrent()
        assertTrue(socket.canceled)
        assertEquals(
            ConnectionState.Reconnecting(1, "Connection lost"),
            connection.state.value,
        )
    }

    @Test
    fun readyConnectionCancelsWatchdogWithNoLateSideEffects() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.connect(host())
        runCurrent()
        val socket = client.sockets.single()
        socket.open()
        socket.receive(serverHello())
        socket.receive(authOk())
        assertEquals(ConnectionState.Ready(rttMs = null), connection.state.value)

        advanceTimeBy(timeoutMs * 3)
        runCurrent()
        assertEquals(ConnectionState.Ready(rttMs = null), connection.state.value)
        assertEquals(1, client.sockets.size)
        assertFalse(socket.canceled)
    }

    @Test
    fun reconnectWithChangedGrantedScopesEmitsAuthenticatedWithUpdatedHost() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)
        val authenticated = mutableListOf<PairedHost>()
        connectionScope.launch {
            connection.events.collect { event ->
                if (event is ConnectionEvent.Authenticated) authenticated += event.host
            }
        }

        connection.connect(host())
        runCurrent()
        val socket = client.sockets.single()
        socket.open()
        socket.receive(serverHello())
        val regrant = Envelope.newBuilder()
            .setProtocolVersion(1)
            .setAuthResult(
                AuthResult.newBuilder()
                    .setOk(true)
                    .addGrantedScopes(Scope.SCOPE_USAGE_READ)
                    .addGrantedScopes(Scope.SCOPE_SYSTEM_POWER)
                    .setServerTimeMs(1_700_000_000_000L)
                    .build(),
            )
            .build()
        socket.receive(regrant)
        runCurrent()

        assertEquals(ConnectionState.Ready(rttMs = null), connection.state.value)
        assertEquals(1, authenticated.size)
        assertEquals(
            listOf(Scope.SCOPE_USAGE_READ.number, Scope.SCOPE_SYSTEM_POWER.number),
            authenticated.single().grantedScopeNumbers,
        )
    }

    @Test
    fun stopCancelsWatchdogWithoutLateTimeoutSideEffects() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.connect(host())
        runCurrent()
        val socket = client.sockets.single()

        connection.stop()
        advanceTimeBy(timeoutMs * 2)
        runCurrent()
        assertTrue(socket.closed || socket.canceled)
        assertEquals(ConnectionState.Disconnected, connection.state.value)
        assertEquals(1, client.sockets.size)
    }

    @Test
    fun pairingRejectsServerHelloWhoseHostIdDiffersFromQrPayload() = runConnectionTest { connectionScope ->
        val client = FakeOkHttpClient()
        val connection = newConnection(client, connectionScope)

        connection.startPairing(
            payload(addresses = listOf("a:9443"), hostId = "host-1"),
            "Phone",
        )
        runCurrent()
        val socket = client.sockets.single()
        socket.open()
        socket.receive(serverHello(hostId = "host-other"))

        assertEquals(
            ConnectionState.Failed("Invalid server hello."),
            connection.state.value,
        )
        assertTrue(socket.sentBytes.isEmpty())
        assertTrue(socket.closed || socket.canceled)

        advanceTimeBy(timeoutMs * 2)
        runCurrent()
        assertEquals(
            ConnectionState.Failed("Invalid server hello."),
            connection.state.value,
        )
    }
}
