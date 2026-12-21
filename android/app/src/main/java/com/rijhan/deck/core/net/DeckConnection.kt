package com.rijhan.deck.core.net

import com.google.protobuf.ByteString
import com.rijhan.deck.core.control.DeckTransport
import com.rijhan.deck.core.crypto.DeviceSigner
import com.rijhan.deck.proto.ClientAuth
import com.rijhan.deck.proto.Envelope
import com.rijhan.deck.proto.PairRequest
import com.rijhan.deck.proto.PowerAction
import com.rijhan.deck.proto.Request as ProtoRequest
import com.rijhan.deck.proto.Scope
import com.rijhan.deck.proto.ServerHello
import com.rijhan.deck.proto.SystemPowerRequest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.yield
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.Response
import okhttp3.WebSocket
import okhttp3.WebSocketListener
import okio.ByteString as OkioByteString
import java.security.SecureRandom

/** Builds the wire request for one system power action. Pure, so the mapping has a JVM test. */
internal fun systemPowerRequest(id: Long, action: PowerAction): ProtoRequest =
    ProtoRequest.newBuilder()
        .setId(id)
        .setSystemPower(SystemPowerRequest.newBuilder().setAction(action).build())
        .build()

/**
 * Owns the TLS-pinned OkHttp WebSocket lifecycle for pairing and paired
 * sessions. All mutable state is guarded by [lock]; callbacks from OkHttp
 * threads and public API calls from any thread are linearized through it.
 *
 * Events are delivered in order through an unbounded channel pumped by a
 * coroutine on [scope]. Tests using a paused/standard test dispatcher must
 * advance that dispatcher (for example `advanceUntilIdle()`) before expecting
 * `events` emissions, and should subscribe before triggering work.
 */
