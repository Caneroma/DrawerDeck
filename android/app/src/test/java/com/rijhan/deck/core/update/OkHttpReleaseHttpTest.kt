package com.rijhan.deck.core.update

import okio.Buffer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class OkHttpReleaseHttpTest {
    @Test
    fun smallAnswerIsReadWhole() {
        val source = Buffer().writeUtf8("""{"tag_name":"v1.2.0"}""")
        assertEquals("""{"tag_name":"v1.2.0"}""", OkHttpReleaseHttp.readCapped(source))
    }

    @Test
    fun answerAtTheCapIsKept() {
        val text = "a".repeat(RELEASE_RESPONSE_MAX_BYTES.toInt())
        assertEquals(text, OkHttpReleaseHttp.readCapped(Buffer().writeUtf8(text)))
    }

    @Test
    fun answerOverTheCapIsRefused() {
        val text = "a".repeat(RELEASE_RESPONSE_MAX_BYTES.toInt() + 1)
        assertNull(OkHttpReleaseHttp.readCapped(Buffer().writeUtf8(text)))
    }

    @Test
    fun defaultClientDoesNotFollowRedirects() {
        val client = OkHttpReleaseHttp.defaultClient()
        assertEquals(false, client.followRedirects)
        assertEquals(false, client.followSslRedirects)
        assertEquals(10_000, client.callTimeoutMillis)
    }
}
