package com.rijhan.deck.core.net

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate

class PinnedTlsTest {
    // SHA-256 of the DER encoding of test-cert.pem (test-only fixture).
    private val fixtureFingerprint = "2bcf60d064e44ec840e6b0a32040ccd480bbf9e079179c92ed111a8e6976a9c5"

    private fun loadFixtureCertificate(): X509Certificate {
        val stream = javaClass.getResourceAsStream("/test-cert.pem")
        assertNotNull("test-cert.pem fixture missing", stream)
        val factory = CertificateFactory.getInstance("X.509")
        return stream!!.use { factory.generateCertificate(ByteArrayInputStream(it.readBytes())) as X509Certificate }
    }

    @Test
    fun leafFingerprintMatchesFixtureDigest() {
        val cert = loadFixtureCertificate()
        val fingerprint = leafFingerprintHex(arrayOf(cert))

        assertEquals(fixtureFingerprint, fingerprint)
        assertTrue(Regex("[0-9a-f]{64}").matches(fingerprint))
    }

    @Test
    fun matchingPinAcceptsServerCertificate() {
        val cert = loadFixtureCertificate()
        val trustManager = PinnedTrustManager(fixtureFingerprint)

        trustManager.checkServerTrusted(arrayOf(cert), "ECDSA")
        trustManager.checkServerTrusted(arrayOf(cert, cert), "UNKNOWN")
        // Uppercase pins are normalized before comparison.
        PinnedTrustManager(fixtureFingerprint.uppercase()).checkServerTrusted(arrayOf(cert), "ECDSA")
    }

    @Test
    fun differentPinThrowsCertificateException() {
        val cert = loadFixtureCertificate()
        val otherPin = "0".repeat(64)
        val trustManager = PinnedTrustManager(otherPin)

        val error = assertThrows(CertificateException::class.java) {
            trustManager.checkServerTrusted(arrayOf(cert), "ECDSA")
        }
        assertNotNull(error.message)

        val oneCharDifferent = fixtureFingerprint.dropLast(1) + "4"
        assertThrows(CertificateException::class.java) {
            PinnedTrustManager(oneCharDifferent).checkServerTrusted(arrayOf(cert), "ECDSA")
        }
    }

    @Test
    fun emptyOrNullChainThrowsCertificateException() {
        val trustManager = PinnedTrustManager(fixtureFingerprint)

        assertThrows(CertificateException::class.java) {
            trustManager.checkServerTrusted(emptyArray(), "ECDSA")
        }
        assertThrows(CertificateException::class.java) {
            trustManager.checkServerTrusted(null, "ECDSA")
        }
        assertThrows(CertificateException::class.java) {
            leafFingerprintHex(emptyArray())
        }
    }

    @Test
    fun clientCertificatesAreRejectedAndNoIssuersAccepted() {
        val cert = loadFixtureCertificate()
        val trustManager = PinnedTrustManager(fixtureFingerprint)

        val error = assertThrows(CertificateException::class.java) {
            trustManager.checkClientTrusted(arrayOf(cert), "ECDSA")
        }
        assertEquals("Client certificates not used", error.message)
        assertEquals(0, trustManager.acceptedIssuers.size)
    }

    @Test
    fun malformedPinsAreRejectedEarly() {
        val malformed = listOf(
            "",
            "abc",
            "0".repeat(63),
            "0".repeat(65),
            "g".repeat(64),
            fixtureFingerprint.dropLast(1) + " ",
            " " + fixtureFingerprint,
            "0x" + fixtureFingerprint.drop(2),
        )
        for (pin in malformed) {
            assertThrows(IllegalArgumentException::class.java) { PinnedTrustManager(pin) }
            assertThrows(IllegalArgumentException::class.java) { pinnedOkHttpClient(pin) }
        }
    }

    @Test
    fun pinnedClientUsesExpectedTimeoutsAndNoRetries() {
        val client = pinnedOkHttpClient(fixtureFingerprint)

        assertEquals(5_000, client.connectTimeoutMillis)
        assertEquals(0, client.readTimeoutMillis)
        assertEquals(10_000, client.writeTimeoutMillis)
        assertFalse(client.retryOnConnectionFailure)
        assertNotNull(client.sslSocketFactory)
        // Hostname verification is intentionally bypassed; the exact leaf
        // pin in PinnedTrustManager authenticates the self-signed host.
        assertTrue(client.hostnameVerifier.verify("arbitrary-host-name.example", null))
    }
}
