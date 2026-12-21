package com.rijhan.deck.core.control

import com.rijhan.deck.core.net.AddressHealing
import com.rijhan.deck.core.net.ConnectionEvent
import com.rijhan.deck.core.net.ConnectionState
import com.rijhan.deck.core.net.HostLocator
import com.rijhan.deck.core.net.PairedHost
import com.rijhan.deck.core.net.PairingPayload
import com.rijhan.deck.core.net.WakeTarget
import com.rijhan.deck.core.net.parseWakeTargets
import com.rijhan.deck.core.net.sendWake
import com.rijhan.deck.core.net.systemPowerRequest
import com.rijhan.deck.core.pages.HostLayoutCache
import com.rijhan.deck.core.storage.PairedHostNames
import com.rijhan.deck.core.storage.PairedHostStore
import com.rijhan.deck.proto.Envelope
import com.rijhan.deck.proto.GetMacroIconRequest
import com.rijhan.deck.proto.GetMediaArtworkRequest
import com.rijhan.deck.proto.HostConfig
import com.rijhan.deck.proto.InputEvent
import com.rijhan.deck.proto.MediaControlRequest
import com.rijhan.deck.proto.PingRequest
import com.rijhan.deck.proto.PowerAction
import com.rijhan.deck.proto.RefreshUsageRequest
import com.rijhan.deck.proto.Request
import com.rijhan.deck.proto.Response
import com.rijhan.deck.proto.RunMacroRequest
import com.rijhan.deck.proto.Stream
import com.rijhan.deck.proto.UnwatchRequest
import com.rijhan.deck.proto.WatchRequest
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Application-wide connection state machine.
 *
 * All mutable bookkeeping (state snapshot, desired/subscribed stream sets,
 * pending request table, request id counter) is guarded by one reentrant lock.
 * Calls into [DeckTransport] are made while holding that lock so that stream
 * diffs and the Ready resubscription cannot interleave and duplicate a Watch
 * or lose an Unwatch. The transport itself never calls back into the
 * controller synchronously; it publishes states/events through its flows,
 * which are collected on [scope].
 *
 * The PC's page layout is watched on every Ready session, whatever page is open.
 *
 * Pure JVM: no Android imports. Tests inject a fake transport/store, a test
 * dispatcher scope, and a deterministic clock.
 */
