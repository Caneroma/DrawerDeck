package com.rijhan.deck.core.net

import java.nio.charset.StandardCharsets
import java.util.Base64

/** Canonical signing transcripts and encodings from spec §5.2. */
object Signing {
    private const val HEX_DIGITS = "0123456789abcdef"

    fun pairingSigningBytes(
        token: String,
        serverNonce: ByteArray,
        publicKeySpki: ByteArray,
    ): ByteArray {
        val transcript = "deck-pair-v1\n$token\n${hex(serverNonce)}\n${base64UrlNoPad(publicKeySpki)}"
        return transcript.toByteArray(StandardCharsets.UTF_8)
    }

    fun authSigningBytes(
        deviceId: String,
        serverNonce: ByteArray,
        clientNonce: ByteArray,
    ): ByteArray {
        val transcript = "deck-auth-v1\n$deviceId\n${hex(serverNonce)}\n${hex(clientNonce)}"
        return transcript.toByteArray(StandardCharsets.UTF_8)
    }

    fun hex(bytes: ByteArray): String {
        val chars = CharArray(bytes.size * 2)
        for (index in bytes.indices) {
            val value = bytes[index].toInt() and 0xff
            chars[index * 2] = HEX_DIGITS[value ushr 4]
            chars[index * 2 + 1] = HEX_DIGITS[value and 0x0f]
        }
        return String(chars)
    }

    fun base64UrlNoPad(bytes: ByteArray): String =
        Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
}
