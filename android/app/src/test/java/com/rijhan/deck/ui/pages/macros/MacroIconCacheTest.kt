package com.rijhan.deck.ui.pages.macros

import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class MacroIconCacheTest {
    private class FakeStore : MacroIconByteStore {
        val files = mutableMapOf<String, ByteArray>()
        val writes = mutableListOf<String>()

        override fun read(hash: String): ByteArray? = files[hash]

        override fun write(hash: String, bytes: ByteArray) {
            writes += hash
            files[hash] = bytes
        }
    }

    /** Bytes starting with "img" decode to their text; anything else cannot be decoded. */
    private fun decode(bytes: ByteArray): String? =
        String(bytes, Charsets.UTF_8).takeIf { it.startsWith("img") }

    private val hash = "0123456789abcdef"

    @Test
    fun anInvalidHashIsNeverFetchedOrStored() = runTest {
        val store = FakeStore()
        val cache = MacroIconCache(2, store, ::decode)
        var fetches = 0

        assertNull(cache.load("../evil") { fetches++; "img".toByteArray() })

        assertEquals(0, fetches)
        assertEquals(emptyList<String>(), store.writes)
    }

    @Test
    fun aFetchedIconIsDecodedStoredOnDiskAndKeptInMemory() = runTest {
        val store = FakeStore()
        val cache = MacroIconCache(2, store, ::decode)
        var fetches = 0

        assertEquals("img-a", cache.load(hash) { fetches++; "img-a".toByteArray() })
        assertEquals("img-a", cache.load(hash) { fetches++; "img-b".toByteArray() })

        assertEquals(1, fetches)
        assertEquals(listOf(hash), store.writes)
        assertEquals("img-a", cache.peek(hash))
    }

    @Test
    fun aDiskCopyIsUsedBeforeTheHostIsAsked() = runTest {
        val store = FakeStore()
        store.files[hash] = "img-disk".toByteArray()
        val cache = MacroIconCache(2, store, ::decode)
        var fetches = 0

        assertEquals("img-disk", cache.load(hash) { fetches++; null })

        assertEquals(0, fetches)
        assertEquals(emptyList<String>(), store.writes)
    }

    @Test
    fun aMemoryEvictionFallsBackToDiskNotToTheHost() = runTest {
        val store = FakeStore()
        val cache = MacroIconCache(2, store, ::decode)
        var fetches = 0
        for (id in listOf("aaaaaaaaaaaaaaaa", "bbbbbbbbbbbbbbbb", "cccccccccccccccc")) {
            cache.load(id) { fetches++; "img-$id".toByteArray() }
        }
        assertEquals(3, fetches)
        assertNull(cache.peek("aaaaaaaaaaaaaaaa"))

        assertEquals("img-aaaaaaaaaaaaaaaa", cache.load("aaaaaaaaaaaaaaaa") { fetches++; null })

        assertEquals(3, fetches)
    }

    @Test
    fun aFailedFetchGivesNullAndIsAskedAgainNextTime() = runTest {
        val store = FakeStore()
        val cache = MacroIconCache(2, store, ::decode)
        var fetches = 0

        assertNull(cache.load(hash) { fetches++; null })
        assertEquals("img", cache.load(hash) { fetches++; "img".toByteArray() })

        assertEquals(2, fetches)
        assertEquals(listOf(hash), store.writes)
    }

    @Test
    fun bytesThatCannotBeDecodedAreNotStoredAndNotAskedForAgain() = runTest {
        val store = FakeStore()
        val cache = MacroIconCache(2, store, ::decode)
        var fetches = 0

        assertNull(cache.load(hash) { fetches++; "bad".toByteArray() })
        assertNull(cache.load(hash) { fetches++; "img".toByteArray() })

        assertEquals(1, fetches)
        assertEquals(emptyList<String>(), store.writes)
    }

    @Test
    fun bytesReadFromDiskKeepTheirExactContent() = runTest {
        val store = FakeStore()
        val data = "img-exact".toByteArray()
        store.files[hash] = data
        val cache = MacroIconCache(2, store) { bytes -> String(bytes, Charsets.UTF_8) }

        assertEquals("img-exact", cache.load(hash) { null })
        assertArrayEquals(data, store.files[hash])
    }
}
