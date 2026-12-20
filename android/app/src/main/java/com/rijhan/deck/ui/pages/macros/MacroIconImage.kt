package com.rijhan.deck.ui.pages.macros

import android.content.Context
import android.graphics.BitmapFactory
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import java.io.File

/** Longest side of a decoded site icon. Icons are shown at about 44 percent of a key, so 128 is plenty. */
const val MACRO_ICON_MAX_PX = 128

/** Decoded icons kept in memory for the whole app. */
private const val MACRO_ICON_MEMORY_LIMIT = 64

/**
 * Decodes site icon bytes, downsampled to at most [MACRO_ICON_MAX_PX]. The platform decodes PNG,
 * JPEG, GIF and WebP; ICO files are read through their PNG entry. Returns null for anything else.
 * Blocking work: call it off the main thread.
 */
fun decodeMacroIcon(bytes: ByteArray): ImageBitmap? {
    return try {
        val source = icoPngEntry(bytes) ?: bytes
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(source, 0, source.size, bounds)
        if (bounds.outWidth <= 0 || bounds.outHeight <= 0) return null
        val options = BitmapFactory.Options().apply {
            inSampleSize = macroIconSampleSize(bounds.outWidth, bounds.outHeight, MACRO_ICON_MAX_PX)
        }
        BitmapFactory.decodeByteArray(source, 0, source.size, options)?.asImageBitmap()
    } catch (_: Exception) {
        null
    }
}

/** Site icon bytes in the app's cache folder, one file per icon hash. Failures are silent. */
class MacroIconFiles(private val dir: File) : MacroIconByteStore {
    override fun read(hash: String): ByteArray? = try {
        File(dir, "$hash.bin").takeIf { it.isFile }?.readBytes()
    } catch (_: Exception) {
        null
    }

    override fun write(hash: String, bytes: ByteArray) {
        try {
            dir.mkdirs()
            // Written beside the target and renamed, so a cut-off write never leaves a short file behind.
            val temp = File(dir, "$hash.tmp")
            temp.writeBytes(bytes)
            if (!temp.renameTo(File(dir, "$hash.bin"))) temp.delete()
        } catch (_: Exception) {
            // The cache is best effort. The icon is fetched again next time.
        }
    }
}

/** The app's site icon cache. One memory cache is shared by every macro key. */
object MacroIcons {
    private var cache: MacroIconCache<ImageBitmap>? = null

    @Synchronized
    fun cacheFor(context: Context): MacroIconCache<ImageBitmap> =
        cache ?: MacroIconCache(
            memoryLimit = MACRO_ICON_MEMORY_LIMIT,
            store = MacroIconFiles(File(context.cacheDir, "macro-icons")),
            decode = ::decodeMacroIcon,
        ).also { cache = it }
}
