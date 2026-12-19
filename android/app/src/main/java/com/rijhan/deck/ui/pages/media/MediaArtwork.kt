package com.rijhan.deck.ui.pages.media

import android.graphics.BitmapFactory
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap

/** Decoded artwork bitmaps kept on the phone, one per artwork id. */
const val MEDIA_BITMAP_CACHE_SIZE = 8

/** Longest side of a decoded artwork bitmap. Artwork is shown at most about 360 dp square. */
const val MEDIA_ARTWORK_MAX_PX = 512

/** Least recently used cache of decoded artwork, shared by every Media page composition. */
object MediaBitmapCache {
    private val entries = object : LinkedHashMap<String, ImageBitmap>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, ImageBitmap>?): Boolean =
            size > MEDIA_BITMAP_CACHE_SIZE
    }

    @Synchronized
    fun get(artworkId: String): ImageBitmap? = entries[artworkId]

    @Synchronized
    fun put(artworkId: String, bitmap: ImageBitmap) {
        entries[artworkId] = bitmap
    }
}

/**
 * Decodes artwork bytes, downsampled so the longer side is at most [MEDIA_ARTWORK_MAX_PX].
 * Blocking work: call it off the main thread. Returns null for bytes the platform cannot
 * decode (for example GIF), so the caller keeps its placeholder.
 */
fun decodeMediaArtwork(bytes: ByteArray): ImageBitmap? {
    return try {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val options = BitmapFactory.Options().apply {
            inSampleSize = artworkSampleSize(bounds.outWidth, bounds.outHeight, MEDIA_ARTWORK_MAX_PX)
        }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)?.asImageBitmap()
    } catch (_: Exception) {
        null
    }
}
