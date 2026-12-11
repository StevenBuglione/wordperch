package wordperch.server

import wordperch.server.push.WebPush
import java.security.Signature
import java.security.interfaces.ECPublicKey
import java.util.Base64
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** Web Push encryption checked against RFC 8291 Appendix A, and VAPID tokens a push service can verify. */
class WebPushTest {
    private fun b(text: String) = WebPush.unb64(text)

    private val asPublic = b("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8")
    private val asPrivate = b("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")
    private val uaPublic = b("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4")
    private val uaPrivate = b("q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94")
    private val salt = b("DGv6ra1nlYgDCS1FRnbzlw")
    private val auth = b("BTBZMqHH6r4Tts7J_aSIgg")
    private val plaintext = b("V2hlbiBJIGdyb3cgdXAsIEkgd2FudCB0byBiZSBhIHdhdGVybWVsb24")

    @Test
    fun theRfcExampleEncryptsToTheRfcBytes() {
        val body = WebPush.encrypt(plaintext, uaPublic, auth, WebPush.keys(asPublic, asPrivate), salt)
        val header = b("DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8")
        val sealed = b("8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ")
        assertContentEquals(header + sealed, body)
        assertEquals("When I grow up, I want to be a watermelon", WebPush.decrypt(body, WebPush.keys(uaPublic, uaPrivate), auth).decodeToString())
    }

    @Test
    fun theRfcIntermediateKeysMatch() {
        val shared = b("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs")
        val (cek, nonce) = WebPush.contentKeys(shared, auth, uaPublic, asPublic, salt)
        assertContentEquals(b("oIhVW04MRdy2XN9CiKLxTg"), cek)
        assertContentEquals(b("4h_95klXJ5E_qnoN"), nonce)
    }

    @Test
    fun aFreshMessageOnlyItsDeviceCanRead() {
        val device = WebPush.newKeys()
        val secret = ByteArray(16) { it.toByte() }
        val body = WebPush.encrypt("""{"title":"Dune is in your library"}""".encodeToByteArray(), WebPush.raw(device.public as ECPublicKey), secret)
        assertEquals("""{"title":"Dune is in your library"}""", WebPush.decrypt(body, device, secret).decodeToString())
        assertFailsWith<Exception> { WebPush.decrypt(body, WebPush.newKeys(), secret) }
        assertFailsWith<Exception> { WebPush.decrypt(body, device, ByteArray(16)) }
        assertFailsWith<IllegalArgumentException> { WebPush.encrypt(ByteArray(WebPush.MAX_PLAINTEXT + 1), WebPush.raw(device.public as ECPublicKey), secret) }
        assertFailsWith<Exception> { WebPush.publicKey(ByteArray(65).also { it[0] = 4 }) }
    }

    @Test
    fun theVapidTokenVerifiesWithTheKeyItNames() {
        val keys = WebPush.newKeys()
        val header = WebPush.vapid(keys, "https://fcm.googleapis.com", "mailto:owner@example.org", 1_000)
        val token = header.substringAfter("vapid t=").substringBefore(",")
        val key = WebPush.publicKey(WebPush.unb64(header.substringAfter("k=")))
        val (h, c, s) = token.split(".")
        val claims = String(Base64.getUrlDecoder().decode(c))
        assertEquals("""{"aud":"https://fcm.googleapis.com","exp":44200,"sub":"mailto:owner@example.org"}""", claims)
        val raw = WebPush.unb64(s)
        assertEquals(64, raw.size)
        // Back to DER for the JDK to verify, as a push service would from the raw R and S.
        fun der(part: ByteArray): ByteArray { val v = java.math.BigInteger(1, part).toByteArray(); return byteArrayOf(2, v.size.toByte()) + v }
        val body = der(raw.copyOfRange(0, 32)) + der(raw.copyOfRange(32, 64))
        val sig = byteArrayOf(0x30, body.size.toByte()) + body
        assertTrue(Signature.getInstance("SHA256withECDSA").run { initVerify(key); update("$h.$c".encodeToByteArray()); verify(sig) })
    }
}
