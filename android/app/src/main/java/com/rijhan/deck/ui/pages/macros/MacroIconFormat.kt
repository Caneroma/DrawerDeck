package com.rijhan.deck.ui.pages.macros

import kotlin.math.roundToInt

/** Icon hashes from the PC are 16 hex characters. Anything else is never used as a file name. */
fun isMacroIconHash(hash: String): Boolean =
    hash.length == 16 && hash.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }

/** Size of a site icon in dp for a key of [keySizeDp]: about 44 percent of the key edge. */
fun macroIconImageDp(keySizeDp: Int): Int = (keySizeDp * 0.44).roundToInt().coerceAtLeast(8)

/** The power-of-two sample size that keeps the longer side at or under [maxPx]. */
fun macroIconSampleSize(width: Int, height: Int, maxPx: Int): Int {
    val longer = maxOf(width, height)
    var sample = 1
    while (longer > maxPx * sample) sample *= 2
    return sample
}

private val PNG_SIGNATURE = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A)
private const val ICO_HEADER_BYTES = 6
private const val ICO_ENTRY_BYTES = 16

/**
 * The largest PNG entry of an ICO file, or null when the bytes are not an ICO file or hold no PNG
 * entry. Bitmap entries are not converted, because the platform decoder does not read ICO. Such an
 * icon shows its symbol instead.
 */
fun icoPngEntry(bytes: ByteArray): ByteArray? {
    if (bytes.size < ICO_HEADER_BYTES) return null
    if (u16(bytes, 0) != 0 || u16(bytes, 2) != 1) return null
    val count = u16(bytes, 4)
    var best: ByteArray? = null
    var bestWidth = -1
    for (index in 0 until count) {
        val entry = ICO_HEADER_BYTES + index * ICO_ENTRY_BYTES
        if (entry + ICO_ENTRY_BYTES > bytes.size) break
        val width = (bytes[entry].toInt() and 0xFF).let { if (it == 0) 256 else it }
        val size = u32(bytes, entry + 8)
        val offset = u32(bytes, entry + 12)
        if (size <= 0 || offset + size > bytes.size) continue
        val start = offset.toInt()
        if (!bytes.hasPrefixAt(PNG_SIGNATURE, start)) continue
        if (width > bestWidth) {
            best = bytes.copyOfRange(start, (offset + size).toInt())
            bestWidth = width
        }
    }
    return best
}

private fun u16(bytes: ByteArray, at: Int): Int =
    (bytes[at].toInt() and 0xFF) or ((bytes[at + 1].toInt() and 0xFF) shl 8)

private fun u32(bytes: ByteArray, at: Int): Long =
    u16(bytes, at).toLong() or (u16(bytes, at + 2).toLong() shl 16)

private fun ByteArray.hasPrefixAt(prefix: ByteArray, at: Int): Boolean {
    if (at < 0 || at + prefix.size > size) return false
    return prefix.indices.all { this[at + it] == prefix[it] }
}
