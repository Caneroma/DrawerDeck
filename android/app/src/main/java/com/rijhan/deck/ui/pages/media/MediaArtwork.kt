package com.rijhan.deck.ui.pages.media

import android.graphics.BitmapFactory
import androidx.compose.animation.Crossfade
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.dp
import com.rijhan.deck.R
import com.rijhan.deck.ui.theme.DeckMotion
import com.rijhan.deck.ui.theme.toFiniteSpec
import com.rijhan.deck.ui.theme.DeckBackground
import com.rijhan.deck.ui.theme.DeckHairline
import com.rijhan.deck.ui.theme.DeckMuted
import com.rijhan.deck.ui.theme.DeckShapes
import com.rijhan.deck.ui.theme.DeckSurfaceRaised

/** Decoded artwork bitmaps kept on the phone, one per artwork id. */
const val MEDIA_BITMAP_CACHE_SIZE = 8

/** Longest side of a decoded artwork bitmap. Artwork is shown at most about 360 dp square. */
const val MEDIA_ARTWORK_MAX_PX = 512

private val ArtworkShadow = 14.dp
private val PlaceholderGlyph = 56.dp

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

/**
 * Rounded artwork tile with a soft shadow. A music glyph on the raised surface shows while there
 * is no bitmap. The bitmap cross-fades in, and snaps when reduced motion is on.
 */
@Composable
fun MediaArtworkTile(
    bitmap: ImageBitmap?,
    description: String,
    modifier: Modifier = Modifier,
    dimmed: Boolean = false,
) {
    val reduceMotion = rememberMediaReduceMotion()
    val tileAlpha = if (dimmed) 0.5f else 1f
    Box(
        modifier = modifier
            .shadow(
                elevation = ArtworkShadow,
                shape = DeckShapes.tile,
                ambientColor = DeckBackground,
                spotColor = DeckBackground,
            )
            .clip(DeckShapes.tile)
            .border(1.dp, DeckHairline, DeckShapes.tile)
            .background(DeckSurfaceRaised, DeckShapes.tile),
    ) {
        Crossfade(
            targetState = bitmap,
            modifier = Modifier.fillMaxSize(),
            animationSpec = DeckMotion.resolve(DeckMotion.fade, reduceMotion).toFiniteSpec(),
            label = "mediaArtwork",
        ) { shown ->
            if (shown != null) {
                Image(
                    bitmap = shown,
                    contentDescription = description,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier.fillMaxSize().alpha(tileAlpha),
                )
            } else {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Icon(
                        painter = painterResource(R.drawable.ic_media_music),
                        contentDescription = null,
                        tint = DeckMuted.copy(alpha = tileAlpha),
                        modifier = Modifier.size(PlaceholderGlyph),
                    )
                }
            }
        }
    }
}

/**
 * Artwork for [artworkId]. Shows the placeholder while loading, when there is no id, and when
 * the request fails. The request never blocks the controls.
 */
@Composable
fun MediaArtwork(
    artworkId: String,
    loadArtwork: suspend (String) -> ByteArray?,
    description: String,
    modifier: Modifier = Modifier,
    dimmed: Boolean = false,
) {
    val bitmap by produceState<ImageBitmap?>(initialValue = null, key1 = artworkId) {
        value = null
        if (artworkId.isEmpty()) return@produceState
        val cached = MediaBitmapCache.get(artworkId)
        if (cached != null) {
            value = cached
            return@produceState
        }
        val decoded = loadArtwork(artworkId)?.let { bytes -> decodeMediaArtwork(bytes) }
        if (decoded != null) {
            MediaBitmapCache.put(artworkId, decoded)
            value = decoded
        }
    }
    MediaArtworkTile(bitmap = bitmap, description = description, modifier = modifier, dimmed = dimmed)
}
