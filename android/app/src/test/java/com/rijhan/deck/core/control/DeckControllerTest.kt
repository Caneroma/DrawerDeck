package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.ConnectionEvent
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.PairingPayload
import com.rijhan.deck.core.storage.PairedHostStore
import com.google.protobuf.ByteString
import com.rijhan.deck.proto.Envelope
import com.rijhan.deck.proto.Event
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.Macro
import com.rijhan.deck.proto.MacroList
import com.rijhan.deck.proto.MediaAction
import com.rijhan.deck.proto.MediaArtwork
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.MediaPlayer
import com.rijhan.deck.proto.MediaSnapshot
import com.rijhan.deck.proto.PlaybackState
import com.rijhan.deck.proto.PointerMove
import com.rijhan.deck.proto.ProtocolError
import com.rijhan.deck.proto.Request
import com.rijhan.deck.proto.Response
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.proto.SystemSnapshot
import com.rijhan.deck.proto.UsageSnapshot
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class DeckControllerTest {
    private class FakeTransport : DeckTransport {
        private val _state = MutableStateFlow<ConnectionState>(ConnectionState.Disconnected)
        override val state: StateFlow<ConnectionState> = _state

        private val _events = MutableSharedFlow<ConnectionEvent>(extraBufferCapacity = 64)
        override val events: SharedFlow<ConnectionEvent> = _events

        val sent = mutableListOf<Envelope>()
        val pairCalls = mutableListOf<Pair<String, PairingPayload>>()
        val connects = mutableListOf<PairedHost>()
        var stops = 0
        var sendResult: (Envelope) -> Boolean = { true }

        fun setState(state: ConnectionState) {
            _state.value = state
        }

        fun emit(event: ConnectionEvent) {
            assertTrue("event buffer unexpectedly full", _events.tryEmit(event))
        }

        override fun startPairing(payload: PairingPayload, deviceName: String) {
            pairCalls += deviceName to payload
        }

        override fun connect(host: PairedHost) {
            connects += host
        }

        override fun send(envelope: Envelope): Boolean {
            val accepted = sendResult(envelope)
            if (accepted) sent += envelope
            return accepted
        }

        override fun stop() {
            stops++
            _state.value = ConnectionState.Disconnected
        }
    }

    private class FakeStore(initial: PairedHost? = null) : PairedHostStore {
        private val _host = MutableStateFlow(initial)
        override val host: Flow<PairedHost?> = _host
        val saves = mutableListOf<PairedHost>()
        var clears = 0

        override suspend fun save(host: PairedHost) {
            saves += host
            _host.value = host
        }

        override suspend fun clear() {
            clears++
            _host.value = null
        }
    }

    private val fingerprint = "ab".repeat(32)
    private val token = "cd".repeat(32)

    private fun payload() = PairingPayload(
        version = 1,
        hostId = "host-1",
        hostName = "Desk",
        addresses = listOf("192.168.1.10:9443"),
        fingerprintHex = fingerprint,
        tokenHex = token,
    )

    private fun host() = PairedHost(
        hostId = "host-1",
        hostName = "Desk",
        fingerprintHex = fingerprint,
        addresses = listOf("192.168.1.10:9443"),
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

    private fun TestScope.newControllerScope(): CoroutineScope {
        val scope = CoroutineScope(SupervisorJob() + StandardTestDispatcher(testScheduler))
        controllerScopes += scope
        return scope
    }

    private fun TestScope.newController(
        transport: FakeTransport = FakeTransport(),
        store: FakeStore = FakeStore(),
        now: () -> Long = { 1_000L },
        deviceName: String = "Test Phone",
        locator: FakeHostLocator = FakeHostLocator(),
    ): DeckController = DeckController(
        transport = transport,
        store = store,
        locator = locator,
        scope = newControllerScope(),
        deviceName = deviceName,
        nowMs = now,
    )

    private fun subscribeNotices(controller: DeckController): MutableList<String> {
        val notices = mutableListOf<String>()
        controllerScopes.last().launch { controller.notices.collect { notices += it } }
        return notices
    }

    private fun requests(transport: FakeTransport): List<Request> =
        transport.sent.mapNotNull { envelope ->
            if (envelope.hasRequest()) envelope.request else null
        }

    private fun responseEnvelope(
        id: Long,
        ok: Boolean,
        errorCode: String = "",
        errorMessage: String = "",
        result: (Response.Builder) -> Unit = {},
    ): Envelope {
        val response = Response.newBuilder()
            .setId(id)
            .setOk(ok)
        if (!ok) {
            response.setError(
                ProtocolError.newBuilder()
                    .setCode(errorCode)
                    .setMessage(errorMessage)
                    .build(),
            )
        }
        result(response)
        return Envelope.newBuilder()
            .setProtocolVersion(1)
            .setResponse(response.build())
            .build()
    }

    private fun emitEnvelope(transport: FakeTransport, envelope: Envelope) {
        transport.emit(ConnectionEvent.EnvelopeReceived(envelope))
    }

    private fun emitEvent(transport: FakeTransport, event: Event) {
        emitEnvelope(
            transport,
            Envelope.newBuilder()
                .setProtocolVersion(1)
                .setEvent(event)
                .build(),
        )
    }

    // ---- Pairing lifecycle ----

    @Test
    fun pairedEventSavesHostUpdatesStateAndConnects() = runTest {
        val transport = FakeTransport()
        val store = FakeStore()
        val controller = newController(transport, store)
        controller.start()
        advanceUntilIdle()

        controller.pair(payload())
        assertEquals(1, transport.pairCalls.size)
        assertEquals("Test Phone", transport.pairCalls.single().first)
        assertEquals(payload(), transport.pairCalls.single().second)
        assertNull(controller.state.value.pairingError)

        transport.emit(ConnectionEvent.Paired(host()))
        advanceUntilIdle()

        assertEquals(listOf(host()), store.saves)
        assertEquals(host(), controller.state.value.pairedHost)
        assertNull(controller.state.value.pairingError)
        assertEquals(listOf(host()), transport.connects)
    }

    @Test
    fun storedHostAutoConnectsOnStart() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, FakeStore(initial = host()))

        controller.start()
        advanceUntilIdle()

        assertEquals(host(), controller.state.value.pairedHost)
        assertEquals(listOf(host()), transport.connects)
        assertTrue(transport.sent.isEmpty())
    }

    @Test
    fun startIsIdempotentAndDoesNotDuplicateCollectors() = runTest {
        val transport = FakeTransport()
        val store = FakeStore()
        val controller = newController(transport, store)

        controller.start()
        controller.start()
        advanceUntilIdle()
        controller.start()
        advanceUntilIdle()

        transport.emit(ConnectionEvent.Paired(host()))
        advanceUntilIdle()

        assertEquals(1, store.saves.size)
        assertEquals(1, transport.connects.size)

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        controller.watch(setOf(Stream.STREAM_USAGE))
        advanceUntilIdle()

        assertEquals(1, requests(transport).size)
        assertEquals(Stream.STREAM_USAGE, requests(transport).single().watch.stream)
    }

    @Test
    fun pairingFailureSetsErrorAndClearsOnNextPair() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        controller.pair(payload())
        advanceUntilIdle()
        transport.setState(ConnectionState.Failed("Could not reach host"))
        advanceUntilIdle()

        assertEquals(ConnectionState.Failed("Could not reach host"), controller.state.value.connection)
        assertEquals("Could not reach host", controller.state.value.pairingError)
        assertNull(controller.state.value.pairedHost)

        controller.pair(payload())
        assertNull(controller.state.value.pairingError)
        advanceUntilIdle()
        assertNull(controller.state.value.pairingError)

        transport.setState(ConnectionState.Failed("Pairing was denied."))
        advanceUntilIdle()
        assertEquals("Pairing was denied.", controller.state.value.pairingError)
    }

    @Test
    fun pairingErrorClearsWhenPairedEventArrives() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        transport.setState(ConnectionState.Failed("Could not reach host"))
        advanceUntilIdle()
        assertEquals("Could not reach host", controller.state.value.pairingError)

        transport.emit(ConnectionEvent.Paired(host()))
        advanceUntilIdle()
        assertNull(controller.state.value.pairingError)
        assertEquals(host(), controller.state.value.pairedHost)
    }

    @Test
    fun authFailureAfterPairingDoesNotSetPairingError() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        transport.emit(ConnectionEvent.Paired(host()))
        advanceUntilIdle()
        assertNotNull(controller.state.value.pairedHost)

        transport.setState(ConnectionState.Failed("Authentication failed."))
        advanceUntilIdle()

        assertEquals(ConnectionState.Failed("Authentication failed."), controller.state.value.connection)
        assertNull(controller.state.value.pairingError)
        assertEquals(host(), controller.state.value.pairedHost)
    }

    @Test
    fun cancelPairingStopsTransportAndClearsError() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        controller.pair(payload())
        advanceUntilIdle()
        transport.setState(ConnectionState.Failed("Nope"))
        advanceUntilIdle()
        assertEquals("Nope", controller.state.value.pairingError)

        controller.cancelPairing()
        advanceUntilIdle()

        assertEquals(1, transport.stops)
        assertNull(controller.state.value.pairingError)
        assertNull(controller.state.value.pairedHost)
        assertEquals(ConnectionState.Disconnected, controller.state.value.connection)
    }

    // ---- Streams and Ready resubscription ----

    @Test
    fun readyResubscribesDesiredStreamsQueuedBeforeReady() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        controller.watch(setOf(Stream.STREAM_SYSTEM, Stream.STREAM_USAGE))
        advanceUntilIdle()
        assertTrue(transport.sent.isEmpty())

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(
            listOf(Stream.STREAM_USAGE, Stream.STREAM_SYSTEM),
            sentRequests.map { it.watch.stream },
        )
        assertEquals(listOf(1L, 2L), sentRequests.map { it.id })
        assertTrue(transport.sent.all { it.protocolVersion == 1 })
    }

    @Test
    fun readyWithNoDesiredStreamsSendsNothing() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        assertTrue(transport.sent.isEmpty())
    }

    @Test
    fun watchWhileReadyDiffsUnwatchAndWatch() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.watch(setOf(Stream.STREAM_USAGE, Stream.STREAM_SYSTEM))
        advanceUntilIdle()
        assertEquals(2, transport.sent.size)
        transport.sent.clear()

        controller.watch(setOf(Stream.STREAM_SYSTEM, Stream.STREAM_MACROS))
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(2, sentRequests.size)
        assertTrue(sentRequests[0].hasUnwatch())
        assertEquals(Stream.STREAM_USAGE, sentRequests[0].unwatch.stream)
        assertTrue(sentRequests[1].hasWatch())
        assertEquals(Stream.STREAM_MACROS, sentRequests[1].watch.stream)
        assertEquals(listOf(3L, 4L), sentRequests.map { it.id })

        // Calling watch with the same set again is a no-op.
        transport.sent.clear()
        controller.watch(setOf(Stream.STREAM_SYSTEM, Stream.STREAM_MACROS))
        advanceUntilIdle()
        assertTrue(transport.sent.isEmpty())
    }

    @Test
    fun watchWhileDisconnectedQueuesOnlyLatestDesiredSet() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        controller.watch(setOf(Stream.STREAM_USAGE))
        controller.watch(setOf(Stream.STREAM_MACROS, Stream.STREAM_SYSTEM))
        advanceUntilIdle()
        assertTrue(transport.sent.isEmpty())

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(
            listOf(Stream.STREAM_SYSTEM, Stream.STREAM_MACROS),
            sentRequests.map { it.watch.stream },
        )
        assertEquals(listOf(1L, 2L), sentRequests.map { it.id })
    }

    @Test
    fun connectionLossClearsSubscriptionsAndNextReadyRewatches() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        controller.watch(setOf(Stream.STREAM_USAGE))
        advanceUntilIdle()
        assertEquals(1, transport.sent.size)
        transport.sent.clear()

        transport.setState(ConnectionState.Reconnecting(attempt = 1, reason = "Connection lost"))
        advanceUntilIdle()
        assertEquals(
            ConnectionState.Reconnecting(attempt = 1, reason = "Connection lost"),
            controller.state.value.connection,
        )
        assertTrue(transport.sent.isEmpty())

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(1, sentRequests.size)
        assertEquals(Stream.STREAM_USAGE, sentRequests.single().watch.stream)
    }

    @Test
    fun watchSanitizesUnspecifiedAndUnrecognizedStreams() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.watch(
            setOf(
                Stream.STREAM_UNSPECIFIED,
                Stream.UNRECOGNIZED,
                Stream.STREAM_SYSTEM,
            ),
        )
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(1, sentRequests.size)
        assertEquals(Stream.STREAM_SYSTEM, sentRequests.single().watch.stream)
    }

    @Test
    fun watchSendFailureDoesNotMarkSubscribedAndRetries() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        transport.sendResult = { false }
        controller.watch(setOf(Stream.STREAM_USAGE))
        advanceUntilIdle()
        assertTrue(transport.sent.isEmpty())

        transport.sendResult = { true }
        controller.watch(setOf(Stream.STREAM_USAGE))
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(1, sentRequests.size)
        assertEquals(Stream.STREAM_USAGE, sentRequests.single().watch.stream)
        // The failed attempt consumed id 1; the retry gets the next id.
        assertEquals(2L, sentRequests.single().id)
    }

    @Test
    fun watchCalledBeforeReadyCollectorRunsResubscribesOnce() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        // Transport state is Ready synchronously, but the state collector has
        // not processed the transition yet.
        transport.setState(ConnectionState.Ready())
        controller.watch(setOf(Stream.STREAM_USAGE, Stream.STREAM_SYSTEM))
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(
            listOf(Stream.STREAM_USAGE, Stream.STREAM_SYSTEM),
            sentRequests.map { it.watch.stream },
        )
        assertEquals(listOf(1L, 2L), sentRequests.map { it.id })
    }

    @Test
    fun stateChangedEventsAreIgnored() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        controller.watch(setOf(Stream.STREAM_USAGE))
        advanceUntilIdle()

        transport.emit(ConnectionEvent.StateChanged(ConnectionState.Ready()))
        advanceUntilIdle()

        assertEquals(ConnectionState.Disconnected, controller.state.value.connection)
        assertTrue(transport.sent.isEmpty())
    }

    // ---- Server events and RPCs ----

    @Test
    fun serverEventsUpdateUsageSystemAndMacros() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        val usage = UsageSnapshot.newBuilder().setFetchedAtMs(111L).build()
        val system = SystemSnapshot.newBuilder().setHostname("Desk").setCpuUsagePercent(12.5).build()
        val macros = MacroList.newBuilder()
            .addMacros(Macro.newBuilder().setId("open_terminal").setLabel("Open Terminal").build())
            .build()

        emitEvent(transport, Event.newBuilder().setUsage(usage).build())
        emitEvent(transport, Event.newBuilder().setSystem(system).build())
        emitEvent(transport, Event.newBuilder().setMacroList(macros).build())
        advanceUntilIdle()

        assertEquals(usage, controller.state.value.usage)
        assertEquals(system, controller.state.value.system)
        assertEquals(macros, controller.state.value.macros)

        // A newer snapshot replaces the older one.
        val newerUsage = usage.toBuilder().setFetchedAtMs(222L).build()
        emitEvent(transport, Event.newBuilder().setUsage(newerUsage).build())
        advanceUntilIdle()
        assertEquals(newerUsage, controller.state.value.usage)

        // Unknown/empty envelopes are ignored without touching state.
        emitEnvelope(transport, Envelope.newBuilder().setProtocolVersion(1).build())
        advanceUntilIdle()
        assertEquals(newerUsage, controller.state.value.usage)
        assertEquals(system, controller.state.value.system)
        assertEquals(macros, controller.state.value.macros)
    }

    @Test
    fun runMacroErrorEmitsNoticeWithMessageOrCodeFallback() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.runMacro("open_terminal", confirmAcknowledged = true)
        advanceUntilIdle()
        val first = requests(transport).single()
        assertEquals("open_terminal", first.runMacro.macroId)
        assertTrue(first.runMacro.confirmAcknowledged)

        emitEnvelope(
            transport,
            responseEnvelope(
                id = first.id,
                ok = false,
                errorCode = "CONFIRM_REQUIRED",
                errorMessage = "Macro needs confirmation.",
            ),
        )
        advanceUntilIdle()
        assertEquals(listOf("Could not run macro: Macro needs confirmation."), notices)

        controller.runMacro("busy_macro", confirmAcknowledged = false)
        advanceUntilIdle()
        val second = requests(transport).last()
        assertFalse(second.runMacro.confirmAcknowledged)
        assertEquals("busy_macro", second.runMacro.macroId)

        emitEnvelope(
            transport,
            responseEnvelope(
                id = second.id,
                ok = false,
                errorCode = "BUSY",
                errorMessage = "",
            ),
        )
        advanceUntilIdle()
        assertEquals(
            listOf(
                "Could not run macro: Macro needs confirmation.",
                "Could not run macro: BUSY",
            ),
            notices,
        )
    }

    @Test
    fun refreshUsageSendsProviderIdAndErrorsBecomeNotices() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.refreshUsage()
        controller.refreshUsage("claude")
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(2, sentRequests.size)
        assertEquals("", sentRequests[0].refreshUsage.providerId)
        assertEquals("claude", sentRequests[1].refreshUsage.providerId)
        assertEquals(listOf(1L, 2L), sentRequests.map { it.id })

        val errorEnvelope = responseEnvelope(
            id = sentRequests[0].id,
            ok = false,
            errorCode = "RATE_LIMITED",
            errorMessage = "Refresh rate limited; try again in 42s.",
        )
        emitEnvelope(transport, errorEnvelope)
        advanceUntilIdle()
        assertEquals(listOf("Checked recently. Try again in 42s."), notices)

        // Duplicate and unknown response ids are ignored.
        emitEnvelope(transport, errorEnvelope)
        emitEnvelope(
            transport,
            responseEnvelope(id = 999L, ok = false, errorCode = "NOT_FOUND", errorMessage = "nope"),
        )
        advanceUntilIdle()
        assertEquals(1, notices.size)

        // Successful ack clears the pending entry; a later duplicate error is ignored.
        emitEnvelope(
            transport,
            responseEnvelope(id = sentRequests[1].id, ok = true) { builder ->
                builder.setAck(com.rijhan.deck.proto.Ack.getDefaultInstance())
            },
        )
        advanceUntilIdle()
        emitEnvelope(
            transport,
            responseEnvelope(
                id = sentRequests[1].id,
                ok = false,
                errorCode = "INTERNAL",
                errorMessage = "late",
            ),
        )
        advanceUntilIdle()
        assertEquals(1, notices.size)
    }

    @Test
    fun refreshUsageLocksTheTargetForThirtySecondsAfterTap() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 1_000L })
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.refreshUsage("claude")
        controller.refreshUsage()
        advanceUntilIdle()

        assertEquals(
            mapOf("claude" to 31_000L, USAGE_ALL_LOCK_KEY to 31_000L),
            controller.state.value.usageRefreshLocks,
        )
    }

    @Test
    fun rateLimitedRefreshLocksUntilTheHostWaitAndSaysSo() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 1_000L })
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.refreshUsage("claude")
        advanceUntilIdle()
        val sent = requests(transport).single()
        emitEnvelope(
            transport,
            responseEnvelope(
                id = sent.id,
                ok = false,
                errorCode = "RATE_LIMITED",
                errorMessage = "Refresh rate limited; try again in 42s.",
            ),
        )
        advanceUntilIdle()

        assertEquals(listOf("Checked recently. Try again in 42s."), notices)
        assertEquals(43_000L, controller.state.value.usageRefreshLocks["claude"])
    }

    @Test
    fun rateLimitedRefreshWithoutAWaitFallsBackToSixtySeconds() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 1_000L })
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.refreshUsage("opencode")
        advanceUntilIdle()
        val sent = requests(transport).single()
        emitEnvelope(
            transport,
            responseEnvelope(
                id = sent.id,
                ok = false,
                errorCode = "RATE_LIMITED",
                errorMessage = "Refresh is cooling down.",
            ),
        )
        advanceUntilIdle()

        assertEquals(listOf("Checked recently. Try again in 60s."), notices)
        assertEquals(61_000L, controller.state.value.usageRefreshLocks["opencode"])
    }

    @Test
    fun refreshAllAsksOnlyTheListedProvidersAndLocksTheAllButton() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 1_000L })
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.refreshUsageProviders(listOf("claude", "antigravity"))
        controller.refreshUsageProviders(emptyList())
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(
            listOf("claude", "antigravity"),
            sentRequests.map { it.refreshUsage.providerId },
        )
        assertEquals(
            mapOf(USAGE_ALL_LOCK_KEY to 31_000L),
            controller.state.value.usageRefreshLocks,
        )
    }

    @Test
    fun refreshAllWhileDisconnectedEmitsOneNotice() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()

        controller.refreshUsageProviders(listOf("claude", "opencode"))
        advanceUntilIdle()

        assertEquals(listOf("Not connected to the PC."), notices)
        assertTrue(transport.sent.isEmpty())
        assertEquals(emptyMap<String, Long>(), controller.state.value.usageRefreshLocks)
    }

    @Test
    fun successfulPongUpdatesRttAndClampsAtZero() = runTest {
        var now = 1_000L
        val transport = FakeTransport()
        val controller = newController(transport, now = { now })
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.ping()
        advanceUntilIdle()
        val firstPing = requests(transport).single()
        assertTrue(firstPing.hasPing())
        assertEquals(1_000L, firstPing.ping.clientTimeMs)
        assertEquals(1L, firstPing.id)

        now = 1_042L
        emitEnvelope(
            transport,
            responseEnvelope(id = firstPing.id, ok = true) { builder ->
                builder.setPong(
                    com.rijhan.deck.proto.Pong.newBuilder()
                        .setClientTimeMs(1_000L)
                        .setServerTimeMs(1_030L)
                        .build(),
                )
            },
        )
        advanceUntilIdle()
        assertEquals(42L, controller.state.value.rttMs)
        assertTrue(controller.state.value.connection is ConnectionState.Ready)

        now = 2_000L
        controller.ping()
        advanceUntilIdle()
        val secondPing = requests(transport).last()
        assertEquals(2L, secondPing.id)
        now = 1_900L
        emitEnvelope(
            transport,
            responseEnvelope(id = secondPing.id, ok = true) { builder ->
                builder.setPong(
                    com.rijhan.deck.proto.Pong.newBuilder()
                        .setClientTimeMs(2_000L)
                        .setServerTimeMs(1_890L)
                        .build(),
                )
            },
        )
        advanceUntilIdle()
        assertEquals(0L, controller.state.value.rttMs)
    }

    @Test
    fun authenticatedEventUpdatesHostAndSendsPing() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 5_000L })
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        transport.emit(ConnectionEvent.Authenticated(host()))
        advanceUntilIdle()

        assertEquals(host(), controller.state.value.pairedHost)
        val sentRequests = requests(transport)
        assertEquals(1, sentRequests.size)
        assertTrue(sentRequests.single().hasPing())
        assertEquals(5_000L, sentRequests.single().ping.clientTimeMs)
        assertEquals(1L, sentRequests.single().id)
    }

    @Test
    fun sendInputNoOpsUntilReadyThenSendsInputEnvelope() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        val input = InputEvent.newBuilder()
            .setPointerMove(PointerMove.newBuilder().setDx(10).setDy(-5).build())
            .build()

        controller.sendInput(input)
        advanceUntilIdle()
        assertTrue(transport.sent.isEmpty())

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        controller.sendInput(input)
        advanceUntilIdle()

        val envelope = transport.sent.single()
        assertEquals(1, envelope.protocolVersion)
        assertTrue(envelope.hasInput())
        assertEquals(input, envelope.input)
        assertFalse(envelope.hasRequest())
    }

    @Test
    fun requestIdsIncrementAcrossRequestKinds() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.watch(setOf(Stream.STREAM_USAGE))
        controller.refreshUsage()
        controller.runMacro("m1", confirmAcknowledged = false)
        controller.runMacro("m2", confirmAcknowledged = true)
        controller.ping()
        controller.watch(setOf(Stream.STREAM_USAGE, Stream.STREAM_MACROS))
        advanceUntilIdle()

        val sentRequests = requests(transport)
        assertEquals(listOf(1L, 2L, 3L, 4L, 5L, 6L), sentRequests.map { it.id })
        assertEquals(Stream.STREAM_USAGE, sentRequests[0].watch.stream)
        assertTrue(sentRequests[1].hasRefreshUsage())
        assertEquals("m1", sentRequests[2].runMacro.macroId)
        assertFalse(sentRequests[2].runMacro.confirmAcknowledged)
        assertEquals("m2", sentRequests[3].runMacro.macroId)
        assertTrue(sentRequests[3].runMacro.confirmAcknowledged)
        assertTrue(sentRequests[4].hasPing())
        assertEquals(Stream.STREAM_MACROS, sentRequests[5].watch.stream)
        assertTrue(transport.sent.all { it.protocolVersion == 1 })
    }

    @Test
    fun rpcHelpersEmitNotConnectedNoticeWhenNotReadyOrSendFails() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()

        controller.refreshUsage()
        controller.runMacro("m1", confirmAcknowledged = false)
        controller.ping()
        controller.sendInput(InputEvent.getDefaultInstance())
        advanceUntilIdle()

        assertEquals(
            listOf(
                "Not connected to the PC.",
                "Not connected to the PC.",
                "Not connected to the PC.",
            ),
            notices,
        )
        assertTrue(transport.sent.isEmpty())

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        transport.sendResult = { false }
        controller.refreshUsage()
        controller.runMacro("m1", confirmAcknowledged = false)
        advanceUntilIdle()
        assertEquals(5, notices.size)
        assertTrue(notices.all { it == "Not connected to the PC." })
        assertTrue(transport.sent.isEmpty())

        // Failed sends leave no pending entries behind.
        transport.sendResult = { true }
        controller.refreshUsage()
        advanceUntilIdle()
        val successful = requests(transport).single()
        emitEnvelope(
            transport,
            responseEnvelope(
                id = 1L,
                ok = false,
                errorCode = "INTERNAL",
                errorMessage = "stale",
            ),
        )
        emitEnvelope(
            transport,
            responseEnvelope(
                id = 2L,
                ok = false,
                errorCode = "INTERNAL",
                errorMessage = "stale",
            ),
        )
        advanceUntilIdle()
        assertEquals(5, notices.size)

        emitEnvelope(
            transport,
            responseEnvelope(
                id = successful.id,
                ok = false,
                errorCode = "NOT_FOUND",
                errorMessage = "Unknown provider.",
            ),
        )
        advanceUntilIdle()
        assertEquals(6, notices.size)
        assertEquals("Refresh failed: Unknown provider.", notices.last())
    }

    @Test
    fun pingEmitsNotConnectedNoticeWhenNotReadyOrSendFailsWithoutPendingEntry() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 1_000L })
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()

        controller.ping()
        advanceUntilIdle()
        assertEquals(listOf("Not connected to the PC."), notices)
        assertTrue(transport.sent.isEmpty())

        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        transport.sendResult = { false }
        controller.ping()
        advanceUntilIdle()
        assertEquals(
            listOf("Not connected to the PC.", "Not connected to the PC."),
            notices,
        )
        assertTrue(transport.sent.isEmpty())

        // The failed attempt consumed id 1 without creating a pending entry;
        // a late response for it is ignored.
        transport.sendResult = { true }
        emitEnvelope(
            transport,
            responseEnvelope(
                id = 1L,
                ok = false,
                errorCode = "INTERNAL",
                errorMessage = "stale",
            ),
        )
        advanceUntilIdle()
        assertEquals(2, notices.size)

        // A successfully sent ping uses the next id and its error response
        // becomes a ping-specific notice.
        controller.ping()
        advanceUntilIdle()
        val sentRequest = requests(transport).single()
        assertEquals(2L, sentRequest.id)
        assertTrue(sentRequest.hasPing())
        assertEquals(1_000L, sentRequest.ping.clientTimeMs)

        emitEnvelope(
            transport,
            responseEnvelope(
                id = sentRequest.id,
                ok = false,
                errorCode = "BUSY",
                errorMessage = "",
            ),
        )
        advanceUntilIdle()
        assertEquals(3, notices.size)
        assertEquals("Ping failed: BUSY", notices.last())
    }

    // ---- Unpair ----

    @Test
    fun unpairStopsTransportClearsStoreResetsStateAndSendsNothingLater() = runTest {
        val transport = FakeTransport()
        val store = FakeStore(initial = host())
        val controller = newController(transport, store)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        controller.watch(setOf(Stream.STREAM_USAGE))
        advanceUntilIdle()

        emitEvent(
            transport,
            Event.newBuilder()
                .setUsage(UsageSnapshot.newBuilder().setFetchedAtMs(1L).build())
                .build(),
        )
        emitEnvelope(
            transport,
            responseEnvelope(id = 1L, ok = true) { builder ->
                builder.setAck(com.rijhan.deck.proto.Ack.getDefaultInstance())
            },
        )
        advanceUntilIdle()
        assertNotNull(controller.state.value.usage)
        transport.sent.clear()

        controller.unpair()
        advanceUntilIdle()

        assertEquals(1, transport.stops)
        assertEquals(1, store.clears)
        assertEquals(DeckState(), controller.state.value)

        controller.watch(setOf(Stream.STREAM_SYSTEM))
        controller.sendInput(
            InputEvent.newBuilder()
                .setPointerMove(PointerMove.newBuilder().setDx(1).setDy(1).build())
                .build(),
        )
        controller.ping()
        controller.runMacro("m1", confirmAcknowledged = true)
        advanceUntilIdle()
        assertTrue(transport.sent.isEmpty())
        assertEquals(DeckState(), controller.state.value)
    }

    // ---- Media ----

    private fun mediaSnapshot(
        title: String,
        activeId: String = "p1",
        artworkId: String = "",
        playerCount: Int = 2,
    ): MediaSnapshot {
        val builder = MediaSnapshot.newBuilder()
            .setAvailable(true)
            .setTitle(title)
            .setActivePlayerId(activeId)
            .setArtworkId(artworkId)
            .setState(PlaybackState.PLAYBACK_STATE_PLAYING)
        repeat(playerCount) { index ->
            builder.addPlayers(
                MediaPlayer.newBuilder()
                    .setId("p${index + 1}")
                    .setName("Player ${index + 1}")
                    .setState(PlaybackState.PLAYBACK_STATE_PLAYING)
                    .build(),
            )
        }
        return builder.build()
    }

    private fun mediaEvent(media: MediaSnapshot): Event = Event.newBuilder().setMedia(media).build()

    private fun mediaRequests(transport: FakeTransport): List<Request> =
        requests(transport).filter { it.hasMediaControl() || it.hasGetMediaArtwork() }

    private fun artworkRequests(transport: FakeTransport): List<Request> =
        requests(transport).filter { it.hasGetMediaArtwork() }

    private fun artworkResponse(id: Long, artworkId: String, bytes: ByteArray): Envelope =
        responseEnvelope(id = id, ok = true) { response ->
            response.setMediaArtwork(
                MediaArtwork.newBuilder()
                    .setArtworkId(artworkId)
                    .setMimeType("image/png")
                    .setData(ByteString.copyFrom(bytes))
                    .build(),
            )
        }

    /** Starts a fetch, answers it with [bytes] and returns what the controller gave back. */
    private suspend fun TestScope.serveArtwork(
        controller: DeckController,
        transport: FakeTransport,
        artworkId: String,
        bytes: ByteArray,
    ): ByteArray? {
        val result = async { controller.mediaArtwork(artworkId) }
        runCurrent()
        val request = artworkRequests(transport).last { it.getMediaArtwork.artworkId == artworkId }
        emitEnvelope(transport, artworkResponse(request.id, artworkId, bytes))
        advanceUntilIdle()
        return result.await()
    }

    @Test
    fun mediaEventsReplaceTheSnapshotAndRecordTheReceiveTime() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport, now = { 5_000L })
        controller.start()
        advanceUntilIdle()

        emitEvent(transport, mediaEvent(mediaSnapshot(title = "First")))
        advanceUntilIdle()
        emitEvent(transport, mediaEvent(mediaSnapshot(title = "Second")))
        advanceUntilIdle()

        assertEquals("Second", controller.state.value.media?.title)
        assertEquals(5_000L, controller.state.value.mediaReceivedAtMs)
    }

    @Test
    fun mediaControlsFillTheActivePlayerButKeepAnExplicitOne() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        emitEvent(transport, mediaEvent(mediaSnapshot(title = "Song", activeId = "p2")))
        advanceUntilIdle()

        controller.mediaControl(MediaControlRequest.newBuilder().setAction(MediaAction.MEDIA_ACTION_PLAY).build())
        controller.mediaControl(
            MediaControlRequest.newBuilder()
                .setAction(MediaAction.MEDIA_ACTION_SELECT_PLAYER)
                .setPlayerId("p1")
                .build(),
        )
        advanceUntilIdle()

        val sent = requests(transport).filter { it.hasMediaControl() }.map { it.mediaControl }
        assertEquals(listOf("p2", "p1"), sent.map { it.playerId })
        assertEquals(MediaAction.MEDIA_ACTION_PLAY, sent[0].action)
        assertEquals(MediaAction.MEDIA_ACTION_SELECT_PLAYER, sent[1].action)
    }

    @Test
    fun mediaPermissionDeniedShowsTheRePairNotice() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.mediaControl(MediaControlRequest.newBuilder().setAction(MediaAction.MEDIA_ACTION_PAUSE).build())
        advanceUntilIdle()
        val request = requests(transport).single { it.hasMediaControl() }
        emitEnvelope(
            transport,
            responseEnvelope(id = request.id, ok = false, errorCode = "PERMISSION_DENIED", errorMessage = "Permission denied"),
        )
        advanceUntilIdle()

        assertEquals(
            listOf("This phone is not allowed to control media. Re-pair it from the PC if you need that."),
            notices,
        )
    }

    @Test
    fun otherMediaErrorsShowTheHostMessage() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        controller.mediaControl(MediaControlRequest.newBuilder().setAction(MediaAction.MEDIA_ACTION_NEXT).build())
        advanceUntilIdle()
        val request = requests(transport).single { it.hasMediaControl() }
        emitEnvelope(
            transport,
            responseEnvelope(
                id = request.id,
                ok = false,
                errorCode = "RATE_LIMITED",
                errorMessage = "Too many media controls. Slow down.",
            ),
        )
        advanceUntilIdle()

        assertEquals(listOf("Media control failed: Too many media controls. Slow down."), notices)
    }

    @Test
    fun mediaControlWhileDisconnectedSendsNothingAndSaysSo() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        val notices = subscribeNotices(controller)
        runCurrent()

        controller.mediaControl(MediaControlRequest.newBuilder().setAction(MediaAction.MEDIA_ACTION_PLAY).build())
        advanceUntilIdle()

        assertTrue(mediaRequests(transport).isEmpty())
        assertEquals(listOf("Not connected to the PC."), notices)
    }

    @Test
    fun artworkIsFetchedOnceThenServedFromTheCache() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        val bytes = byteArrayOf(1, 2, 3)

        assertArrayEquals(bytes, serveArtwork(controller, transport, "abc", bytes))
        assertArrayEquals(bytes, controller.mediaArtwork("abc"))

        assertEquals(1, artworkRequests(transport).size)
    }

    @Test
    fun failedArtworkIsNullAndAskedAgainNextTime() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        val failing = async { controller.mediaArtwork("gone") }
        runCurrent()
        val request = artworkRequests(transport).single()
        emitEnvelope(
            transport,
            responseEnvelope(id = request.id, ok = false, errorCode = "NOT_FOUND", errorMessage = "Artwork not found."),
        )
        advanceUntilIdle()
        assertNull(failing.await())

        val retrying = async { controller.mediaArtwork("gone") }
        runCurrent()
        assertEquals(2, artworkRequests(transport).size)
        val retry = artworkRequests(transport).last()
        emitEnvelope(
            transport,
            responseEnvelope(id = retry.id, ok = false, errorCode = "NOT_FOUND", errorMessage = "Artwork not found."),
        )
        advanceUntilIdle()
        assertNull(retrying.await())
    }

    @Test
    fun artworkCacheKeepsTheLastEightAndEvictsTheOldest() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()
        val ids = ('a'..'i').map { it.toString() }
        for (id in ids) {
            serveArtwork(controller, transport, id, byteArrayOf(id.first().code.toByte()))
        }
        assertEquals(9, artworkRequests(transport).size)

        // The newest id is still cached, so it is a hit.
        assertArrayEquals(byteArrayOf('i'.code.toByte()), controller.mediaArtwork("i"))
        assertEquals(9, artworkRequests(transport).size)

        // The oldest id was evicted, so it is asked for again.
        serveArtwork(controller, transport, "a", byteArrayOf('a'.code.toByte()))
        assertEquals(10, artworkRequests(transport).size)
    }

    @Test
    fun artworkTimesOutAfterTenSecondsAndNextCallAsksAgain() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        val slow = async { controller.mediaArtwork("slow") }
        runCurrent()
        advanceTimeBy(10_001L)
        runCurrent()
        assertNull(slow.await())

        val retry = async { controller.mediaArtwork("slow") }
        runCurrent()
        assertEquals(2, artworkRequests(transport).size)
        advanceTimeBy(10_001L)
        runCurrent()
        assertNull(retry.await())
    }

    @Test
    fun disconnectingReleasesWaitingArtworkWithNull() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()
        transport.setState(ConnectionState.Ready())
        advanceUntilIdle()

        val waiting = async { controller.mediaArtwork("abc") }
        runCurrent()
        transport.setState(ConnectionState.Disconnected)
        advanceUntilIdle()

        assertNull(waiting.await())
    }

    @Test
    fun artworkWhileDisconnectedIsNullWithoutARequest() = runTest {
        val transport = FakeTransport()
        val controller = newController(transport)
        controller.start()
        advanceUntilIdle()

        assertNull(controller.mediaArtwork("abc"))
        assertTrue(artworkRequests(transport).isEmpty())
    }
}
