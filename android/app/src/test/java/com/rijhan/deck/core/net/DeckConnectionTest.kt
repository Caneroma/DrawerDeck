package com.rijhan.deck.core.net

import com.google.protobuf.ByteString
import com.rijhan.deck.core.crypto.DeviceSigner
import com.rijhan.deck.proto.Envelope
import com.rijhan.deck.proto.PairRequest
import com.rijhan.deck.proto.Scope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import okhttp3.OkHttpClient
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.security.SecureRandom

@OptIn(ExperimentalCoroutinesApi::class)
class DeckConnectionTest {
    private class FakeSigner : DeviceSigner {
        override fun publicKeySpki(): ByteArray = byteArrayOf(1, 2, 3)
        override fun sign(message: ByteArray): ByteArray = byteArrayOf(4, 5, 6)
    }

    private val pin = "ab".repeat(32)
    private val token = "cd".repeat(32)

    private fun payload(addresses: List<String> = emptyList()) = PairingPayload(
        version = 1,
        hostId = "host-1",
        hostName = "Desk",
        addresses = addresses,
        fingerprintHex = pin,
        tokenHex = token,
    )

    private fun host(addresses: List<String> = emptyList()) = PairedHost(
        hostId = "host-1",
        hostName = "Desk",
        fingerprintHex = pin,
        addresses = addresses,
        deviceId = "device-1",
        deviceName = "Phone",
        grantedScopeNumbers = listOf(Scope.SCOPE_USAGE_READ.number),
    )

    /**
     * A test-dispatcher-backed scope sharing [TestScope.testScheduler]. Using
     * an explicit scope (rather than backgroundScope, whose tasks are not
     * driven by advanceUntilIdle) lets tests control the event pump.
     */
    private fun TestScope.newConnectionScope(): CoroutineScope =
        CoroutineScope(SupervisorJob() + StandardTestDispatcher(testScheduler))

    @Test
    fun candidateUrlBuildsHttpsWebSocketOrigin() {
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = CoroutineScope(SupervisorJob()),
            clientFactory = { error("clientFactory must not be called") },
        )

