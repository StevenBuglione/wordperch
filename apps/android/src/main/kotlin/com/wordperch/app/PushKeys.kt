package com.wordperch.app

import java.math.BigInteger
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.SecureRandom
import java.security.interfaces.ECPrivateKey
import java.security.interfaces.ECPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.security.spec.ECPoint
import java.security.spec.ECPrivateKeySpec
import java.security.spec.ECPublicKeySpec
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyAgreement
import javax.crypto.Mac
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * This device's Web Push keys and the decryption of messages sent to them (RFC 8291, aes128gcm). The server encrypts
 * each message for these keys alone, so a UnifiedPush distributor carries it without being able to read it.
 */
object PushKeys {
    private val curve: ECParameterSpec = AlgorithmParameters.getInstance("EC").run {
        init(ECGenParameterSpec("secp256r1")); getParameterSpec(ECParameterSpec::class.java)
    }

    fun b64(bytes: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
    fun unb64(text: String): ByteArray = Base64.getUrlDecoder().decode(text.trim().trimEnd('='))

    fun newKeys(): KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1"), SecureRandom()) }.generateKeyPair()
    fun newAuth(): ByteArray = ByteArray(16).also(SecureRandom()::nextBytes)

    fun raw(key: ECPublicKey): ByteArray = byteArrayOf(4) + fixed(key.w.affineX) + fixed(key.w.affineY)
    fun raw(key: ECPrivateKey): ByteArray = fixed(key.s)

    fun keys(publicRaw: ByteArray, privateRaw: ByteArray): KeyPair =
        KeyPair(publicKey(publicRaw), KeyFactory.getInstance("EC").generatePrivate(ECPrivateKeySpec(BigInteger(1, privateRaw), curve)))

    /** A 65-octet P-256 point, checked to lie on the curve: the sender's key comes from outside. */
    fun publicKey(raw: ByteArray): ECPublicKey {
        require(raw.size == 65 && raw[0] == 4.toByte()) { "not an uncompressed P-256 point" }
        val x = BigInteger(1, raw.copyOfRange(1, 33)); val y = BigInteger(1, raw.copyOfRange(33, 65))
        val p = (curve.curve.field as java.security.spec.ECFieldFp).p
        require(x.signum() > 0 && x < p && y.signum() > 0 && y < p) { "point out of range" }
        require(y.modPow(BigInteger.valueOf(2), p) == x.modPow(BigInteger.valueOf(3), p).add(curve.curve.a.multiply(x)).add(curve.curve.b).mod(p)) { "point not on P-256" }
        return KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(ECPoint(x, y), curve)) as ECPublicKey
    }

    /** Opens a message sent to [keys] with secret [auth]; throws when it wasn't sealed for them. */
    fun decrypt(body: ByteArray, keys: KeyPair, auth: ByteArray): ByteArray {
        require(body.size > 21 + 65 + 16) { "too short" }
        val salt = body.copyOfRange(0, 16)
        val idLength = body[20].toInt() and 0xff
        require(idLength == 65) { "bad header" }
        val senderRaw = body.copyOfRange(21, 86)
        val sender = publicKey(senderRaw)
        val shared = KeyAgreement.getInstance("ECDH").run { init(keys.private); doPhase(sender, true); generateSecret() }
        val uaPublic = raw(keys.public as ECPublicKey)
        val ikm = expand(hmac(auth, shared), "WebPush: info".encodeToByteArray() + byteArrayOf(0) + uaPublic + senderRaw, 32)
        val prk = hmac(salt, ikm)
        val cek = expand(prk, "Content-Encoding: aes128gcm".encodeToByteArray() + byteArrayOf(0), 16)
        val nonce = expand(prk, "Content-Encoding: nonce".encodeToByteArray() + byteArrayOf(0), 12)
        val padded = Cipher.getInstance("AES/GCM/NoPadding").run {
            init(Cipher.DECRYPT_MODE, SecretKeySpec(cek, "AES"), GCMParameterSpec(128, nonce))
            doFinal(body, 86, body.size - 86)
        }
        val end = padded.indexOfLast { it != 0.toByte() }
        require(end >= 0 && padded[end] == 2.toByte()) { "bad padding" }
        return padded.copyOfRange(0, end)
    }

    private fun expand(prk: ByteArray, info: ByteArray, length: Int) = hmac(prk, info + byteArrayOf(1)).copyOf(length)
    private fun hmac(key: ByteArray, data: ByteArray) = Mac.getInstance("HmacSHA256").run { init(SecretKeySpec(key, "HmacSHA256")); doFinal(data) }
    private fun fixed(value: BigInteger): ByteArray {
        val bytes = value.toByteArray().let { if (it.size > 32) it.copyOfRange(it.size - 32, it.size) else it }
        return ByteArray(32 - bytes.size) + bytes
    }
}
