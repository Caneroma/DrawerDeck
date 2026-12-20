package com.rijhan.deck.core.update

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ReleaseInfoTest {
    private val repo = "Caneroma/deck"

    @Test
    fun apiUrlIsTheLatestReleaseEndpointOnly() {
        assertEquals(
            "https://api.github.com/repos/Caneroma/deck/releases/latest",
            releaseApiUrl(repo),
        )
    }

    @Test
    fun malformedRepoHasNoApiUrl() {
        assertNull(releaseApiUrl(""))
        assertNull(releaseApiUrl("Caneroma"))
        assertNull(releaseApiUrl("Caneroma/deck/extra"))
        assertNull(releaseApiUrl("evil.example/../x?y"))
    }

    @Test
    fun onlyHttpsApiUrlsOfTheReleasesPathAreAllowed() {
        assertTrue(isAllowedApiUrl("https://api.github.com/repos/Caneroma/deck/releases/latest"))
        assertFalse(isAllowedApiUrl("http://api.github.com/repos/Caneroma/deck/releases/latest"))
        assertFalse(isAllowedApiUrl("https://github.com/repos/Caneroma/deck/releases/latest"))
        assertFalse(isAllowedApiUrl("https://api.github.com/repos/Caneroma/deck/releases/latest?x=1"))
    }

    @Test
    fun parsesTagNotesAndPageUrl() {
        val json = """{"tag_name":"v1.2.0","draft":false,"prerelease":false,"body":"Faster pairing.\nBetter errors."}"""
        val release = parseLatestRelease(json, repo)!!
        assertEquals(AppVersion(1, 2, 0), release.version)
        assertEquals("Faster pairing.\nBetter errors.", release.notes)
        assertEquals("https://github.com/Caneroma/deck/releases/tag/v1.2.0", release.pageUrl)
    }

    @Test
    fun ignoresDraftsPreReleasesAndUnreadableTags() {
        assertNull(parseLatestRelease("""{"tag_name":"v1.2.0","draft":true,"body":""}""", repo))
        assertNull(parseLatestRelease("""{"tag_name":"v1.2.0","prerelease":true,"body":""}""", repo))
        assertNull(parseLatestRelease("""{"tag_name":"v1.2.0-rc1","body":""}""", repo))
        assertNull(parseLatestRelease("""{"body":"no tag"}""", repo))
        assertNull(parseLatestRelease("""{"tag_name":5}""", repo))
    }

    @Test
    fun rejectsNonJsonAndNonObjectBodies() {
        assertNull(parseLatestRelease("not json", repo))
        assertNull(parseLatestRelease("[1,2,3]", repo))
        assertNull(parseLatestRelease("", repo))
    }

    @Test
    fun clipsNotesToSixHundredCharacters() {
        val body = "a".repeat(700)
        val json = """{"tag_name":"v1.2.0","body":"$body"}"""
        assertEquals(600, parseLatestRelease(json, repo)!!.notes.length)
    }

    @Test
    fun clipNeverSplitsASurrogatePair() {
        val body = "a".repeat(599) + "\uD83D\uDE00" + "tail"
        val notes = clipNotes(body)
        assertEquals(599, notes.length)
        assertFalse(notes.last().isHighSurrogate())
    }

    @Test
    fun missingBodyGivesEmptyNotes() {
        assertEquals("", parseLatestRelease("""{"tag_name":"v1.2.0"}""", repo)!!.notes)
    }
}