class DeckController(
    private val transport: DeckTransport,
    private val store: PairedHostStore,
    private val locator: HostLocator,
    private val scope: CoroutineScope,
    private val deviceName: String = "Android phone",
    private val nowMs: () -> Long = System::currentTimeMillis,
    private val layoutCache: HostLayoutCache = HostLayoutCache.None,
    private val wakeSender: (List<WakeTarget>) -> Unit = { targets -> sendWake(targets) },
) {
    private enum class PendingKind { REFRESH_USAGE, RUN_MACRO, PING, MEDIA_CONTROL, MEDIA_ARTWORK, MACRO_ICON, SYSTEM_POWER }

    private data class PendingRequest(
        val kind: PendingKind,
        val clientTimeMs: Long = 0L,
        /** Refresh lock target for REFRESH_USAGE requests. */
        val lockKey: String = "",
        /** Artwork id or macro id, and the waiter, for MEDIA_ARTWORK and MACRO_ICON requests. */
        val cacheKey: String = "",
        val artwork: CompletableDeferred<ByteArray?>? = null,
        /** The action sent, so a failure notice names it. */
        val powerAction: PowerAction = PowerAction.POWER_ACTION_UNSPECIFIED,
    )

    private val lock = Any()

    private val _state = MutableStateFlow(DeckState())
    val state: StateFlow<DeckState> = _state.asStateFlow()

    private val _hostLoaded = MutableStateFlow(false)
    /** True once the stored paired host has been read (or found absent) at startup. */
    val hostLoaded: StateFlow<Boolean> = _hostLoaded.asStateFlow()

    private val _notices = MutableSharedFlow<Notice>(extraBufferCapacity = 16)
    val notices: SharedFlow<Notice> = _notices.asSharedFlow()

    private val nextRequestId = AtomicLong(0L)
    private val pending = mutableMapOf<Long, PendingRequest>()

    /** Artwork bytes by id, least recently used first. Ids are content hashes, so entries never go stale. */
    private val artworkCache = LinkedHashMap<String, ByteArray>(MEDIA_ARTWORK_CACHE_SIZE * 2, 0.75f, true)

    /** Artwork requests on the wire, so concurrent callers for one id share one request. */
    private val inFlightArtwork = mutableMapOf<String, CompletableDeferred<ByteArray?>>()

    /** Site icon requests on the wire, one per macro id. Icons are cached by the page, not here. */
    private val inFlightIcons = mutableMapOf<String, CompletableDeferred<ByteArray?>>()

    private var started = false
    private var discoveryTimer: Job? = null
    private var discoveryJob: Job? = null
    private var desiredStreams: Set<Stream> = emptySet()
    private var subscribedStreams: Set<Stream> = emptySet()

    /** Fires once per Ready session; if no layout arrived by then, the phone shows the defaults. */
    private var configFallbackJob: Job? = null

    // True once the current Ready session's subscription bookkeeping has been
    // established. Prevents watch() and the state collector from both sending
    // a full Watch pass for the same Ready transition.
    private var readyHandled = false

    /** Starts collecting transport state/events and loads any stored host. Idempotent. */
    fun start() {
        synchronized(lock) {
            if (started) return
            started = true
        }
        scope.launch {
            transport.state.collect { connection -> onConnectionState(connection) }
        }
        scope.launch {
            transport.events.collect { event -> onEvent(event) }
        }
        scope.launch {
            loadStoredHost()
        }
    }

    fun pair(payload: PairingPayload) {
        synchronized(lock) {
            _state.update { it.copy(pairingError = null) }
        }
        transport.startPairing(payload, deviceName)
    }

    fun cancelPairing() {
        transport.stop()
        synchronized(lock) {
            subscribedStreams = emptySet()
            readyHandled = false
            clearPendingLocked()
            _state.update {
                it.copy(
                    connection = ConnectionState.Disconnected,
                    pairingError = null,
                )
            }
        }
    }

    fun unpair() {
        synchronized(lock) { artworkCache.clear() }
        transport.stop()
        synchronized(lock) { stopDiscoveryLocked() }
        scope.launch {
            try {
                store.clear()
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // Storage cleanup is best effort; local state is still reset.
            }
        }
        synchronized(lock) {
            desiredStreams = emptySet()
            subscribedStreams = emptySet()
            readyHandled = false
            clearPendingLocked()
            _state.value = DeckState(connection = ConnectionState.Disconnected)
        }
    }

    fun watch(streams: Set<Stream>) {
        val sanitized = streams.filterTo(LinkedHashSet()) { stream ->
            stream != Stream.STREAM_UNSPECIFIED && stream != Stream.UNRECOGNIZED
        }
        synchronized(lock) {
            desiredStreams = sanitized
            if (!isTransportReady()) return
            if (!readyHandled) {
                // Ready was observed by the transport but the state collector
                // has not run yet; establish the session exactly once here.
                resubscribeOnReadyLocked()
                return
            }
            val toUnwatch = (subscribedStreams - effectiveStreams()).sortedBy { it.number }
            for (stream in toUnwatch) {
                if (sendWatchLocked(stream, watch = false)) {
                    subscribedStreams = subscribedStreams - stream
                }
            }
            val toWatch = (effectiveStreams() - subscribedStreams).sortedBy { it.number }
            for (stream in toWatch) {
                if (sendWatchLocked(stream, watch = true)) {
                    subscribedStreams = subscribedStreams + stream
                }
            }
        }
    }

    /** Refreshes one provider and locks it for the manual cooldown. */
    fun refreshUsage(providerId: String) {
        synchronized(lock) {
            sendRefreshUsageLocked(providerId = providerId)
        }
    }

    /**
     * Refreshes the given providers, one request each, and locks each of them. Pull to refresh on
     * the Usage page passes only the providers that are not in the not-available state.
     */
    fun refreshUsageProviders(providerIds: List<String>) {
        synchronized(lock) {
            if (providerIds.isEmpty()) return
            if (!isTransportReady()) {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
                return
            }
            for (providerId in providerIds) {
                sendRefreshUsageLocked(providerId = providerId)
            }
        }
    }

    /**
     * Sends Watch again for the streams this phone already watches. The PC answers with its
     * current state, which is how a pull to refresh gets fresh data for System, Macros and Media.
     */
    fun refreshStreams(streams: Set<Stream>) {
        synchronized(lock) {
            if (!isTransportReady()) return
            for (stream in streams.sortedBy { it.number }) {
                if (stream in subscribedStreams) sendWatchLocked(stream, watch = true)
            }
        }
    }

    private fun sendRefreshUsageLocked(providerId: String) {
        if (!isTransportReady()) {
            _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
            return
        }
        val id = nextRequestId.incrementAndGet()
        val request = Request.newBuilder()
            .setId(id)
            .setRefreshUsage(
                RefreshUsageRequest.newBuilder()
                    .setProviderId(providerId)
                    .build(),
            )
            .build()
        if (transport.send(requestEnvelope(request))) {
            pending[id] = PendingRequest(PendingKind.REFRESH_USAGE, lockKey = providerId)
            val lockedUntil = lockUntilAfterTap(nowMs())
            _state.update {
                it.copy(usageRefreshLocks = it.usageRefreshLocks + (providerId to lockedUntil))
            }
        } else {
            _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
        }
    }

    fun runMacro(macroId: String, confirmAcknowledged: Boolean) {
        synchronized(lock) {
            if (!isTransportReady()) {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
                return
            }
            val id = nextRequestId.incrementAndGet()
            val request = Request.newBuilder()
                .setId(id)
                .setRunMacro(
                    RunMacroRequest.newBuilder()
                        .setMacroId(macroId)
                        .setConfirmAcknowledged(confirmAcknowledged)
                        .build(),
                )
                .build()
            if (transport.send(requestEnvelope(request))) {
                pending[id] = PendingRequest(PendingKind.RUN_MACRO)
            } else {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
            }
        }
    }

    /**
     * Sends one media control. Fire-and-forget: success is visible in the next media snapshot.
     * A blank [MediaControlRequest.player_id] is filled with the active player from the latest
     * snapshot, so every control addresses the player the phone is showing.
     */
    fun mediaControl(request: MediaControlRequest) {
        synchronized(lock) {
            if (!isTransportReady()) {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
                return
            }
            val addressed = if (request.playerId.isEmpty()) {
                request.toBuilder().setPlayerId(_state.value.media?.activePlayerId.orEmpty()).build()
            } else {
                request
            }
            val id = nextRequestId.incrementAndGet()
            val envelope = Request.newBuilder()
                .setId(id)
                .setMediaControl(addressed)
                .build()
            if (transport.send(requestEnvelope(envelope))) {
                pending[id] = PendingRequest(PendingKind.MEDIA_CONTROL)
            } else {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
            }
        }
    }

    /**
     * Artwork bytes for [artworkId], from the cache when present. Returns null when the phone
     * is not connected, the host refuses or fails, or no answer arrives within
     * [MEDIA_ARTWORK_TIMEOUT_MS]. Failures are silent: the page shows its placeholder.
     */
    suspend fun mediaArtwork(artworkId: String): ByteArray? {
        if (artworkId.isEmpty()) return null
        val waiting: CompletableDeferred<ByteArray?> = synchronized(lock) {
            artworkCache[artworkId]?.let { return it }
            inFlightArtwork[artworkId]?.let { return@synchronized it }
            if (!isTransportReady()) return null
            val deferred = CompletableDeferred<ByteArray?>()
            val id = nextRequestId.incrementAndGet()
            val request = Request.newBuilder()
                .setId(id)
                .setGetMediaArtwork(GetMediaArtworkRequest.newBuilder().setArtworkId(artworkId).build())
                .build()
            if (!transport.send(requestEnvelope(request))) return null
            pending[id] = PendingRequest(
                kind = PendingKind.MEDIA_ARTWORK,
                cacheKey = artworkId,
                artwork = deferred,
            )
            inFlightArtwork[artworkId] = deferred
            deferred
        }
        return withTimeoutOrNull(MEDIA_ARTWORK_TIMEOUT_MS) { waiting.await() }
            ?: run {
                abandonRequest(inFlightArtwork, artworkId, waiting)
                null
            }
    }

    /**
     * The site icon bytes for [macroId] from the PC, or null when the PC is not connected, has no
     * icon, or does not answer within [MEDIA_ARTWORK_TIMEOUT_MS]. Failures are silent: the key shows its symbol.
     */
    suspend fun macroIcon(macroId: String): ByteArray? {
        if (macroId.isEmpty()) return null
        val waiting: CompletableDeferred<ByteArray?> = synchronized(lock) {
            inFlightIcons[macroId]?.let { return@synchronized it }
            if (!isTransportReady()) return null
            val deferred = CompletableDeferred<ByteArray?>()
            val id = nextRequestId.incrementAndGet()
            val request = Request.newBuilder()
                .setId(id)
                .setGetMacroIcon(GetMacroIconRequest.newBuilder().setMacroId(macroId).build())
                .build()
            if (!transport.send(requestEnvelope(request))) return null
            pending[id] = PendingRequest(kind = PendingKind.MACRO_ICON, cacheKey = macroId, artwork = deferred)
            inFlightIcons[macroId] = deferred
            deferred
        }
        return withTimeoutOrNull(MEDIA_ARTWORK_TIMEOUT_MS) { waiting.await() }
            ?: run {
                abandonRequest(inFlightIcons, macroId, waiting)
                null
            }
    }

    /**
     * Asks the PC to power off, sleep or restart. The PC enforces the power scope and reports a
     * short plain message on refusal; a failure shows that message in a notice. Success is silent.
     */
    fun sendSystemPower(action: PowerAction) {
        if (action == PowerAction.POWER_ACTION_UNSPECIFIED || action == PowerAction.UNRECOGNIZED) return
        synchronized(lock) {
            if (!isTransportReady()) {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
                return
            }
            val id = nextRequestId.incrementAndGet()
            val request = systemPowerRequest(id, action)
            if (transport.send(requestEnvelope(request))) {
                pending[id] = PendingRequest(PendingKind.SYSTEM_POWER, powerAction = action)
            } else {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
            }
        }
    }

    /**
     * Sends Wake-on-LAN packets to the stored wake targets of the paired host. Does nothing when
     * no targets are stored. Failures are swallowed; the PC cannot acknowledge a wake packet.
     */
    fun wakePairedHost() {
        val targets = synchronized(lock) { _state.value.pairedHost?.wakeTargets.orEmpty() }
        if (targets.isEmpty()) return
        wakeSender(targets)
    }

    fun sendInput(event: InputEvent) {
        synchronized(lock) {
            if (!isTransportReady()) return
            val envelope = Envelope.newBuilder()
                .setProtocolVersion(PROTOCOL_VERSION)
                .setInput(event)
                .build()
            transport.send(envelope)
        }
    }

    fun ping() {
        synchronized(lock) {
            if (!isTransportReady()) {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
                return
            }
            val id = nextRequestId.incrementAndGet()
            val clientTimeMs = nowMs()
            val request = Request.newBuilder()
                .setId(id)
                .setPing(PingRequest.newBuilder().setClientTimeMs(clientTimeMs).build())
                .build()
            if (transport.send(requestEnvelope(request))) {
                pending[id] = PendingRequest(PendingKind.PING, clientTimeMs)
            } else {
                _notices.tryEmit(Notice(NOT_CONNECTED_NOTICE, NoticeKind.ERROR))
            }
        }
    }

    // ---- Internal collectors ----

    private suspend fun loadStoredHost() {
        val stored = try {
            store.host.first()
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        }
        if (stored == null) {
            _hostLoaded.value = true
            return
        }
        val cached = try {
            layoutCache.load(stored.hostId)
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        }
        val shouldConnect = synchronized(lock) {
            if (_state.value.pairedHost == null) {
                _state.update {
                    it.copy(pairedHost = stored, pairingError = null, cachedHostConfig = cached)
                }
                true
            } else {
                false
            }
        }
        _hostLoaded.value = true
        if (shouldConnect) {
            transport.connect(stored)
        }
    }

    private fun onConnectionState(connection: ConnectionState) {
        synchronized(lock) {
            val previous = _state.value.connection
            _state.update { current ->
                var next = current.copy(connection = connection)
                if (connection is ConnectionState.Failed && current.pairedHost == null) {
                    next = next.copy(pairingError = connection.reason)
                }
                next
            }
            if (connection is ConnectionState.Ready) {
                if (!readyHandled) {
                    resubscribeOnReadyLocked()
                }
                startConfigFallbackLocked()
            } else {
                val wasReady = previous is ConnectionState.Ready
                subscribedStreams = emptySet()
                readyHandled = false
                clearPendingLocked()
                cancelConfigFallbackLocked()
                // The live layout belongs to the session. The cached copy takes over.
                _state.update { it.copy(hostConfig = null) }
                if (wasReady) {
                    _state.update { it.copy(rttMs = null) }
                }
            }
            updateDiscoveryLocked(connection)
        }
    }

    /**
     * Discovery runs only while the paired connection has been out of Ready for
     * [AddressHealing.DISCOVERY_DELAY_MS]. Ready stops it at once.
     */
    private fun updateDiscoveryLocked(connection: ConnectionState) {
        if (connection is ConnectionState.Ready || _state.value.pairedHost == null) {
            stopDiscoveryLocked()
            return
        }
        if (discoveryTimer != null || discoveryJob != null) return
        discoveryTimer = scope.launch {
            delay(AddressHealing.DISCOVERY_DELAY_MS)
            synchronized(lock) {
                discoveryTimer = null
                val stillNotReady = _state.value.connection !is ConnectionState.Ready
                if (stillNotReady && _state.value.pairedHost != null) {
                    startDiscoveryLocked()
                }
            }
        }
    }

    private fun startDiscoveryLocked() {
        val hostId = _state.value.pairedHost?.hostId ?: return
        _state.update { it.copy(discovering = true) }
        discoveryJob = scope.launch {
            val self = currentCoroutineContext()[Job]
            try {
                locator.candidates(hostId).collect { found -> onDiscovered(hostId, found) }
            } finally {
                synchronized(lock) {
                    if (discoveryJob === self) {
                        discoveryJob = null
                        _state.update { it.copy(discovering = false) }
                    }
                }
            }
        }
    }

    private fun stopDiscoveryLocked() {
        discoveryTimer?.cancel()
        discoveryTimer = null
        discoveryJob?.cancel()
        discoveryJob = null
        if (_state.value.discovering) {
            _state.update { it.copy(discovering = false) }
        }
    }

    /**
     * Merges discovered addresses in front of the saved ones, persists the result
     * when it changed, and retries the connection with the new list unless it is
     * already Ready.
     */
    private suspend fun onDiscovered(hostId: String, found: List<String>) {
        if (found.isEmpty()) return
        val healed = synchronized(lock) {
            val current = _state.value.pairedHost?.takeIf { it.hostId == hostId } ?: return
            val merged = AddressHealing.mergeAddresses(current.addresses, found)
            if (merged == current.addresses) return
            val updated = current.copy(addresses = merged)
            _state.update { it.copy(pairedHost = updated) }
            updated
        }
        try {
            store.save(healed)
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // The healed list still works for this session if persistence failed.
        }
        synchronized(lock) {
            if (_state.value.connection !is ConnectionState.Ready) {
                transport.connect(healed)
            }
        }
    }

    private suspend fun onEvent(event: ConnectionEvent) {
        when (event) {
            is ConnectionEvent.StateChanged -> {
                // Connection state is driven exclusively by transport.state.
            }

            is ConnectionEvent.Paired -> onPaired(event.host)
            is ConnectionEvent.Authenticated -> onAuthenticated(event.host, event.announcedHostName)
            is ConnectionEvent.EnvelopeReceived -> onEnvelope(event.envelope)
        }
    }

    private suspend fun onPaired(host: PairedHost) {
        try {
            store.save(host)
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // Keep the live pairing even if persistence failed.
        }
        synchronized(lock) {
            _state.update { it.copy(pairedHost = host, pairingError = null) }
        }
        transport.connect(host)
    }

    private suspend fun onAuthenticated(host: PairedHost, announcedHostName: String) {
        val currentHost = synchronized(lock) { _state.value.pairedHost }
        val preservedTargets = host.wakeTargets.ifEmpty {
            currentHost?.takeIf { it.hostId == host.hostId }?.wakeTargets.orEmpty()
        }
        val incoming = if (preservedTargets == host.wakeTargets) {
            host
        } else {
            host.copy(wakeTargets = preservedTargets)
        }
        val refreshed = PairedHostNames.refreshed(incoming, announcedHostName)
        val alreadyCurrent = currentHost != null && currentHost == refreshed
        if (!alreadyCurrent) {
            try {
                store.save(refreshed)
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // The live session keeps the new name even if persistence failed.
            }
        }
        synchronized(lock) {
            _state.update { it.copy(pairedHost = refreshed) }
        }
        ping()
    }

    private suspend fun onEnvelope(envelope: Envelope) {
        when {
            envelope.hasEvent() -> onServerEvent(envelope.event)
            envelope.hasResponse() -> onResponse(envelope.response)
            else -> {
                // Unknown or handshake envelopes are not controller concerns.
            }
        }
    }

    private suspend fun onServerEvent(event: com.rijhan.deck.proto.Event) {
        var updatedHost: PairedHost? = null
        synchronized(lock) {
            when {
                event.hasUsage() -> _state.update { it.copy(usage = event.usage) }
                event.hasSystem() -> {
                    val system = event.system
                    val parsed = parseWakeTargets(system.wakeTargetsList)
                    val host = _state.value.pairedHost
                    if (host != null && parsed.isNotEmpty() && parsed != host.wakeTargets) {
                        val updated = host.copy(wakeTargets = parsed)
                        _state.update { it.copy(system = system, pairedHost = updated) }
                        updatedHost = updated
                    } else {
                        _state.update { it.copy(system = system) }
                    }
                }
                event.hasMacroList() -> _state.update { it.copy(macros = event.macroList) }
                event.hasHostConfig() -> acceptHostConfigLocked(event.hostConfig)
                // Latest value wins. The receive time anchors the local position estimate.
                event.hasMedia() -> _state.update {
                    it.copy(media = event.media, mediaReceivedAtMs = nowMs())
                }
                else -> {
                    // Unknown event body; ignore rather than replacing state.
                }
            }
        }
        val host = updatedHost ?: return
        try {
            store.save(host)
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            // The targets still work for this session if persistence failed.
        }
    }

    /** Newer layouts replace older ones. The layout is kept on the phone for the next offline start. */
    private fun acceptHostConfigLocked(config: HostConfig) {
        val current = _state.value.hostConfig
        if (current != null && config.revision < current.revision) return
        _state.update { it.copy(hostConfig = config, cachedHostConfig = config) }
        cancelConfigFallbackLocked()
        val hostId = _state.value.pairedHost?.hostId ?: return
        scope.launch {
            try {
                layoutCache.save(hostId, config)
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
                // The cache is best effort. The live layout is already on screen.
            }
        }
    }

    private fun startConfigFallbackLocked() {
        if (configFallbackJob != null) return
        configFallbackJob = scope.launch {
            val self = currentCoroutineContext()[Job]
            delay(CONFIG_FALLBACK_MS)
            synchronized(lock) {
                if (configFallbackJob === self) configFallbackJob = null
                if (_state.value.connection is ConnectionState.Ready && _state.value.hostConfig == null) {
                    _state.update { it.copy(hostConfig = HostConfig.getDefaultInstance()) }
                }
            }
        }
    }

    private fun cancelConfigFallbackLocked() {
        configFallbackJob?.cancel()
        configFallbackJob = null
    }

    private fun onResponse(response: Response) {
        synchronized(lock) {
            val pendingRequest = pending.remove(response.id) ?: return
            if (pendingRequest.kind == PendingKind.MEDIA_ARTWORK || pendingRequest.kind == PendingKind.MACRO_ICON) {
                val bytes = when {
                    !response.ok -> null
                    pendingRequest.kind == PendingKind.MEDIA_ARTWORK && response.hasMediaArtwork() ->
                        response.mediaArtwork.data.toByteArray()
                    pendingRequest.kind == PendingKind.MACRO_ICON && response.hasMacroIcon() ->
                        response.macroIcon.data.toByteArray()
                    else -> null
                }?.takeIf { it.isNotEmpty() }
                completeArtworkLocked(pendingRequest, bytes)
                return
            }
            if (response.ok) {
                if (pendingRequest.kind == PendingKind.PING && response.hasPong()) {
                    val pong = response.pong
                    val echoedClientTime = if (pong.clientTimeMs != 0L) {
                        pong.clientTimeMs
                    } else {
                        pendingRequest.clientTimeMs
                    }
                    val rtt = (nowMs() - echoedClientTime).coerceAtLeast(0L)
                    _state.update { it.copy(rttMs = rtt) }
                }
                return
            }
            val error = response.error
            if (pendingRequest.kind == PendingKind.REFRESH_USAGE && error.code == RATE_LIMITED_CODE) {
                val seconds = (parseRetryAfterSeconds(error.message) ?: USAGE_DEFAULT_RETRY_AFTER_SECONDS)
                    .coerceAtLeast(1)
                val now = nowMs()
                _state.update { state ->
                    val current = state.usageRefreshLocks[pendingRequest.lockKey] ?: 0L
                    val lockedUntil = lockUntilAfterRateLimit(now, seconds, current)
                    state.copy(usageRefreshLocks = state.usageRefreshLocks + (pendingRequest.lockKey to lockedUntil))
                }
                _notices.tryEmit(Notice(rateLimitedNotice(seconds), NoticeKind.INFO))
                return
            }
            val message = error.message.ifBlank {
                if (pendingRequest.kind == PendingKind.SYSTEM_POWER) POWER_GENERIC_FAILURE else error.code
            }
            if (pendingRequest.kind == PendingKind.SYSTEM_POWER && error.code == PERMISSION_DENIED_CODE) {
                _notices.tryEmit(Notice(POWER_PERMISSION_NOTICE, NoticeKind.ERROR))
                return
            }
            val notice = when (pendingRequest.kind) {
                PendingKind.REFRESH_USAGE -> "Refresh failed: $message"
                PendingKind.RUN_MACRO -> "Could not run macro: $message"
                PendingKind.PING -> "Ping failed: $message"
                PendingKind.MEDIA_CONTROL -> if (error.code == PERMISSION_DENIED_CODE) {
                    MEDIA_PERMISSION_NOTICE
                } else {
                    "Media control failed: $message"
                }
                PendingKind.SYSTEM_POWER -> powerFailureNotice(pendingRequest.powerAction, message)
                // Artwork and icon responses are handled above; the page shows its placeholder instead.
                PendingKind.MEDIA_ARTWORK, PendingKind.MACRO_ICON -> return
            }
            _notices.tryEmit(Notice(notice, NoticeKind.ERROR))
        }
    }

    // ---- Locked helpers ----

    private fun isTransportReady(): Boolean = transport.state.value is ConnectionState.Ready

    /** Drops every pending request. Artwork waiters get null so no caller is left hanging. */
    private fun clearPendingLocked() {
        pending.values.forEach { it.artwork?.complete(null) }
        pending.clear()
        inFlightArtwork.clear()
        inFlightIcons.clear()
    }

    private fun completeArtworkLocked(request: PendingRequest, bytes: ByteArray?) {
        if (request.kind == PendingKind.MACRO_ICON) {
            if (inFlightIcons[request.cacheKey] === request.artwork) inFlightIcons.remove(request.cacheKey)
            request.artwork?.complete(bytes)
            return
        }
        if (inFlightArtwork[request.cacheKey] === request.artwork) {
            inFlightArtwork.remove(request.cacheKey)
        }
        if (bytes != null) {
            artworkCache[request.cacheKey] = bytes
            while (artworkCache.size > MEDIA_ARTWORK_CACHE_SIZE) {
                val eldest = artworkCache.keys.iterator().next()
                artworkCache.remove(eldest)
            }
        }
        request.artwork?.complete(bytes)
    }

    /** Called when a waiter times out: forget the request so the next call asks again. */
    private fun abandonRequest(
        inFlight: MutableMap<String, CompletableDeferred<ByteArray?>>,
        key: String,
        waiting: CompletableDeferred<ByteArray?>,
    ) {
        synchronized(lock) {
            if (inFlight[key] === waiting) inFlight.remove(key)
            pending.keys
                .filter { pending[it]?.artwork === waiting }
                .forEach { pending.remove(it) }
        }
        waiting.complete(null)
    }

    private fun resubscribeOnReadyLocked() {
        subscribedStreams = emptySet()
        readyHandled = true
        val wanted = effectiveStreams().sortedBy { it.number }
        for (stream in wanted) {
            if (sendWatchLocked(stream, watch = true)) {
                subscribedStreams = subscribedStreams + stream
            }
        }
    }

    /** Streams the session watches: the page's streams plus the PC layout, which is never off. */
    private fun effectiveStreams(): Set<Stream> = desiredStreams + Stream.STREAM_CONFIG

    private fun sendWatchLocked(stream: Stream, watch: Boolean): Boolean {
        val request = Request.newBuilder()
            .setId(nextRequestId.incrementAndGet())
        if (watch) {
            request.setWatch(WatchRequest.newBuilder().setStream(stream).build())
        } else {
            request.setUnwatch(UnwatchRequest.newBuilder().setStream(stream).build())
        }
        return transport.send(requestEnvelope(request.build()))
    }

    private fun requestEnvelope(request: Request): Envelope =
        Envelope.newBuilder()
            .setProtocolVersion(PROTOCOL_VERSION)
            .setRequest(request)
            .build()

    private companion object {
        const val PROTOCOL_VERSION = 1
        const val RATE_LIMITED_CODE = "RATE_LIMITED"
        const val PERMISSION_DENIED_CODE = "PERMISSION_DENIED"
        const val NOT_CONNECTED_NOTICE = "Not connected to the PC."
        const val MEDIA_PERMISSION_NOTICE =
            "This phone is not allowed to control media. Re-pair it from the PC if you need that."
        const val POWER_PERMISSION_NOTICE =
            "This phone is not allowed to control power. Turn it on for this phone on the PC."

        /** Artwork answers are up to about 1 MiB; ten seconds covers a slow Wi-Fi link. */
        const val MEDIA_ARTWORK_TIMEOUT_MS = 10_000L

        /** Artwork bytes kept on the phone, one entry per id. */
        const val MEDIA_ARTWORK_CACHE_SIZE = 8

        /** How long a Ready session may go without a PC layout before the phone shows the defaults. */
        const val CONFIG_FALLBACK_MS = 3_000L
    }
}

private const val POWER_GENERIC_FAILURE = "Could not do that. Try again."

private fun powerFailureNotice(action: PowerAction, message: String): String = when (action) {
    PowerAction.POWER_ACTION_POWER_OFF -> "Could not power off the PC: $message"
    PowerAction.POWER_ACTION_SUSPEND -> "Could not sleep the PC: $message"
    PowerAction.POWER_ACTION_RESTART -> "Could not restart the PC: $message"
    else -> "Could not change the PC power: $message"
}
