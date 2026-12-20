package com.rijhan.deck.core.update

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class AppVersionTest {
    @Test
    fun parsesPlainAndVPrefixedVersions() {
        assertEquals(AppVersion(1, 2, 0), AppVersion.parse("1.2.0"))
        assertEquals(AppVersion(1, 2, 0), AppVersion.parse("v1.2.0"))
        assertEquals(AppVersion(0, 1, 0), AppVersion.parse(" 0.1.0 "))
    }

    @Test
    fun rejectsPreReleaseSuffixesAndMalformedText() {
        assertNull(AppVersion.parse("1.2.0-rc1"))
        assertNull(AppVersion.parse("1.2"))
        assertNull(AppVersion.parse("1.2.0.4"))
        assertNull(AppVersion.parse(""))
        assertNull(AppVersion.parse("Unavailable"))
        assertNull(AppVersion.parse("1.2.0+build"))
    }

    @Test
    fun comparesNumerically() {
        assertTrue(AppVersion(1, 10, 0) > AppVersion(1, 9, 9))
        assertTrue(AppVersion(2, 0, 0) > AppVersion(1, 99, 99))
        assertTrue(AppVersion(0, 1, 1) > AppVersion(0, 1, 0))
        assertEquals(0, AppVersion(0, 1, 0).compareTo(AppVersion(0, 1, 0)))
    }

    @Test
    fun printsAsPlainVersion() {
        assertEquals("1.2.0", AppVersion(1, 2, 0).toString())
    }
}