        assertEquals("https://192.168.1.10:9443/", connection.candidateUrl("192.168.1.10:9443"))
        assertEquals("https://[2001:db8::1]:9443/", connection.candidateUrl("[2001:db8::1]:9443"))
        assertEquals("https://deck.local:8443/", connection.candidateUrl("deck.local:8443"))
    }

    @Test
    fun initialStateIsDisconnectedAndEventsDoNotReplay() = runTest {
        val connectionScope = newConnectionScope()
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = { error("clientFactory must not be called") },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        assertEquals(ConnectionState.Disconnected, connection.state.value)
        assertTrue(received.isEmpty())
        assertFalse(connection.send(Envelope.getDefaultInstance()))
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun pairingWithoutAddressesFailsSynchronouslyAndDeliversOrderedStateEvents() = runTest {
        val connectionScope = newConnectionScope()
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = { error("clientFactory must not be called") },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        connection.startPairing(payload(addresses = emptyList()), "Phone")

        // State updates synchronously; events flow through the ordered coroutine pump.
        assertEquals(ConnectionState.Failed("Could not reach the host at any listed address."), connection.state.value)
        assertTrue(received.isEmpty())

        advanceUntilIdle()

        assertEquals(
            listOf(
                ConnectionEvent.StateChanged(ConnectionState.Connecting),
                ConnectionEvent.StateChanged(ConnectionState.Failed("Could not reach the host at any listed address.")),
            ),
            received,
        )
        assertFalse(connection.send(Envelope.getDefaultInstance()))
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun connectWithoutAddressesFailsWithoutTouchingNetwork() = runTest {
        val connectionScope = newConnectionScope()
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = { error("clientFactory must not be called") },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        connection.connect(host(addresses = emptyList()))
        advanceUntilIdle()

        assertEquals(ConnectionState.Failed("No host addresses available."), connection.state.value)
        assertEquals(
            listOf(
                ConnectionEvent.StateChanged(ConnectionState.Connecting),
                ConnectionEvent.StateChanged(ConnectionState.Failed("No host addresses available.")),
            ),
            received,
        )
        assertFalse(connection.send(Envelope.getDefaultInstance()))
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun invalidPinFromClientFactoryFailsTerminally() = runTest {
        val connectionScope = newConnectionScope()
        var calls = 0
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = {
                calls++
                throw IllegalArgumentException("Invalid certificate fingerprint")
            },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        connection.startPairing(payload(addresses = listOf("127.0.0.1:9443")), "Phone")
        advanceUntilIdle()

        assertEquals(1, calls)
        assertEquals(ConnectionState.Failed("Invalid host certificate pin."), connection.state.value)
        assertEquals(
            listOf(
                ConnectionEvent.StateChanged(ConnectionState.Connecting),
                ConnectionEvent.StateChanged(ConnectionState.Failed("Invalid host certificate pin.")),
            ),
            received,
        )
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun connectWithInvalidPinFailsTerminallyWithoutRetrying() = runTest {
        val connectionScope = newConnectionScope()
        var calls = 0
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = {
                calls++
                throw IllegalArgumentException("Invalid certificate fingerprint")
            },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        connection.connect(host(addresses = listOf("127.0.0.1:9443", "[::1]:9443")))
        advanceUntilIdle()

        assertEquals(1, calls)
        assertEquals(ConnectionState.Failed("Invalid host certificate pin."), connection.state.value)
        assertEquals(
            listOf(
                ConnectionEvent.StateChanged(ConnectionState.Connecting),
                ConnectionEvent.StateChanged(ConnectionState.Failed("Invalid host certificate pin.")),
            ),
            received,
        )
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun unsupportedPairingVersionFailsWithoutTouchingNetwork() = runTest {
        val connectionScope = newConnectionScope()
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = { error("clientFactory must not be called") },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        connection.startPairing(payload().copy(version = 2), "Phone")
        advanceUntilIdle()

        assertEquals(ConnectionState.Failed("Unsupported pairing payload."), connection.state.value)
        assertEquals(
            listOf(
                ConnectionEvent.StateChanged(ConnectionState.Connecting),
                ConnectionEvent.StateChanged(ConnectionState.Failed("Unsupported pairing payload.")),
            ),
            received,
        )
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun stopMovesToDisconnectedAndCancelsPendingWork() = runTest {
        val connectionScope = newConnectionScope()
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = connectionScope,
            clientFactory = { error("clientFactory must not be called") },
        )
        val received = mutableListOf<ConnectionEvent>()
        val collector = launch { connection.events.collect { received += it } }
        runCurrent()

        connection.connect(host(addresses = emptyList()))
        connection.stop()
        advanceUntilIdle()

        assertEquals(ConnectionState.Disconnected, connection.state.value)
        assertEquals(
            listOf(
                ConnectionEvent.StateChanged(ConnectionState.Connecting),
                ConnectionEvent.StateChanged(ConnectionState.Failed("No host addresses available.")),
                ConnectionEvent.StateChanged(ConnectionState.Disconnected),
            ),
            received,
        )
        assertFalse(connection.send(Envelope.getDefaultInstance()))
        collector.cancel()
        connectionScope.cancel()
    }

    @Test
    fun pairedHostScopeHelperChecksGrantedNumbers() {
        val paired = host().copy(grantedScopeNumbers = listOf(1, 4))
        assertTrue(paired.hasScope(Scope.SCOPE_USAGE_READ))
        assertTrue(paired.hasScope(Scope.SCOPE_MACROS_RUN))
        assertFalse(paired.hasScope(Scope.SCOPE_INPUT_CONTROL))
        assertFalse(paired.hasScope(Scope.SCOPE_UNSPECIFIED))
    }

    @Test
    fun sendIsRefusedUnlessReadyAndStillDisconnectedAfterStop() {
        val connection = DeckConnection(
            signer = FakeSigner(),
            scope = CoroutineScope(SupervisorJob()),
            random = SecureRandom(),
            clientFactory = { OkHttpClient() },
        )
        val envelope = Envelope.newBuilder()
            .setProtocolVersion(1)
            .setPairRequest(
                PairRequest.newBuilder()
                    .setToken(token)
                    .setDeviceName("Phone")
                    .setDevicePublicKey(ByteString.copyFrom(byteArrayOf(1)))
                    .setSignature(ByteString.copyFrom(byteArrayOf(2)))
                    .build(),
            )
            .build()

        assertFalse(connection.send(envelope))
        connection.stop()
        assertEquals(ConnectionState.Disconnected, connection.state.value)
    }
}
