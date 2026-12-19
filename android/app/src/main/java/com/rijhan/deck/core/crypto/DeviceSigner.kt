package com.rijhan.deck.core.crypto

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.IOException
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.PrivateKey
import java.security.SecureRandom
import java.security.Signature
import java.security.spec.ECGenParameterSpec

/** Device identity key used for pairing and session authentication. */
interface DeviceSigner {
    /** X.509 SubjectPublicKeyInfo DER of the device public key. */
    @Throws(IOException::class)
    fun publicKeySpki(): ByteArray

    /** SHA-256 ECDSA signature over [message], ASN.1 DER encoded. */
    @Throws(IOException::class)
    fun sign(message: ByteArray): ByteArray
}

/**
 * Hardware-backed device signer using an Android Keystore EC P-256 key.
 * The private key is generated in Keystore and never leaves it.
 */
class AndroidDeviceSigner(
    @Suppress("UNUSED_PARAMETER") context: Context,
    private val alias: String = DEFAULT_ALIAS,
) : DeviceSigner {
    private val lock = Any()
    private val keyStore: KeyStore by lazy(LazyThreadSafetyMode.SYNCHRONIZED) {
        KeyStore.getInstance(ANDROID_KEYSTORE).apply { load(null) }
    }

    @Throws(IOException::class)
    override fun publicKeySpki(): ByteArray = synchronized(lock) {
        loadOrCreateLocked().second
    }

    @Throws(IOException::class)
    override fun sign(message: ByteArray): ByteArray = synchronized(lock) {
        val privateKey = loadOrCreateLocked().first
        try {
            val signer = Signature.getInstance(SIGNATURE_ALGORITHM)
            signer.initSign(privateKey, SecureRandom())
            signer.update(message)
            signer.sign()
        } catch (e: Exception) {
            throw IOException("Device signing failed", e)
        }
    }

    /** Deletes the device key; the next call generates a fresh key pair. */
    @Throws(IOException::class)
    fun reset() {
        synchronized(lock) {
            try {
                val store = keyStoreOrThrow()
                if (store.containsAlias(alias)) {
                    store.deleteEntry(alias)
                }
            } catch (e: IOException) {
                throw e
            } catch (e: Exception) {
                throw IOException("Could not reset device key", e)
            }
        }
    }

    private fun loadOrCreateLocked(): Pair<PrivateKey, ByteArray> {
        val store = keyStoreOrThrow()
        try {
            if (!store.containsAlias(alias)) {
                generateKeyLocked()
            }
            val entry = store.getEntry(alias, null) as? KeyStore.PrivateKeyEntry
                ?: throw IOException("Device key unavailable")
            val publicKey = entry.certificate?.publicKey?.encoded
                ?: throw IOException("Device public key unavailable")
            return entry.privateKey to publicKey
        } catch (e: IOException) {
            throw e
        } catch (e: Exception) {
            throw IOException("Device key unavailable", e)
        }
    }

    private fun generateKeyLocked() {
        val generator = KeyPairGenerator.getInstance(KeyProperties.KEY_ALGORITHM_EC, ANDROID_KEYSTORE)
        val spec = KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_SIGN)
            .setDigests(KeyProperties.DIGEST_SHA256)
            .setAlgorithmParameterSpec(ECGenParameterSpec(CURVE))
            .build()
        generator.initialize(spec)
        generator.generateKeyPair()
    }

    private fun keyStoreOrThrow(): KeyStore {
        return try {
            keyStore
        } catch (e: Exception) {
            throw IOException("Keystore unavailable", e)
        }
    }

    companion object {
        const val DEFAULT_ALIAS = "deck_device_key"
        private const val ANDROID_KEYSTORE = "AndroidKeyStore"
        private const val CURVE = "secp256r1"
        private const val SIGNATURE_ALGORITHM = "SHA256withECDSA"
    }
}
