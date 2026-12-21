package com.rijhan.deck.core.net

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable

/** One stored Wake-on-LAN target: a lowercase MAC and its IPv4 broadcast address. */
@Serializable
data class WakeTarget(
    val mac: String,
    val broadcast: String,
)

const val WAKE_PORT = 9
const val WAKE_REPEATS = 3
const val WAKE_INTERVAL_MS = 500L

private val wakeScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

/**
 * Builds the Wake-on-LAN magic packet: six bytes of 0xFF followed by sixteen
 * copies of the six-byte MAC address, 102 bytes in total.
 */
fun buildMagicPacket(mac: String): ByteArray {
    val bytes = parseMacBytes(mac) ?: throw IllegalArgumentException("Invalid MAC address")
    return magicPacketFor(bytes)
}

/** Sends magic packets to each target as UDP broadcast on port 9, three rounds half a second apart. */
fun sendWake(targets: List<WakeTarget>) {
    val prepared = targets.mapNotNull { target ->
        val mac = parseMacBytes(target.mac) ?: return@mapNotNull null
        val broadcast = parseBroadcast(target.broadcast) ?: return@mapNotNull null
        broadcast to magicPacketFor(mac)
    }
    if (prepared.isEmpty()) return
    wakeScope.launch {
        repeat(WAKE_REPEATS) { attempt ->
            for ((broadcast, packet) in prepared) {
                try {
                    val octets = broadcast.split('.').map { it.toInt().toByte() }.toByteArray()
                    val address = InetAddress.getByAddress(octets)
                    DatagramSocket().use { socket ->
                        socket.broadcast = true
                        socket.send(DatagramPacket(packet, packet.size, address, WAKE_PORT))
                    }
                } catch (_: Exception) {
                    // Wake-on-LAN is best effort; the phone cannot tell whether the PC woke.
                }
            }
            if (attempt < WAKE_REPEATS - 1) delay(WAKE_INTERVAL_MS)
        }
    }
}

/** Parses, validates, normalizes and deduplicates wake targets from a system snapshot. */
fun parseWakeTargets(targets: List<com.rijhan.deck.proto.WakeTarget>): List<WakeTarget> {
    val parsed = LinkedHashSet<WakeTarget>()
    for (target in targets) {
        val mac = parseMacBytes(target.mac)?.toMacString() ?: continue
        val broadcast = parseBroadcast(target.broadcast) ?: continue
        parsed += WakeTarget(mac = mac, broadcast = broadcast)
    }
    return parsed.toList()
}

private fun magicPacketFor(mac: ByteArray): ByteArray {
    val packet = ByteArray(6 + 16 * 6)
    for (i in 0 until 6) {
        packet[i] = 0xFF.toByte()
    }
    for (copy in 0 until 16) {
        mac.copyInto(packet, 6 + copy * 6)
    }
    return packet
}

private fun parseMacBytes(raw: String): ByteArray? {
    val trimmed = raw.trim()
    if (trimmed.isEmpty()) return null
    val separator = when {
        trimmed.contains(':') && !trimmed.contains('-') -> ':'
        trimmed.contains('-') && !trimmed.contains(':') -> '-'
        else -> return null
    }
    val parts = trimmed.split(separator)
    if (parts.size != 6) return null
    val bytes = ByteArray(6)
    for ((index, part) in parts.withIndex()) {
        if (part.length != 2) return null
        val high = macHexDigit(part[0]) ?: return null
        val low = macHexDigit(part[1]) ?: return null
        bytes[index] = ((high shl 4) or low).toByte()
    }
    if (bytes.all { it == 0.toByte() }) return null
    if ((bytes[0].toInt() and 1) != 0) return null
    return bytes
}

private fun parseBroadcast(raw: String): String? {
    val trimmed = raw.trim()
    val parts = trimmed.split('.')
    if (parts.size != 4) return null
    val octets = IntArray(4)
    for ((index, part) in parts.withIndex()) {
        if (part.isEmpty() || part.length > 3 || part.any { it !in '0'..'9' }) return null
        if (part.length > 1 && part.startsWith('0')) return null
        val value = part.toIntOrNull() ?: return null
        if (value !in 0..255) return null
        octets[index] = value
    }
    val first = octets[0]
    if (first == 0 || first == 127 || first in 224..239) return null
    if (octets.all { it == 255 }) return null
    return octets.joinToString(".")
}

private fun ByteArray.toMacString(): String =
    joinToString(":") { byte -> (byte.toInt() and 0xFF).toString(16).padStart(2, '0') }

private fun macHexDigit(c: Char): Int? = when (c) {
    in '0'..'9' -> c - '0'
    in 'a'..'f' -> c - 'a' + 10
    in 'A'..'F' -> c - 'A' + 10
    else -> null
}
