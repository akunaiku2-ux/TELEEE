package io.github.akunaiku2ux.teleee.platform

import android.content.Context
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Master-key wrapping with Android Keystore (BAB 7.2, UI-HC-10/UI-HC-24).
 *
 * A random 32-byte master key is generated once, encrypted with a
 * non-exportable AES-256-GCM Keystore key (StrongBox when available, TEE
 * fallback) and only the wrapped blob (IV || ciphertext) is stored in
 * private files. The wrapping key does NOT require user authentication, so
 * background workers can unwrap later; the optional app lock is a separate
 * UI gate and never changes this key's usability.
 */
class KeystoreManager(context: Context) {
    private val wrappedFile = File(context.filesDir, "master_key_wrapped.bin")

    fun hasWrappedKey(): Boolean = wrappedFile.isFile && wrappedFile.length() > 0L

    /**
     * Creates the wrapped master key on first use and verifies it can be
     * unwrapped again. Returns false on any Keystore failure; callers must
     * show the recovery guidance instead of deleting catalog data.
     */
    fun ensureWrappedMasterKey(): Boolean {
        return try {
            if (hasWrappedKey()) {
                val unwrapped = unwrapMasterKey()
                val verified = unwrapped != null
                unwrapped?.fill(0)
                verified
            } else {
                val masterKey = ByteArray(MASTER_KEY_BYTES).also { SecureRandom().nextBytes(it) }
                try {
                    val cipher = Cipher.getInstance(TRANSFORMATION)
                    cipher.init(Cipher.ENCRYPT_MODE, wrappingKey())
                    val wrapped = cipher.doFinal(masterKey)
                    // Atomic publish: a crash mid-write must not leave a
                    // corrupt blob that bricks every later unwrap attempt.
                    val tmpFile = File(wrappedFile.parentFile, wrappedFile.name + ".tmp")
                    try {
                        tmpFile.writeBytes(cipher.iv + wrapped)
                        if (!tmpFile.renameTo(wrappedFile)) return false
                    } finally {
                        if (tmpFile.exists()) tmpFile.delete()
                    }
                    true
                } finally {
                    masterKey.fill(0)
                }
            }
        } catch (t: Throwable) {
            false
        }
    }

    private fun unwrapMasterKey(): ByteArray? {
        if (!hasWrappedKey()) return null
        val blob = wrappedFile.readBytes()
        if (blob.size <= GCM_IV_BYTES) return null
        val iv = blob.copyOfRange(0, GCM_IV_BYTES)
        val ciphertext = blob.copyOfRange(GCM_IV_BYTES, blob.size)
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, wrappingKey(), GCMParameterSpec(GCM_TAG_BITS, iv))
        return cipher.doFinal(ciphertext)
    }

    private fun wrappingKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keyStore.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        try {
            val builder = baseSpec()
            // StrongBox requires API 28+; below that the TEE-backed fallback
            // below applies directly (lint NewApi guard + runtime safety).
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                builder.setIsStrongBoxBacked(true)
            }
            val spec = builder.build()
            generator.init(spec)
            return generator.generateKey()
        } catch (t: Throwable) {
            // StrongBox unavailable (device without it, quota, or OEM error):
            // fall back to the TEE-backed key with the same alias.
            val spec = baseSpec().build()
            generator.init(spec)
            return generator.generateKey()
        }
    }

    private fun baseSpec(): KeyGenParameterSpec.Builder =
        KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)

    private companion object {
        const val KEY_ALIAS = "teleee_master_key_v1"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val MASTER_KEY_BYTES = 32
        const val GCM_IV_BYTES = 12
        const val GCM_TAG_BITS = 128
    }
}
