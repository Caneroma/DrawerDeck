package com.rijhan.deck.core.update

import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class UpdateCheckTest {
    private val current = AppVersion(0, 1, 0)
    private val repo = "Caneroma/deck"

    private class FakeHttp(private val reply: HttpReply) : ReleaseHttp {
        val urls = mutableListOf<String>()
        override suspend fun getLatestRelease(url: String): HttpReply {
            urls += url
            return reply
        }
    }

    private fun release(tag: String) =
        """{"tag_name":"$tag","draft":false,"prerelease":false,"body":"Notes."}"""

    @Test
    fun newerReleaseIsAvailable() = runBlocking {
        val http = FakeHttp(HttpReply.Body(release("v1.2.0")))
        val result = checkForUpdates(http, repo, current)
        assertTrue(result is CheckResult.Available)
        assertEquals(AppVersion(1, 2, 0), (result as CheckResult.Available).release.version)
        assertEquals(listOf("https://api.github.com/repos/Caneroma/deck/releases/latest"), http.urls)
    }

    @Test
    fun sameOrOlderReleaseIsUpToDate() = runBlocking {
        assertEquals(
            CheckResult.UpToDate,
            checkForUpdates(FakeHttp(HttpReply.Body(release("v0.1.0"))), repo, current),
        )
        assertEquals(
            CheckResult.UpToDate,
            checkForUpdates(FakeHttp(HttpReply.Body(release("v0.0.9"))), repo, current),
        )
    }

    @Test
    fun transportFailureIsFailed() = runBlocking {
        assertEquals(CheckResult.Failed, checkForUpdates(FakeHttp(HttpReply.Failed), repo, current))
    }

    @Test
    fun unreadableBodyIsFailed() = runBlocking {
        assertEquals(
            CheckResult.Failed,
            checkForUpdates(FakeHttp(HttpReply.Body("<html>oops</html>")), repo, current),
        )
    }

    @Test
    fun draftOrPreReleaseIsNotAnUpdate() = runBlocking {
        val prerelease = """{"tag_name":"v9.0.0","prerelease":true,"body":""}"""
        assertEquals(
            CheckResult.Failed,
            checkForUpdates(FakeHttp(HttpReply.Body(prerelease)), repo, current),
        )
    }

    @Test
    fun badRepoNeverCallsTheNetwork() = runBlocking {
        val http = FakeHttp(HttpReply.Body(release("v1.2.0")))
        assertEquals(CheckResult.Failed, checkForUpdates(http, "not a repo", current))
        assertTrue(http.urls.isEmpty())
    }
}