class DeckConnection(
    private val signer: DeviceSigner,
    private val scope: CoroutineScope,
    private val random: SecureRandom = SecureRandom(),
    private val clientFactory: (String) -> OkHttpClient = ::pinnedOkHttpClient,
    private val handshakeTimeoutMs: Long = 10_000L,
) : DeckTransport {
    private sealed interface Mode {
        data object Idle : Mode
        data class Pairing(val payload: PairingPayload, val deviceName: String) : Mode
        data class Paired(val host: PairedHost) : Mode
    }

    private enum class Phase {
        Idle,
        AwaitingHello,
        AwaitingPairResponse,
        AwaitingPairDecision,
        AwaitingAuthResult,
        Ready,
    }

    private val lock = Any()

    private val _state = MutableStateFlow<ConnectionState>(ConnectionState.Disconnected)
    override val state: StateFlow<ConnectionState> = _state.asStateFlow()

    private val eventChannel = Channel<ConnectionEvent>(Channel.UNLIMITED)
    private val _events = MutableSharedFlow<ConnectionEvent>(
        replay = 0,
        extraBufferCapacity = 64,
    )
    override val events: SharedFlow<ConnectionEvent> = _events.asSharedFlow()

    private var mode: Mode = Mode.Idle
    private var phase: Phase = Phase.Idle
    private var generation: Long = 0L
    private var currentAttemptId: Long = 0L
    private var activeSocket: WebSocket? = null
    private var socketOpened: Boolean = false
    private var announcedHostName: String = ""
    private var backoffJob: Job? = null
    private var watchdogJob: Job? = null
    private var watchdogToken: Long = 0L
    private var reconnectAttempt: Int = 0
    private var nextAddressIndex: Int = 0
    private var remainingInPass: Int = 0
    private var pairingHostId: String = ""
    private var pairingHostName: String = ""

    private val clients = mutableMapOf<String, OkHttpClient>()

    init {
        scope.launch {
            for (event in eventChannel) {
                try {
                    _events.emit(event)
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (_: Throwable) {
                    // A slow or cancelled collector must not kill the event pump.
                }
            }
        }
    }

    /** Pure helper for tests and request construction. */
    fun candidateUrl(addr: String): String = "https://$addr/"

    override fun startPairing(payload: PairingPayload, deviceName: String) {
        synchronized(lock) {
            generation++
            val gen = generation
            cancelBackoffLocked()
            cancelWatchdogLocked()
            currentAttemptId++
            val oldSocket = activeSocket
            activeSocket = null
            phase = Phase.Idle
            socketOpened = false
            oldSocket?.let { cancelSocketSilently(it) }

            mode = Mode.Pairing(payload, deviceName)
            reconnectAttempt = 0
            nextAddressIndex = 0
            remainingInPass = payload.addresses.size
            pairingHostId = ""
            pairingHostName = ""
            setStateLocked(ConnectionState.Connecting)

            if (payload.version != PROTOCOL_VERSION) {
                failPairingLocked("Unsupported pairing payload.")
                return
            }
            if (payload.addresses.isEmpty()) {
                failPairingLocked(UNREACHABLE_MESSAGE)
                return
            }
            openNextPairingCandidateLocked(gen)
        }
    }

    override fun connect(host: PairedHost) {
        synchronized(lock) {
            generation++
            val gen = generation
            cancelBackoffLocked()
            cancelWatchdogLocked()
            currentAttemptId++
            val oldSocket = activeSocket
            activeSocket = null
            phase = Phase.Idle
            socketOpened = false
            oldSocket?.let { cancelSocketSilently(it) }

            mode = Mode.Paired(host)
            reconnectAttempt = 0
            nextAddressIndex = 0
            remainingInPass = host.addresses.size
            setStateLocked(ConnectionState.Connecting)

            if (host.addresses.isEmpty()) {
                failPairedLocked("No host addresses available.")
                return
            }
            openNextPairedCandidateLocked(gen)
        }
    }

    override fun send(envelope: Envelope): Boolean {
        synchronized(lock) {
            if (mode !is Mode.Paired || phase != Phase.Ready) return false
            if (_state.value !is ConnectionState.Ready) return false
            return sendLocked(envelope)
        }
    }

    override fun stop() {
        synchronized(lock) {
            generation++
            cancelBackoffLocked()
            cancelWatchdogLocked()
            currentAttemptId++
            val oldSocket = activeSocket
            activeSocket = null
            phase = Phase.Idle
            mode = Mode.Idle
            socketOpened = false
            reconnectAttempt = 0
            nextAddressIndex = 0
            remainingInPass = 0
            pairingHostId = ""
            pairingHostName = ""
            oldSocket?.let { closeSocketSilently(it, 1000, "client stop") }
            setStateLocked(ConnectionState.Disconnected)
        }
    }

    // ---- Pairing ----

    private fun openNextPairingCandidateLocked(gen: Long) {
        if (gen != generation) return
        val pairing = mode as? Mode.Pairing ?: return
        if (remainingInPass <= 0 || pairing.payload.addresses.isEmpty()) {
            failPairingLocked(UNREACHABLE_MESSAGE)
            return
        }
        val size = pairing.payload.addresses.size
        val addr = pairing.payload.addresses[nextAddressIndex % size]
        nextAddressIndex = (nextAddressIndex + 1) % size
        remainingInPass--

        val attemptId = ++currentAttemptId
        activeSocket = null
        socketOpened = false
        phase = Phase.AwaitingHello
        armWatchdogLocked(gen, attemptId)
        val launched = try {
            launchSocketLocked(gen, attemptId, pairing.payload.fingerprintHex, addr)
        } catch (_: IllegalArgumentException) {
            failPairingLocked("Invalid host certificate pin.")
            return
        } catch (_: Exception) {
            failPairingLocked("Could not initialize secure connection.")
            return
        }
        if (!launched) {
            handlePairingPreHelloFailureLocked(gen, attemptId)
        }
    }

    private fun handlePairingPreHelloFailureLocked(gen: Long, attemptId: Long) {
        if (!isCurrentLocked(gen, attemptId)) return
        mode as? Mode.Pairing ?: return
        cancelWatchdogLocked()
        val ws = activeSocket
        activeSocket = null
        currentAttemptId++
        phase = Phase.Idle
        socketOpened = false
        ws?.let { cancelSocketSilently(it) }
        if (remainingInPass > 0) {
            openNextPairingCandidateLocked(gen)
        } else {
            failPairingLocked(UNREACHABLE_MESSAGE)
        }
    }

    private fun onPairingSocketLostLocked(gen: Long, attemptId: Long) {
        if (!isCurrentLocked(gen, attemptId)) return
        if (phase == Phase.AwaitingHello) {
            // Failed before a valid ServerHello: try the next candidate address.
            handlePairingPreHelloFailureLocked(gen, attemptId)
        } else {
            // Pairing is never auto-retried after a handshake has started.
            failPairingLocked("Connection lost during pairing.")
        }
    }

    private fun failPairingLocked(reason: String) {
        generation++
        cancelBackoffLocked()
        cancelWatchdogLocked()
        currentAttemptId++
        val ws = activeSocket
        activeSocket = null
        phase = Phase.Idle
        mode = Mode.Idle
        socketOpened = false
        ws?.let { closeSocketSilently(it, 1000, "pairing failed") }
        setStateLocked(ConnectionState.Failed(reason))
    }

    private fun completePairingLocked(gen: Long, attemptId: Long, host: PairedHost) {
        if (!isCurrentLocked(gen, attemptId)) return
        // Invalidate this socket so closing it cannot trigger any reconnect,
        // and deliberately do not emit a state change: the controller calls
        // connect(host) immediately upon receiving Paired.
        generation++
        cancelBackoffLocked()
        cancelWatchdogLocked()
        currentAttemptId++
        val ws = activeSocket
        activeSocket = null
        phase = Phase.Idle
        mode = Mode.Idle
        socketOpened = false
        eventChannel.trySend(ConnectionEvent.Paired(host))
        ws?.let { closeSocketSilently(it, 1000, "paired") }
    }

    private fun handlePairingEnvelopeLocked(
        gen: Long,
        attemptId: Long,
        pairing: Mode.Pairing,
        envelope: Envelope,
    ) {
        if (!isCurrentLocked(gen, attemptId)) return
        val payload = pairing.payload
        when (phase) {
            Phase.AwaitingHello -> {
                if (!envelope.hasServerHello()) {
                    failPairingLocked("Unexpected handshake message.")
                    return
                }
                val hello = envelope.serverHello
                if (!isValidServerHello(hello) || hello.hostId != payload.hostId) {
                    failPairingLocked("Invalid server hello.")
                    return
                }
                val spki: ByteArray
                val signature: ByteArray
                try {
                    spki = signer.publicKeySpki()
                    val message = Signing.pairingSigningBytes(
                        payload.tokenHex,
                        hello.serverNonce.toByteArray(),
                        spki,
                    )
                    signature = signer.sign(message)
                } catch (_: Exception) {
                    failPairingLocked("Could not sign pairing request.")
                    return
                }
                val request = PairRequest.newBuilder()
                    .setToken(payload.tokenHex)
                    .setDeviceName(pairing.deviceName)
                    .setDevicePublicKey(ByteString.copyFrom(spki))
                    .setSignature(ByteString.copyFrom(signature))
                    .addAllRequestedScopes(REQUESTED_SCOPES)
                    .build()
                val outgoing = Envelope.newBuilder()
                    .setProtocolVersion(PROTOCOL_VERSION)
                    .setPairRequest(request)
                    .build()
                if (!sendLocked(outgoing)) {
                    failPairingLocked("Connection lost during pairing.")
                    return
                }
                pairingHostId = hello.hostId
                pairingHostName = hello.hostName
                phase = Phase.AwaitingPairResponse
                armWatchdogLocked(gen, attemptId)
                setStateLocked(ConnectionState.Pairing)
            }

            Phase.AwaitingPairResponse, Phase.AwaitingPairDecision -> {
                if (phase == Phase.AwaitingPairResponse && envelope.hasPairPending()) {
                    phase = Phase.AwaitingPairDecision
                    cancelWatchdogLocked()
                    setStateLocked(ConnectionState.AwaitingApproval)
                    return
                }
                if (!envelope.hasPairDecision()) {
                    failPairingLocked("Unexpected handshake message.")
                    return
                }
                val decision = envelope.pairDecision
                if (!decision.accepted) {
                    val reason = decision.reason.ifBlank { "Pairing was denied." }
                    failPairingLocked(reason)
                    return
                }
                if (decision.deviceId.isBlank()) {
                    failPairingLocked("Invalid pairing decision.")
                    return
                }
                val host = PairedHost(
                    hostId = pairingHostId,
                    hostName = pairingHostName,
                    fingerprintHex = payload.fingerprintHex,
                    addresses = payload.addresses,
                    deviceId = decision.deviceId,
                    deviceName = pairing.deviceName,
                    grantedScopeNumbers = decision.grantedScopesList.map { it.number },
                )
                completePairingLocked(gen, attemptId, host)
            }

            else -> failPairingLocked("Unexpected handshake message.")
        }
    }

    // ---- Paired auth and ready mode ----

    private fun openNextPairedCandidateLocked(gen: Long) {
        if (gen != generation) return
        val paired = mode as? Mode.Paired ?: return
        if (remainingInPass <= 0) {
            scheduleReconnectLocked(gen, "Could not reach host")
            return
        }
        val host = paired.host
        if (host.addresses.isEmpty()) {
            failPairedLocked("No host addresses available.")
            return
        }
        val size = host.addresses.size
        val addr = host.addresses[nextAddressIndex % size]
        nextAddressIndex = (nextAddressIndex + 1) % size
        remainingInPass--

        val attemptId = ++currentAttemptId
        activeSocket = null
        socketOpened = false
        phase = Phase.AwaitingHello
        armWatchdogLocked(gen, attemptId)
        val launched = try {
            launchSocketLocked(gen, attemptId, host.fingerprintHex, addr)
        } catch (_: IllegalArgumentException) {
            failPairedLocked("Invalid host certificate pin.")
            return
        } catch (_: Exception) {
            failPairedLocked("Could not initialize secure connection.")
            return
        }
        if (!launched) {
            handlePairedSocketFailureLocked(gen, attemptId, "Connection lost")
        }
    }

    private fun handlePairedSocketFailureLocked(gen: Long, attemptId: Long, reason: String) {
        if (!isCurrentLocked(gen, attemptId)) return
        val paired = mode as? Mode.Paired ?: return
        cancelWatchdogLocked()
        val ws = activeSocket
        activeSocket = null
        currentAttemptId++
        phase = Phase.Idle
        val wasOpened = socketOpened
        socketOpened = false
        ws?.let { cancelSocketSilently(it) }

        if (!wasOpened) {
            if (remainingInPass > 0) {
                // Unreachable candidate: rotate to the next one immediately.
                openNextPairedCandidateLocked(gen)
            } else {
                scheduleReconnectLocked(gen, "Could not reach host")
            }
        } else {
            remainingInPass = paired.host.addresses.size
            scheduleReconnectLocked(gen, reason)
        }
    }

    private fun handlePairedProtocolFailureLocked(gen: Long, attemptId: Long) {
        if (!isCurrentLocked(gen, attemptId)) return
        val paired = mode as? Mode.Paired ?: return
        cancelWatchdogLocked()
        val ws = activeSocket
        activeSocket = null
        currentAttemptId++
        phase = Phase.Idle
        socketOpened = false
        ws?.let { cancelSocketSilently(it) }
        remainingInPass = paired.host.addresses.size
        scheduleReconnectLocked(gen, "Protocol error")
    }

    private fun scheduleReconnectLocked(gen: Long, reason: String) {
        if (gen != generation) return
        val paired = mode as? Mode.Paired ?: return
        cancelWatchdogLocked()
        val reportAttempt = reconnectAttempt + 1
        val delayMs = Backoff.delayMs(reconnectAttempt, random.nextDouble())
        reconnectAttempt++
        remainingInPass = paired.host.addresses.size
        setStateLocked(ConnectionState.Reconnecting(reportAttempt, reason))

        backoffJob?.cancel()
        backoffJob = scope.launch {
            // Always suspend once so an immediate dispatcher cannot run a
            // reconnect pass re-entrantly inside the failure callback.
            yield()
            delay(delayMs)
            synchronized(lock) {
                if (gen == generation && mode is Mode.Paired) {
                    backoffJob = null
                    openNextPairedCandidateLocked(gen)
                }
            }
        }
    }

    private fun failPairedLocked(reason: String) {
        generation++
        cancelBackoffLocked()
        cancelWatchdogLocked()
        currentAttemptId++
        val ws = activeSocket
        activeSocket = null
        phase = Phase.Idle
        mode = Mode.Idle
        socketOpened = false
        ws?.let { closeSocketSilently(it, 1000, "connection failed") }
        setStateLocked(ConnectionState.Failed(reason))
    }

    private fun handlePairedEnvelopeLocked(
        gen: Long,
        attemptId: Long,
        paired: Mode.Paired,
        envelope: Envelope,
    ) {
        if (!isCurrentLocked(gen, attemptId)) return
        val host = paired.host
        when (phase) {
            Phase.AwaitingHello -> {
                if (!envelope.hasServerHello()) {
                    handlePairedProtocolFailureLocked(gen, attemptId)
                    return
                }
                val hello = envelope.serverHello
                if (!isValidServerHello(hello)) {
                    handlePairedProtocolFailureLocked(gen, attemptId)
                    return
                }
                announcedHostName = hello.hostName
                val clientNonce = ByteArray(NONCE_SIZE)
                val signature: ByteArray
                try {
                    random.nextBytes(clientNonce)
                    val message = Signing.authSigningBytes(
                        host.deviceId,
                        hello.serverNonce.toByteArray(),
                        clientNonce,
                    )
                    signature = signer.sign(message)
                } catch (_: Exception) {
                    failPairedLocked("Could not sign in on this phone.")
                    return
                }
                val auth = ClientAuth.newBuilder()
                    .setDeviceId(host.deviceId)
                    .setClientNonce(ByteString.copyFrom(clientNonce))
                    .setSignature(ByteString.copyFrom(signature))
                    .build()
                val outgoing = Envelope.newBuilder()
                    .setProtocolVersion(PROTOCOL_VERSION)
                    .setClientAuth(auth)
                    .build()
                if (!sendLocked(outgoing)) {
                    handlePairedSocketFailureLocked(gen, attemptId, "Connection lost")
                    return
                }
                phase = Phase.AwaitingAuthResult
                armWatchdogLocked(gen, attemptId)
                setStateLocked(ConnectionState.Authenticating)
            }

            Phase.AwaitingAuthResult -> {
                if (!envelope.hasAuthResult()) {
                    handlePairedProtocolFailureLocked(gen, attemptId)
                    return
                }
                val result = envelope.authResult
                if (!result.ok) {
                    val reason = result.reason.ifBlank { "Authentication failed." }
                    failPairedLocked(reason)
                    return
                }
                phase = Phase.Ready
                cancelWatchdogLocked()
                reconnectAttempt = 0
                remainingInPass = host.addresses.size
                setStateLocked(ConnectionState.Ready(rttMs = null))
                // The PC may have granted or revoked scopes since pairing; adopt its current list.
                val grantedNumbers = result.grantedScopesList.map { it.number }
                val current = if (grantedNumbers == host.grantedScopeNumbers) {
                    host
                } else {
                    host.copy(grantedScopeNumbers = grantedNumbers)
                }
                eventChannel.trySend(ConnectionEvent.Authenticated(current, announcedHostName))
            }

            Phase.Ready -> {
                eventChannel.trySend(ConnectionEvent.EnvelopeReceived(envelope))
            }

            else -> handlePairedProtocolFailureLocked(gen, attemptId)
        }
    }

    // ---- Shared internals ----

    private fun isValidServerHello(hello: ServerHello): Boolean =
        hello.protocolVersion == PROTOCOL_VERSION &&
            hello.serverNonce.size() == NONCE_SIZE &&
            hello.hostId.isNotBlank() &&
            hello.hostName.isNotBlank()

    private fun launchSocketLocked(
        gen: Long,
        attemptId: Long,
        pin: String,
        addr: String,
    ): Boolean {
        val request = try {
            Request.Builder().url(candidateUrl(addr)).build()
        } catch (_: Exception) {
            return false
        }
        // IllegalArgumentException (bad pin) and client construction failures
        // propagate to the caller so they can fail terminally.
        val client = clientForLocked(pin)
        val listener = object : WebSocketListener() {
            override fun onOpen(webSocket: WebSocket, response: Response) {
                safely {
                    synchronized(lock) {
                        if (!isCurrentLocked(gen, attemptId)) return@synchronized
                        socketOpened = true
                    }
                }
            }

            override fun onMessage(webSocket: WebSocket, text: String) {
                safely {
                    synchronized(lock) {
                        if (!isCurrentLocked(gen, attemptId)) return@synchronized
                        handleIncomingProtocolFailureLocked(gen, attemptId)
                    }
                }
            }

            override fun onMessage(webSocket: WebSocket, bytes: OkioByteString) {
                safely {
                    synchronized(lock) {
                        if (!isCurrentLocked(gen, attemptId)) return@synchronized
                        handleIncomingBinaryLocked(gen, attemptId, bytes)
                    }
                }
            }

            override fun onClosing(webSocket: WebSocket, code: Int, reason: String) {
                safely {
                    try {
                        webSocket.close(1000, null)
                    } catch (_: Throwable) {
                        // Ignore; onClosed/onFailure will drive state transitions.
                    }
                }
            }

            override fun onClosed(webSocket: WebSocket, code: Int, reason: String) {
                safely {
                    synchronized(lock) {
                        if (!isCurrentLocked(gen, attemptId)) return@synchronized
                        handleSocketLostLocked(gen, attemptId, "Connection lost")
                    }
                }
            }

            override fun onFailure(webSocket: WebSocket, t: Throwable, response: Response?) {
                safely {
                    synchronized(lock) {
                        if (!isCurrentLocked(gen, attemptId)) return@synchronized
                        handleSocketLostLocked(gen, attemptId, "Connection lost")
                    }
                }
            }
        }
        val ws = try {
            client.newWebSocket(request, listener)
        } catch (_: Exception) {
            return false
        }
        // We still hold `lock`, so any callback already dispatched on another
        // thread blocks until activeSocket is published.
        activeSocket = ws
        return true
    }

    private fun handleIncomingBinaryLocked(gen: Long, attemptId: Long, data: OkioByteString) {
        if (!isCurrentLocked(gen, attemptId)) return
        val envelope = try {
            Envelope.parseFrom(data.toByteArray())
        } catch (_: Exception) {
            handleIncomingProtocolFailureLocked(gen, attemptId)
            return
        }
        if (envelope.protocolVersion != PROTOCOL_VERSION) {
            handleIncomingProtocolFailureLocked(gen, attemptId)
            return
        }
        when (val currentMode = mode) {
            is Mode.Pairing -> handlePairingEnvelopeLocked(gen, attemptId, currentMode, envelope)
            is Mode.Paired -> handlePairedEnvelopeLocked(gen, attemptId, currentMode, envelope)
            Mode.Idle -> {}
        }
    }

    private fun handleIncomingProtocolFailureLocked(gen: Long, attemptId: Long) {
        if (!isCurrentLocked(gen, attemptId)) return
        when (mode) {
            is Mode.Pairing -> failPairingLocked("Protocol error.")
            is Mode.Paired -> handlePairedProtocolFailureLocked(gen, attemptId)
            Mode.Idle -> {}
        }
    }

    private fun handleSocketLostLocked(gen: Long, attemptId: Long, reason: String) {
        if (!isCurrentLocked(gen, attemptId)) return
        when (mode) {
            is Mode.Pairing -> onPairingSocketLostLocked(gen, attemptId)
            is Mode.Paired -> handlePairedSocketFailureLocked(gen, attemptId, reason)
            Mode.Idle -> {}
        }
    }

    private fun sendLocked(envelope: Envelope): Boolean {
        val ws = activeSocket ?: return false
        val bytes = try {
            envelope.toBuilder()
                .setProtocolVersion(PROTOCOL_VERSION)
                .build()
                .toByteArray()
        } catch (_: Exception) {
            return false
        }
        return try {
            ws.send(OkioByteString.of(*bytes))
        } catch (_: Throwable) {
            false
        }
    }

    private fun isCurrentLocked(gen: Long, attemptId: Long): Boolean =
        gen == generation && attemptId == currentAttemptId

    private fun setStateLocked(newState: ConnectionState) {
        _state.value = newState
        eventChannel.trySend(ConnectionEvent.StateChanged(newState))
    }

    private fun cancelBackoffLocked() {
        backoffJob?.cancel()
        backoffJob = null
    }

    /**
     * Arms a per-attempt watchdog for the bounded handshake phases: TLS/WebSocket
     * setup before `onOpen`, awaiting `ServerHello`, awaiting the pair response,
     * and awaiting `AuthResult`. Awaiting the host operator after `PairPending`
     * is intentionally unbounded and cancels this job without re-arming it.
     */
    private fun armWatchdogLocked(gen: Long, attemptId: Long) {
        cancelWatchdogLocked()
        val token = watchdogToken
        watchdogJob = scope.launch {
            delay(handshakeTimeoutMs)
            synchronized(lock) {
                if (token != watchdogToken || !isCurrentLocked(gen, attemptId)) {
                    return@synchronized
                }
                val bounded = phase == Phase.AwaitingHello ||
                    phase == Phase.AwaitingPairResponse ||
                    phase == Phase.AwaitingAuthResult
                if (!bounded) return@synchronized
                watchdogJob = null
                handleHandshakeTimeoutLocked(gen, attemptId)
            }
        }
    }

    private fun cancelWatchdogLocked() {
        watchdogToken++
        watchdogJob?.cancel()
        watchdogJob = null
    }

    private fun handleHandshakeTimeoutLocked(gen: Long, attemptId: Long) {
        if (!isCurrentLocked(gen, attemptId)) return
        activeSocket?.let { cancelSocketSilently(it) }
        when (mode) {
            is Mode.Pairing -> when (phase) {
                Phase.AwaitingHello -> handlePairingPreHelloFailureLocked(gen, attemptId)
                Phase.AwaitingPairResponse -> failPairingLocked("Connection lost during pairing.")
                else -> {}
            }
            is Mode.Paired -> when (phase) {
                Phase.AwaitingHello, Phase.AwaitingAuthResult ->
                    handlePairedSocketFailureLocked(gen, attemptId, "Connection lost")
                else -> {}
            }
            Mode.Idle -> {}
        }
    }

    private fun clientForLocked(pin: String): OkHttpClient =
        clients.getOrPut(pin) { clientFactory(pin) }

    private fun cancelSocketSilently(ws: WebSocket) {
        try {
            ws.cancel()
        } catch (_: Throwable) {
            // Ignore socket close errors on a superseded connection.
        }
    }

    private fun closeSocketSilently(ws: WebSocket, code: Int, reason: String) {
        val closed = try {
            ws.close(code, reason)
        } catch (_: Throwable) {
            false
        }
        if (!closed) cancelSocketSilently(ws)
    }

    private fun safely(block: () -> Unit) {
        try {
            block()
        } catch (_: Throwable) {
            // Listener callbacks must never throw into OkHttp.
        }
    }

    private companion object {
        const val PROTOCOL_VERSION = 1
        const val NONCE_SIZE = 32
        const val UNREACHABLE_MESSAGE = "Could not reach the host at any listed address."
        val REQUESTED_SCOPES: List<Scope> = listOf(
            Scope.SCOPE_USAGE_READ,
            Scope.SCOPE_SYSTEM_READ,
            Scope.SCOPE_MACROS_READ,
            Scope.SCOPE_MACROS_RUN,
            Scope.SCOPE_INPUT_CONTROL,
        )
    }
}
