package com.rijhan.deck.ui.pages.macros

/** The bytes of site icons, by icon hash. The app keeps them in the cache folder. */
interface MacroIconByteStore {
    fun read(hash: String): ByteArray?
    fun write(hash: String, bytes: ByteArray)
}

/**
 * Site icons decoded once per icon hash: memory first, then the byte store, then the PC. Bytes that
 * cannot be decoded are not stored and are not asked for again this session. A failed fetch gives
 * null and is asked for again the next time. Blocking reads and decodes belong on a worker thread.
 */
class MacroIconCache<T : Any>(
    private val memoryLimit: Int,
    private val store: MacroIconByteStore,
    private val decode: (ByteArray) -> T?,
) {
    private val memory = object : LinkedHashMap<String, T>(16, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, T>?): Boolean =
            size > memoryLimit
    }
    private val undecodable = mutableSetOf<String>()

    @Synchronized
    fun peek(hash: String): T? = memory[hash]

    /**
     * The decoded icon for [hash], or null. [fetch] asks the PC for the bytes, and runs only when the
     * icon is in neither the memory nor the byte store.
     */
    suspend fun load(hash: String, fetch: suspend () -> ByteArray?): T? {
        if (!isMacroIconHash(hash)) return null
        peek(hash)?.let { return it }
        if (isUndecodable(hash)) return null
        val stored = store.read(hash)
        val data = stored ?: fetch() ?: return null
        val image = decode(data)
        if (image == null) {
            markUndecodable(hash)
            return null
        }
        if (stored == null) store.write(hash, data)
        remember(hash, image)
        return image
    }

    @Synchronized
    private fun isUndecodable(hash: String): Boolean = hash in undecodable

    @Synchronized
    private fun markUndecodable(hash: String) {
        undecodable += hash
    }

    @Synchronized
    private fun remember(hash: String, image: T) {
        memory[hash] = image
    }
}
