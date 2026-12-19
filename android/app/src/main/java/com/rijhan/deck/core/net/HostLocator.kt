package com.rijhan.deck.core.net

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import java.net.Inet4Address
import java.net.InetAddress
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.coroutines.resume
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull

/**
 * Finds the PC again on the local network. Each emission is the full current
 * set of `ip:port` strings for services that advertise [hostId], in the same
 * format as the stored address list. Discovery is best effort: a network that
 * blocks multicast simply emits nothing.
 */
interface HostLocator {
    fun candidates(hostId: String): Flow<List<String>>
}

/**
 * [HostLocator] backed by Android NSD (DNS-SD over mDNS). It needs no extra
 * permission on API 26 to 36 and holds no wake lock. Discovery stops when the
 * flow collector cancels.
 */
class NsdHostLocator(context: Context) : HostLocator {
    private val nsd: NsdManager? =
        context.applicationContext.getSystemService(Context.NSD_SERVICE) as? NsdManager

    override fun candidates(hostId: String): Flow<List<String>> = callbackFlow {
        val manager = nsd
        if (manager == null) {
            close()
            return@callbackFlow
        }

        val lock = Any()
        val resolved = LinkedHashMap<String, List<String>>()

        fun emitCurrent() {
            val snapshot = synchronized(lock) { resolved.values.flatten().distinct() }
            trySend(snapshot)
        }

        // NsdManager does not allow overlapping resolveService calls on API 26 to 33,
        // so every resolve runs one after another on this single consumer.
        val resolveQueue = Channel<NsdServiceInfo>(Channel.UNLIMITED)
        val resolver = launch {
            for (info in resolveQueue) {
                val endpoints = resolveEndpoints(manager, info, hostId)
                synchronized(lock) { resolved[info.serviceName] = endpoints }
                emitCurrent()
            }
        }

        val listener = object : NsdManager.DiscoveryListener {
            override fun onDiscoveryStarted(serviceType: String) = Unit

            override fun onDiscoveryStopped(serviceType: String) = Unit

            override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                close()
            }

            override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) = Unit

            override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                resolveQueue.trySend(serviceInfo)
            }

            override fun onServiceLost(serviceInfo: NsdServiceInfo) {
                val changed = synchronized(lock) {
                    resolved.remove(serviceInfo.serviceName) != null
                }
                if (changed) emitCurrent()
            }
        }

        try {
            manager.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
        } catch (_: RuntimeException) {
            close()
        }

        awaitClose {
            resolver.cancel()
            resolveQueue.close()
            try {
                manager.stopServiceDiscovery(listener)
            } catch (_: IllegalArgumentException) {
                // Already stopped, or discovery never started.
            } catch (_: RuntimeException) {
                // The system can refuse a stop during teardown; there is nothing left to release.
            }
        }
    }.conflate()

    @Suppress("DEPRECATION")
    private suspend fun resolveEndpoints(
        manager: NsdManager,
        info: NsdServiceInfo,
        hostId: String,
    ): List<String> {
        val resolved = withTimeoutOrNull(RESOLVE_TIMEOUT_MS) {
            suspendCancellableCoroutine<NsdServiceInfo?> { continuation ->
                val once = AtomicBoolean(false)
                val listener = object : NsdManager.ResolveListener {
                    override fun onResolveFailed(serviceInfo: NsdServiceInfo, errorCode: Int) {
                        if (once.compareAndSet(false, true)) continuation.resume(null)
                    }

                    override fun onServiceResolved(serviceInfo: NsdServiceInfo) {
                        if (once.compareAndSet(false, true)) continuation.resume(serviceInfo)
                    }
                }
                try {
                    manager.resolveService(info, listener)
                } catch (_: RuntimeException) {
                    if (once.compareAndSet(false, true)) continuation.resume(null)
                }
            }
        } ?: return emptyList()
        return matchingEndpoints(
            idAttribute = resolved.attributes?.get(TXT_ID),
            host = resolved.host,
            port = resolved.port,
            hostId = hostId,
        )
    }

    private companion object {
        const val SERVICE_TYPE = "_deck._tcp"
        const val TXT_ID = "id"
        const val RESOLVE_TIMEOUT_MS = 5_000L
    }
}

/**
 * Returns the single IPv4 endpoint for a resolved service whose TXT `id` equals
 * [hostId], or an empty list. TXT values are bytes; they are decoded as UTF-8
 * and invalid sequences are replaced rather than thrown.
 */
internal fun matchingEndpoints(
    idAttribute: ByteArray?,
    host: InetAddress?,
    port: Int,
    hostId: String,
): List<String> {
    if (idAttribute == null) return emptyList()
    if (String(idAttribute, Charsets.UTF_8) != hostId) return emptyList()
    val endpoint = ipv4Endpoint(host, port) ?: return emptyList()
    return listOf(endpoint)
}

/** `a.b.c.d:port` for a usable IPv4 LAN address, otherwise null. */
internal fun ipv4Endpoint(address: InetAddress?, port: Int): String? {
    val v4 = address as? Inet4Address ?: return null
    if (v4.isLoopbackAddress || v4.isLinkLocalAddress || v4.isAnyLocalAddress || v4.isMulticastAddress) {
        return null
    }
    if (port !in 1..65535) return null
    return "${v4.hostAddress}:$port"
}
