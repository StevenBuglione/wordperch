package wordperch.server.push

import java.math.BigInteger
import java.nio.ByteBuffer
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.KeyPair
import java.security.KeyPairGenerator
import java.security.SecureRandom
import java.security.Signature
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
 * Web Push message encryption (RFC 8291, aes128gcm from RFC 8188) and VAPID (RFC 8292), with the JDK alone.
 * Browsers' push services and UnifiedPush distributors both take these messages; only the device can read them.
 */
internal object WebPush {
    private val random = SecureRandom()
    private val curve: ECParameterSpec = AlgorithmParameters.getInstance("EC").run {
        init(ECGenParameterSpec("secp256r1")); getParameterSpec(ECParameterSpec::class.java)
    }
    /** Room for one record of 4096 octets: the 86-octet header, the delimiter and the 16-octet tag leave 3993. */
    const val MAX_PLAINTEXT = 3993

    fun b64(bytes: ByteArray): String = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
    fun unb64(text: String): ByteArray = Base64.getUrlDecoder().decode(text.trim().trimEnd('='))

    fun newKeys(): KeyPair = KeyPairGenerator.getInstance("EC").apply { initialize(ECGenParameterSpec("secp256r1"), random) }.generateKeyPair()

    /** A public key as 65 octets: 0x04, then X and Y. */
    fun raw(key: ECPublicKey): ByteArray = byteArrayOf(4) + fixed(key.w.affineX) + fixed(key.w.affineY)

    /** A private key as its 32-octet scalar. */
    fun raw(key: ECPrivateKey): ByteArray = fixed(key.s)

