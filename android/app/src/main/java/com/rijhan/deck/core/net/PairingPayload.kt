package com.rijhan.deck.core.net

import com.rijhan.deck.proto.Scope
import kotlinx.serialization.Serializable
import java.io.ByteArrayOutputStream
import java.net.Inet6Address
import java.net.InetAddress
import java.net.URI
import java.nio.ByteBuffer
import java.nio.charset.CharacterCodingException
import java.nio.charset.CodingErrorAction
import java.nio.charset.StandardCharsets

@Serializable
data class PairingPayload(
    val version: Int,
    val hostId: String,
    val hostName: String,
    val addresses: List<String>,
    val fingerprintHex: String,
    val tokenHex: String,
)

@Serializable
data class PairedHost(
    val hostId: String,
    val hostName: String,
    val fingerprintHex: String,
    val addresses: List<String>,
    val deviceId: String,
    val deviceName: String,
    val grantedScopeNumbers: List<Int>,
    val wakeTargets: List<WakeTarget> = emptyList(),
)

fun PairedHost.hasScope(scope: Scope): Boolean = scope.number in grantedScopeNumbers

private val HEX_64 = Regex("[0-9a-f]{64}")
private val PORT_DIGITS = Regex("[0-9]{1,5}")
private val KNOWN_QUERY_KEYS = setOf("v", "host", "name", "addr", "fp", "token")
private val WEB_FRAGMENT_KEYS = setOf("pair", "fp", "host", "name", "addr")

/**
 * Parses either pairing link form: the app link (`deck://pair?...`) or the
 * browser pairing link (`https://<addr>/#pair=...&fp=...&host=...&name=...&addr=...`).
 * Returns null for any malformed input and never throws.
 */
fun parsePairingLink(raw: String): PairingPayload? =
    parsePairingUri(raw) ?: parsePairingWebLink(raw)

/**
 * Parses a `deck://pair?...` pairing URI (spec §5.3). Returns null for any
 * malformed input and never throws.
 */
fun parsePairingUri(raw: String): PairingPayload? {
    return try {
        parsePairingUriOrNull(raw)
    } catch (_: Exception) {
        null
    }
}

/**
 * Parses the browser pairing link `https://<address>/#pair=<token>&fp=<hex>&host=<id>&name=<name>&addr=<address>`.
 * Addresses come from the repeated `addr` fragment keys, or from the link's own authority when none
 * are present. Returns null for any malformed input and never throws.
 */
fun parsePairingWebLink(raw: String): PairingPayload? {
    return try {
        parsePairingWebLinkOrNull(raw)
    } catch (_: Exception) {
        null
    }
}

private fun parsePairingUriOrNull(raw: String): PairingPayload? {
    if (raw.isEmpty()) return null
    val uri = URI(raw)
    if (uri.scheme != "deck") return null
    // rawAuthority must be exactly "pair": rejects userinfo, ports, or other hosts.
    if (uri.rawAuthority != "pair") return null
    if (uri.host != "pair" || uri.port != -1 || uri.rawUserInfo != null) return null
    if (!uri.rawPath.isNullOrEmpty()) return null
    if (uri.rawFragment != null) return null
    val rawQuery = uri.rawQuery ?: return null
    if (rawQuery.isEmpty()) return null

    val values = parseParams(rawQuery, KNOWN_QUERY_KEYS) ?: return null
    val version = singleValue(values, "v") ?: return null
    if (version != "1") return null

    return buildPayload(values, tokenKey = "token", fallbackAddresses = null)
}

private fun parsePairingWebLinkOrNull(raw: String): PairingPayload? {
    if (raw.isEmpty()) return null
    val uri = URI(raw)
    if (uri.scheme != "https" && uri.scheme != "http") return null
    if (uri.rawUserInfo != null) return null
    val path = uri.rawPath
    if (!path.isNullOrEmpty() && path != "/") return null
    if (uri.rawQuery != null) return null
    val authority = uri.rawAuthority
    if (authority.isNullOrEmpty()) return null
    val fragment = uri.rawFragment
    if (fragment.isNullOrEmpty()) return null

    val values = parseParams(fragment, WEB_FRAGMENT_KEYS) ?: return null
    val fallbackAddresses = if (values.containsKey("addr")) null else listOf(authority)
    return buildPayload(values, tokenKey = "pair", fallbackAddresses = fallbackAddresses)
}

private fun parseParams(raw: String, knownKeys: Set<String>): Map<String, MutableList<String>>? {
    if (raw.isEmpty()) return null
    val values = mutableMapOf<String, MutableList<String>>()
    for (part in raw.split('&')) {
        if (part.isEmpty()) return null
        val equals = part.indexOf('=')
        if (equals <= 0) return null
        val key = percentDecode(part.substring(0, equals)) ?: return null
        val value = percentDecode(part.substring(equals + 1)) ?: return null
        if (key !in knownKeys) continue
        values.getOrPut(key) { mutableListOf() }.add(value)
    }
    return values
}

