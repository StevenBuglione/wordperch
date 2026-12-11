package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.http.HttpStatusCode
import io.ktor.server.routing.routing
import io.ktor.server.testing.testApplication
import wordperch.server.push.Apns
import wordperch.server.push.WebPush
import wordperch.server.push.relayRoutes
import java.net.InetSocketAddress
import java.net.URI
import java.net.http.HttpClient
import java.security.Signature
import java.security.interfaces.ECPrivateKey
import java.security.interfaces.ECPublicKey
import java.util.Base64
import java.util.concurrent.ConcurrentLinkedQueue
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The iPhone and iPad relay: silent wake-ups to APNs, signed with the owner's key, and only for WordPerch. */
class RelayTest {
    @Test
    fun aWakeUpIsSilentSignedAndCarriesNoNews() {
        val seen = ConcurrentLinkedQueue<Triple<String, Map<String, String>, String>>()
        var status = 200
        val apple = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        apple.createContext("/3/device/") { ex ->
            seen += Triple(ex.requestURI.path, ex.requestHeaders.entries.associate { it.key.lowercase() to it.value.first() }, ex.requestBody.readBytes().decodeToString())
            val reply = if (status == 400) """{"reason":"BadDeviceToken"}""".encodeToByteArray() else ByteArray(0)
            ex.sendResponseHeaders(status, if (reply.isEmpty()) -1 else reply.size.toLong()); if (reply.isNotEmpty()) ex.responseBody.use { it.write(reply) } else ex.close()
        }
        apple.start()
        try {
            val keys = WebPush.newKeys()
            var clock = 1_000L
            val apns = Apns(keys.private as ECPrivateKey, "KEY123", "TEAM456", "com.wordperch.app",
                URI("http://127.0.0.1:${apple.address.port}/"), HttpClient.newHttpClient()) { clock }
            val device = "ab".repeat(32)
            assertEquals(Apns.Outcome.SENT, apns.wake(device, "topic-1"))
            val (path, headers, body) = seen.single()
            assertEquals("/3/device/$device", path)
            assertEquals("background", headers["apns-push-type"])
            assertEquals("5", headers["apns-priority"])
            assertEquals("com.wordperch.app", headers["apns-topic"])
            assertEquals("""{"aps":{"content-available":1}}""", body)

            // The provider token verifies with the owner's key and names their key and team.
            val jwt = headers.getValue("authorization").removePrefix("bearer ")
            val (h, c, sig) = jwt.split(".")
            assertEquals("""{"alg":"ES256","kid":"KEY123"}""", String(Base64.getUrlDecoder().decode(h)))
            assertEquals("""{"iss":"TEAM456","iat":1000}""", String(Base64.getUrlDecoder().decode(c)))
            val raw = WebPush.unb64(sig)
            fun der(part: ByteArray): ByteArray { val v = java.math.BigInteger(1, part).toByteArray(); return byteArrayOf(2, v.size.toByte()) + v }
            val inner = der(raw.copyOfRange(0, 32)) + der(raw.copyOfRange(32, 64))
            assertTrue(Signature.getInstance("SHA256withECDSA").run { initVerify(keys.public as ECPublicKey); update("$h.$c".encodeToByteArray()); verify(byteArrayOf(0x30, inner.size.toByte()) + inner) })
            // The same token is reused for a while, then made again.
            assertEquals(jwt, apns.providerToken()); clock += 41 * 60
            assertTrue(apns.providerToken() != jwt)

            status = 410; assertEquals(Apns.Outcome.GONE, apns.wake(device, "x"))
            status = 400; assertEquals(Apns.Outcome.GONE, apns.wake(device, "x"))
            status = 503; assertEquals(Apns.Outcome.RETRY, apns.wake(device, "x"))
        } finally {
            apple.stop(0)
        }
    }

    @Test
    fun onlyWordPerchWithTheSecretCanAskForAWakeUp() = testApplication {
        val woken = mutableListOf<String>()
        val secret = "s".repeat(40)
        application { routing { relayRoutes({ device, _ -> woken += device; if (device.startsWith("ff")) Apns.Outcome.GONE else Apns.Outcome.SENT }, secret) } }
        suspend fun wake(body: String, key: String? = secret) = client.post("/v1/wake") { key?.let { header("Authorization", "Bearer $it") }; setBody(body) }.status
        assertEquals(HttpStatusCode.Unauthorized, wake("""{"token":"${"ab".repeat(32)}"}""", key = null))
        assertEquals(HttpStatusCode.Unauthorized, wake("""{"token":"${"ab".repeat(32)}"}""", key = "wrong"))
        assertEquals(HttpStatusCode.BadRequest, wake("""{"token":"not-a-token"}"""))
        assertEquals(HttpStatusCode.Accepted, wake("""{"token":"${"ab".repeat(32)}","collapse":"c"}"""))
        assertEquals(HttpStatusCode.Gone, wake("""{"token":"${"ff".repeat(32)}"}"""))
        assertEquals(listOf("ab".repeat(32), "ff".repeat(32)), woken)
    }
}
