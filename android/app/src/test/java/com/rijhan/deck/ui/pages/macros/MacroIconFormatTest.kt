package com.rijhan.deck.ui.pages.macros

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class MacroIconFormatTest {
    private val png = byteArrayOf(
        0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4,
    )

    /** One ICO entry whose data is [data], stored at offset 22 after the 6-byte header and 16-byte entry. */
    private fun ico(width: Int, data: ByteArray, type: Int = 1): ByteArray {
        val header = byteArrayOf(0, 0, type.toByte(), 0, 1, 0)
        val entry = byteArrayOf(
            width.toByte(), width.toByte(), 0, 0, 1, 0, 32, 0,
            data.size.toByte(), (data.size shr 8).toByte(), 0, 0,
            22, 0, 0, 0,
        )
        return header + entry + data
    }

    @Test
    fun hashesAreSixteenHexCharacters() {
        assertTrue(isMacroIconHash("0123456789abcdef"))
        assertTrue(isMacroIconHash("ABCDEF0123456789"))
        assertFalse(isMacroIconHash("0123456789abcde"))
        assertFalse(isMacroIconHash("0123456789abcdeff"))
        assertFalse(isMacroIconHash("../../etc/passwd"))
        assertFalse(isMacroIconHash(""))
    }

    @Test
    fun imageIsAboutFortyFourPercentOfTheKey() {
        assertEquals(44, macroIconImageDp(100))
        assertEquals(37, macroIconImageDp(84))
        assertEquals(53, macroIconImageDp(120))
    }

    @Test
    fun sampleSizeKeepsTheLongerSideAtMost128() {
        assertEquals(1, macroIconSampleSize(100, 100, 128))
        assertEquals(2, macroIconSampleSize(256, 200, 128))
        assertEquals(8, macroIconSampleSize(1000, 600, 128))
        assertEquals(1, macroIconSampleSize(0, 0, 128))
    }

    @Test
    fun icoFileGivesItsPngEntry() {
        val entry = ico(16, png)
        assertTrue(icoPngEntry(entry)!!.contentEquals(png))
    }

    @Test
    fun icoWithOnlyBitmapEntriesGivesNull() {
        val bmp = byteArrayOf(40, 0, 0, 0, 1, 2, 3, 4)
        assertNull(icoPngEntry(ico(16, bmp)))
    }

    @Test
    fun notAnIcoFileGivesNull() {
        assertNull(icoPngEntry(png))
        assertNull(icoPngEntry(ico(16, png, type = 2)))
        assertNull(icoPngEntry(byteArrayOf(1, 2, 3)))
    }

    @Test
    fun truncatedIcoEntryIsIgnored() {
        val entry = ico(16, png)
        assertNull(icoPngEntry(entry.copyOf(entry.size - 2)))
    }
}
