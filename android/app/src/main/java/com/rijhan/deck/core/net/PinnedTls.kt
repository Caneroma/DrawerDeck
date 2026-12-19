package com.rijhan.deck.core.net

import okhttp3.OkHttpClient
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import java.util.concurrent.TimeUnit
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManager
import javax.net.ssl.X509TrustManager

private val PIN_PATTERN = Regex("[0-9a-f]{64}")

private fun normalizePin(fingerprintHex: String): String {
    val normalized = fingerprintHex.lowercase()
    require(PIN_PATTERN.matches(normalized)) { "Invalid certificate fingerprint" }
    return normalized
}

/** Lower-case SHA-256 hex of the leaf (first) certificate's DER encoding. */
@Throws(CertificateException::class)
fun leafFingerprintHex(chain: Array<X509Certificate>): String {
    if (chain.isEmpty()) throw CertificateException("Empty certificate chain")
    val leaf = chain[0]
    val digest = MessageDigest.getInstance("SHA-256").digest(leaf.encoded)
    return Signing.hex(digest)
}

/**
 * Trusts only the self-signed server certificate whose SHA-256 leaf
 * fingerprint matches the pinned value from the pairing QR or stored host.
 */
class PinnedTrustManager(fingerprintHex: String) : X509TrustManager {
    private val expectedPin: String = normalizePin(fingerprintHex)

    @Throws(CertificateException::class)
    override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        if (chain.isNullOrEmpty()) throw CertificateException("Empty certificate chain")
        val certificates = chain.filterNotNull().toTypedArray()
        if (certificates.isEmpty()) throw CertificateException("Empty certificate chain")
        val presentedPin = leafFingerprintHex(certificates)
        val matches = MessageDigest.isEqual(
            presentedPin.toByteArray(Charsets.UTF_8),
            expectedPin.toByteArray(Charsets.UTF_8),
        )
        if (!matches) throw CertificateException("Server certificate does not match pinned fingerprint")
    }

    @Throws(CertificateException::class)
    override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {
        throw CertificateException("Client certificates not used")
    }

    override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
}

/**
 * Builds an OkHttp client that trusts only the pinned certificate.
 *
 * Hostname verification is intentionally bypassed ONLY because the host
 * certificate is self-signed and authenticates by its exact SHA-256 leaf
 * fingerprint in [PinnedTrustManager] before the TLS handshake completes.
 */
fun pinnedOkHttpClient(fingerprintHex: String): OkHttpClient {
    val trustManager = PinnedTrustManager(fingerprintHex)
    val sslContext = SSLContext.getInstance("TLS")
    sslContext.init(null, arrayOf<TrustManager>(trustManager), null)

    return OkHttpClient.Builder()
        .sslSocketFactory(sslContext.socketFactory, trustManager)
        .hostnameVerifier { _, _ -> true }
        .connectTimeout(5, TimeUnit.SECONDS)
        // 0 disables the read timeout, as required for long-lived WebSockets.
        // DeckConnection's per-attempt watchdog bounds TLS/WebSocket setup and
        // handshake phases instead.
        .readTimeout(0, TimeUnit.MILLISECONDS)
        .writeTimeout(10, TimeUnit.SECONDS)
        .retryOnConnectionFailure(false)
        .build()
}
