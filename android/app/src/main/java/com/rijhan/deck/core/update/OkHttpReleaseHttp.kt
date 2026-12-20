package com.rijhan.deck.core.update

import java.io.IOException
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.OkHttpClient
import okhttp3.Request
import okio.Buffer
import okio.BufferedSource

/** Largest answer read from GitHub. A real latest-release reply is far smaller. */
internal const val RELEASE_RESPONSE_MAX_BYTES = 256 * 1024L

/**
 * [ReleaseHttp] over OkHttp. No cookies, no auth headers, no redirects, a 10 second limit and an
 * answer capped at [RELEASE_RESPONSE_MAX_BYTES]. Any failure is [HttpReply.Failed] and is never logged.
 */
class OkHttpReleaseHttp(
    private val client: OkHttpClient = defaultClient(),
) : ReleaseHttp {
    override suspend fun getLatestRelease(url: String): HttpReply = withContext(Dispatchers.IO) {
        if (!isAllowedApiUrl(url)) return@withContext HttpReply.Failed
        try {
            val request = Request.Builder()
                .url(url)
                .header("Accept", "application/vnd.github+json")
                .header("User-Agent", "OpenDeck-Android")
                .get()
                .build()
            client.newCall(request).execute().use { response ->
                if (!response.isSuccessful) return@use HttpReply.Failed
                val body = response.body ?: return@use HttpReply.Failed
                if (body.contentLength() > RELEASE_RESPONSE_MAX_BYTES) return@use HttpReply.Failed
                val text = readCapped(body.source()) ?: return@use HttpReply.Failed
                HttpReply.Body(text)
            }
        } catch (_: IOException) {
            HttpReply.Failed
        } catch (_: IllegalArgumentException) {
            HttpReply.Failed
        }
    }

    companion object {
        fun defaultClient(): OkHttpClient = OkHttpClient.Builder()
            .followRedirects(false)
            .followSslRedirects(false)
            .connectTimeout(10, TimeUnit.SECONDS)
            .readTimeout(10, TimeUnit.SECONDS)
            .writeTimeout(10, TimeUnit.SECONDS)
            .callTimeout(10, TimeUnit.SECONDS)
            .build()

        /** The whole answer as UTF-8, or null when it is longer than the cap. */
        internal fun readCapped(source: BufferedSource): String? {
            val buffer = Buffer()
            while (true) {
                if (buffer.size > RELEASE_RESPONSE_MAX_BYTES) return null
                if (source.read(buffer, 8192L) == -1L) break
            }
            return if (buffer.size > RELEASE_RESPONSE_MAX_BYTES) null else buffer.readUtf8()
        }
    }
}