    fun publicKey(raw: ByteArray): ECPublicKey {
        require(raw.size == 65 && raw[0] == 4.toByte()) { "not an uncompressed P-256 point" }
        val x = BigInteger(1, raw.copyOfRange(1, 33)); val y = BigInteger(1, raw.copyOfRange(33, 65))
        // The JDK doesn't check the point is on the curve, so a key from outside is checked here: y² = x³ + ax + b (mod p).
        val p = (curve.curve.field as java.security.spec.ECFieldFp).p
        require(x.signum() > 0 && x < p && y.signum() > 0 && y < p) { "point out of range" }
        require(y.modPow(BigInteger.TWO, p) == x.modPow(BigInteger.valueOf(3), p).add(curve.curve.a.multiply(x)).add(curve.curve.b).mod(p)) { "point not on P-256" }
        return KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(ECPoint(x, y), curve)) as ECPublicKey
    }

    fun privateKey(raw: ByteArray): ECPrivateKey =
        KeyFactory.getInstance("EC").generatePrivate(ECPrivateKeySpec(BigInteger(1, raw), curve)) as ECPrivateKey

    fun keys(publicRaw: ByteArray, privateRaw: ByteArray) = KeyPair(publicKey(publicRaw), privateKey(privateRaw))

    /**
     * Encrypts [plaintext] for a subscription with public key [uaPublic] and secret [auth]. [sender] and [salt] are
     * fresh for every message; tests pass the RFC's own to check the bytes.
     */
    fun encrypt(plaintext: ByteArray, uaPublic: ByteArray, auth: ByteArray, sender: KeyPair = newKeys(), salt: ByteArray = ByteArray(16).also(random::nextBytes)): ByteArray {
        require(plaintext.size <= MAX_PLAINTEXT) { "message too long" }
        require(auth.size == 16) { "auth secret must be 16 octets" }
        val asPublic = raw(sender.public as ECPublicKey)
        val shared = KeyAgreement.getInstance("ECDH").run { init(sender.private); doPhase(publicKey(uaPublic), true); generateSecret() }
        val (cek, nonce) = contentKeys(shared, auth, uaPublic, asPublic, salt)
        val sealed = Cipher.getInstance("AES/GCM/NoPadding").run {
            init(Cipher.ENCRYPT_MODE, SecretKeySpec(cek, "AES"), GCMParameterSpec(128, nonce))
            doFinal(plaintext + byteArrayOf(2))
        }
        val header = ByteBuffer.allocate(16 + 4 + 1 + 65).put(salt).putInt(4096).put(65.toByte()).put(asPublic).array()
        return header + sealed
    }

    /** Reads a message sent to the holder of [uaKeys] and [auth]: what a device does, kept here to test [encrypt]. */
    fun decrypt(body: ByteArray, uaKeys: KeyPair, auth: ByteArray): ByteArray {
        require(body.size > 21) { "too short" }
        val salt = body.copyOfRange(0, 16)
        val idLength = body[20].toInt() and 0xff
        require(idLength == 65 && body.size > 21 + idLength + 16) { "bad header" }
        val asPublic = body.copyOfRange(21, 21 + idLength)
        val shared = KeyAgreement.getInstance("ECDH").run { init(uaKeys.private); doPhase(publicKey(asPublic), true); generateSecret() }
        val (cek, nonce) = contentKeys(shared, auth, raw(uaKeys.public as ECPublicKey), asPublic, salt)
        val padded = Cipher.getInstance("AES/GCM/NoPadding").run {
            init(Cipher.DECRYPT_MODE, SecretKeySpec(cek, "AES"), GCMParameterSpec(128, nonce))
            doFinal(body, 21 + idLength, body.size - 21 - idLength)
        }
        val end = padded.indexOfLast { it != 0.toByte() }
        require(end >= 0 && padded[end] == 2.toByte()) { "bad padding" }
        return padded.copyOfRange(0, end)
    }

    /** The content key and nonce (RFC 8291 section 3.3 and 3.4). */
    internal fun contentKeys(shared: ByteArray, auth: ByteArray, uaPublic: ByteArray, asPublic: ByteArray, salt: ByteArray): Pair<ByteArray, ByteArray> {
        val keyInfo = "WebPush: info".encodeToByteArray() + byteArrayOf(0) + uaPublic + asPublic
        val ikm = expand(extract(auth, shared), keyInfo, 32)
        val prk = extract(salt, ikm)
        return expand(prk, "Content-Encoding: aes128gcm".encodeToByteArray() + byteArrayOf(0), 16) to
            expand(prk, "Content-Encoding: nonce".encodeToByteArray() + byteArrayOf(0), 12)
    }

    private fun extract(salt: ByteArray, ikm: ByteArray) = hmac(salt, ikm)
    private fun expand(prk: ByteArray, info: ByteArray, length: Int) = hmac(prk, info + byteArrayOf(1)).copyOf(length)
    private fun hmac(key: ByteArray, data: ByteArray) = Mac.getInstance("HmacSHA256").run { init(SecretKeySpec(key, "HmacSHA256")); doFinal(data) }

    /**
     * The VAPID Authorization header (RFC 8292) for a push service at [audience] (scheme and host of the endpoint).
     * [subject] is how the push service can reach the server's owner: a mailto: or https: address.
     */
    fun vapid(keys: KeyPair, audience: String, subject: String, now: Long): String {
        val header = b64("""{"typ":"JWT","alg":"ES256"}""".encodeToByteArray())
        val claims = b64("""{"aud":${quote(audience)},"exp":${now + 12 * 3600},"sub":${quote(subject)}}""".encodeToByteArray())
        val signed = "$header.$claims"
        val der = Signature.getInstance("SHA256withECDSA").run { initSign(keys.private); update(signed.encodeToByteArray()); sign() }
        return "vapid t=$signed.${b64(joseSignature(der))}, k=${b64(raw(keys.public as ECPublicKey))}"
    }

    /** JWS ES256 wants R and S as 32 octets each, not the DER the JDK makes. */
    internal fun joseSignature(der: ByteArray): ByteArray {
        var at = 2
        if (der[1].toInt() and 0x80 != 0) at += der[1].toInt() and 0x7f
        fun integer(): ByteArray {
            require(der[at] == 0x02.toByte()); val length = der[at + 1].toInt() and 0xff
            val value = der.copyOfRange(at + 2, at + 2 + length); at += 2 + length
            return fixed(BigInteger(1, value))
        }
        return integer() + integer()
    }

    private fun fixed(value: BigInteger): ByteArray {
        val bytes = value.toByteArray().let { if (it.size > 32) it.copyOfRange(it.size - 32, it.size) else it }
        return ByteArray(32 - bytes.size) + bytes
    }

    private fun quote(text: String) = kotlinx.serialization.json.JsonPrimitive(text).toString()
}