private fun buildPayload(
    values: Map<String, List<String>>,
    tokenKey: String,
    fallbackAddresses: List<String>?,
): PairingPayload? {
    val hostId = singleValue(values, "host") ?: return null
    if (hostId.isBlank()) return null

    val hostName = singleValue(values, "name") ?: return null
    if (hostName.isBlank()) return null

    val addresses = values["addr"] ?: fallbackAddresses ?: return null
    if (addresses.isEmpty()) return null
    if (addresses.any { !isValidAddress(it) }) return null

    val fingerprint = singleValue(values, "fp")?.lowercase() ?: return null
    if (!HEX_64.matches(fingerprint)) return null

    val token = singleValue(values, tokenKey)?.lowercase() ?: return null
    if (!HEX_64.matches(token)) return null

    return PairingPayload(
        version = 1,
        hostId = hostId,
        hostName = hostName,
        addresses = addresses.toList(),
        fingerprintHex = fingerprint,
        tokenHex = token,
    )
}

private fun singleValue(values: Map<String, List<String>>, key: String): String? {
    val list = values[key] ?: return null
    if (list.size != 1) return null
    return list[0]
}

private fun percentDecode(value: String): String? {
    val out = ByteArrayOutputStream(value.length)
    var i = 0
    while (i < value.length) {
        val c = value[i]
        if (c == '%') {
            if (i + 2 >= value.length) return null
            val hi = hexDigit(value[i + 1]) ?: return null
            val lo = hexDigit(value[i + 2]) ?: return null
            out.write((hi shl 4) or lo)
            i += 3
        } else if (c.isSurrogate()) {
            val codePoint = value.codePointAt(i)
            if (!Character.isValidCodePoint(codePoint)) return null
            val encoded = String(Character.toChars(codePoint)).toByteArray(StandardCharsets.UTF_8)
            out.write(encoded, 0, encoded.size)
            i += Character.charCount(codePoint)
        } else {
            val encoded = c.toString().toByteArray(StandardCharsets.UTF_8)
            out.write(encoded, 0, encoded.size)
            i++
        }
    }
    val decoder = StandardCharsets.UTF_8.newDecoder()
        .onMalformedInput(CodingErrorAction.REPORT)
        .onUnmappableCharacter(CodingErrorAction.REPORT)
    return try {
        decoder.decode(ByteBuffer.wrap(out.toByteArray())).toString()
    } catch (_: CharacterCodingException) {
        null
    }
}

private fun hexDigit(c: Char): Int? = when (c) {
    in '0'..'9' -> c - '0'
    in 'a'..'f' -> c - 'a' + 10
    in 'A'..'F' -> c - 'A' + 10
    else -> null
}

private fun isValidAddress(addr: String): Boolean {
    if (addr.isEmpty()) return false
    val hostPart: String
    val portPart: String
    if (addr.startsWith("[")) {
        val close = addr.indexOf(']')
        if (close <= 1) return false
        if (close + 1 >= addr.length || addr[close + 1] != ':') return false
        hostPart = addr.substring(1, close)
        portPart = addr.substring(close + 2)
        if (!isValidIpv6Literal(hostPart)) return false
    } else {
        val colon = addr.indexOf(':')
        if (colon <= 0) return false
        if (addr.lastIndexOf(':') != colon) return false
        hostPart = addr.substring(0, colon)
        portPart = addr.substring(colon + 1)
        if (!isValidHostnameOrIpv4(hostPart)) return false
    }
    if (!isValidPort(portPart)) return false
    return true
}

private fun isHexDigitChar(c: Char): Boolean =
    c in '0'..'9' || c in 'a'..'f' || c in 'A'..'F'

private fun isAsciiLetterOrDigit(c: Char): Boolean =
    c in 'a'..'z' || c in 'A'..'Z' || c in '0'..'9'

private fun isValidHostnameOrIpv4(host: String): Boolean {
    if (host.isEmpty() || host.length > 253) return false
    if (hasWhitespaceOrControl(host)) return false
    if (host.any { !(isAsciiLetterOrDigit(it) || it == '-' || it == '.') }) return false
    val labels = host.split('.')
    if (labels.any { it.isEmpty() || it.length > 63 }) return false
    if (labels.any { !isAsciiLetterOrDigit(it.first()) || !isAsciiLetterOrDigit(it.last()) }) return false
    // If every label is numeric, require a strict dotted-quad IPv4 literal.
    if (labels.all { label -> label.all { it in '0'..'9' } }) {
        if (labels.size != 4) return false
        for (label in labels) {
            if (label.length > 3) return false
            if (label.length > 1 && label.startsWith('0')) return false
            val value = label.toIntOrNull() ?: return false
            if (value !in 0..255) return false
        }
    }
    return true
}

private fun isValidIpv6Literal(hostPart: String): Boolean {
    if (hostPart.isEmpty() || hostPart.contains('%') || hostPart.length > 45) return false
    if (hasWhitespaceOrControl(hostPart)) return false
    if (hostPart.any { !(it == ':' || it == '.' || isHexDigitChar(it)) }) return false
    if (!hostPart.contains(':')) return false
    return try {
        // Contains ':' and only IPv6 literal characters, so InetAddress parses
        // it as a numeric literal and never performs a DNS lookup.
        InetAddress.getByName(hostPart) is Inet6Address
    } catch (_: Exception) {
        false
    }
}

private fun hasWhitespaceOrControl(value: String): Boolean =
    value.any { it.isWhitespace() || it.isISOControl() }

private fun isValidPort(port: String): Boolean {
    if (!PORT_DIGITS.matches(port)) return false
    val number = port.toIntOrNull() ?: return false
    return number in 1..65535
}
