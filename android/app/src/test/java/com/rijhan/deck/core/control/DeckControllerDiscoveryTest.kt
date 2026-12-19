package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.ConnectionEvent
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.PairingPayload
import com.rijhan.deck.core.storage.PairedHostStore
import com.rijhan.deck.proto.Envelope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DeckControllerDiscoveryTest {
    private class FakeTransport : DeckTransport {
        private val _state = MutableStateFlow<ConnectionState>(ConnectionState.Disconnected)
        override val state: StateFlow<ConnectionState> = _state

        private val _events = MutableSharedFlow<ConnectionEvent>(extraBufferCapacity = 64)
        override val events: SharedFlow<ConnectionEvent> = _events

        val connects = mutableListOf<PairedHost>()

        fun setState(state: ConnectionState) {
            _state.value = state
        }

        override fun startPairing(payload: PairingPayload, deviceName: String) = Unit

        override fun connect(host: PairedHost) {
            connects += host
        }

        override fun send(envelope: Envelope): Boolean = true

        override fun stop() {
            _state.value = ConnectionState.Disconnected
        }
    }

    private class FakeStore(initial: PairedHost?) : PairedHostStore {
        private val _host = MutableStateFlow(initial)
        override val host: Flow<PairedHost?> = _host
        val saves = mutableListOf<PairedHost>()

        override suspend fun save(host: PairedHost) {
            saves += host
            _host.value = host
        }

        override suspend fun clear() {
            _host.value = null
        }
    }

    private val fingerprint = "ab".repeat(32)
    private val storedAddress = "192.168.1.10:9443"

    private fun host() = PairedHost(
        hostId = "host-1",
        hostName = "Desk",
        fingerprintHex = fingerprint,
        addresses = listOf(storedAddress),
        deviceId = "device-1",
        deviceName = "Test Phone",
        grantedScopeNumbers = listOf(1, 2, 3, 4, 5),
    )

    private val controllerScopes = mutableListOf<CoroutineScope>()

    @After
    fun cancelControllerScopes() {
        controllerScopes.forEach { it.cancel() }
        controllerScopes.clear()
    }

    private fun TestScope.newController(
        transport: FakeTransport,
        store: FakeStore,
        locator: FakeHostLocator,
    ): DeckController {
        val scope = CoroutineScope(SupervisorJob() + StandardTestDispatcher(testScheduler))
        controllerScopes += scope
        return DeckController(
            transport = transport,
            store = store,
            locator = locator,
            scope = scope,
            deviceName = "Test Phone",
            nowMs = { 1_000L },
        )
    }

    private fun TestScope.startWithStoredHost(
        transport: FakeTransport,
        store: FakeStore,
        locator: FakeHostLocator,
    ): DeckController {
        val controller = newController(transport, store, locator)
        controller.start()
        advanceUntilIdle()
        return controller
    }

    @Test
    fun noDiscoveryWhileTheConnectionIsReady() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val controller = startWithStoredHost(transport, FakeStore(host()), locator)

        transport.setState(ConnectionState.Ready())
        advanceTimeBy(60_000)
        runCurrent()

        assertTrue(locator.requestedIds.isEmpty())
        assertFalse(controller.state.value.discovering)
    }

    @Test
    fun discoveryStartsFiveSecondsAfterTheConnectionLeavesReady() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val controller = startWithStoredHost(transport, FakeStore(host()), locator)
        transport.setState(ConnectionState.Ready())
        runCurrent()

        transport.setState(ConnectionState.Reconnecting(1, "Could not reach host"))
        runCurrent()
        advanceTimeBy(AddressHealingDelay - 1)
        runCurrent()
        assertTrue(locator.requestedIds.isEmpty())
        assertFalse(controller.state.value.discovering)

        advanceTimeBy(1)
        runCurrent()
        assertEquals(listOf("host-1"), locator.requestedIds)
        assertTrue(controller.state.value.discovering)
    }

    @Test
    fun aQuickReconnectThatReachesReadyInTimeNeverStartsDiscovery() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val controller = startWithStoredHost(transport, FakeStore(host()), locator)

        transport.setState(ConnectionState.Connecting)
        runCurrent()
        advanceTimeBy(3_000)
        transport.setState(ConnectionState.Ready())
        advanceTimeBy(60_000)
        runCurrent()

        assertTrue(locator.requestedIds.isEmpty())
        assertFalse(controller.state.value.discovering)
    }

    @Test
    fun discoveryStopsWhenTheConnectionIsReadyAgain() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val controller = startWithStoredHost(transport, FakeStore(host()), locator)
        transport.setState(ConnectionState.Failed("Could not reach host"))
        advanceTimeBy(AddressHealingDelay)
        runCurrent()
        assertTrue(controller.state.value.discovering)

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        assertFalse(controller.state.value.discovering)
        assertEquals(1, locator.cancellations)
    }

    @Test
    fun discoveredAddressesAreSavedInFrontAndTheConnectionRetriesWithThem() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val store = FakeStore(host())
        val controller = startWithStoredHost(transport, store, locator)
        val connectsBefore = transport.connects.size
        transport.setState(ConnectionState.Reconnecting(1, "Could not reach host"))
        advanceTimeBy(AddressHealingDelay)
        runCurrent()

        locator.report(listOf("192.168.1.99:9443"))
        advanceUntilIdle()

        val expected = listOf("192.168.1.99:9443", storedAddress)
        assertEquals(1, store.saves.size)
        assertEquals(expected, store.saves.single().addresses)
        assertEquals(expected, controller.state.value.pairedHost?.addresses)
        assertEquals(connectsBefore + 1, transport.connects.size)
        assertEquals(expected, transport.connects.last().addresses)
    }

    @Test
    fun repeatedIdenticalDiscoveryPersistsOnlyOnce() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val store = FakeStore(host())
        startWithStoredHost(transport, store, locator)
        val connectsBefore = transport.connects.size
        transport.setState(ConnectionState.Reconnecting(1, "Could not reach host"))
        advanceTimeBy(AddressHealingDelay)
        runCurrent()

        locator.report(listOf("192.168.1.99:9443"))
        advanceUntilIdle()
        locator.report(listOf("192.168.1.99:9443"))
        advanceUntilIdle()

        assertEquals(1, store.saves.size)
        assertEquals(connectsBefore + 1, transport.connects.size)
    }

    @Test
    fun discoveryThatOnlyRepeatsKnownAddressesChangesNothing() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val store = FakeStore(host())
        startWithStoredHost(transport, store, locator)
        val connectsBefore = transport.connects.size
        transport.setState(ConnectionState.Reconnecting(1, "Could not reach host"))
        advanceTimeBy(AddressHealingDelay)
        runCurrent()

        locator.report(emptyList())
        locator.report(listOf(storedAddress))
        advanceUntilIdle()

        assertTrue(store.saves.isEmpty())
        assertEquals(connectsBefore, transport.connects.size)
    }

    @Test
    fun unpairCancelsDiscoveryAndLaterResultsAreIgnored() = runTest {
        val locator = FakeHostLocator()
        val transport = FakeTransport()
        val store = FakeStore(host())
        val controller = startWithStoredHost(transport, store, locator)
        transport.setState(ConnectionState.Reconnecting(1, "Could not reach host"))
        advanceTimeBy(AddressHealingDelay)
        runCurrent()
        assertTrue(controller.state.value.discovering)

        controller.unpair()
        advanceUntilIdle()
        locator.report(listOf("192.168.1.99:9443"))
        advanceUntilIdle()

        assertEquals(1, locator.cancellations)
        assertFalse(controller.state.value.discovering)
        assertTrue(store.saves.isEmpty())
    }

    private companion object {
        const val AddressHealingDelay = 5_000L
    }
}
