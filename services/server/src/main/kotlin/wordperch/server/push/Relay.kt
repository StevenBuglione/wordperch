package wordperch.server.push

import io.ktor.http.HttpStatusCode
import io.ktor.server.application.call
import io.ktor.server.engine.embeddedServer
import io.ktor.server.netty.Netty
import io.ktor.server.request.receiveText
import io.ktor.server.response.respond
import io.ktor.server.routing.post
import io.ktor.server.routing.routing
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.file.Files
import java.nio.file.Path
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.Signature
import java.security.interfaces.ECPrivateKey
import java.security.spec.PKCS8EncodedKeySpec
import java.time.Duration
import java.util.Base64

/**
 * Sends silent wake-ups to iPhones and iPads through Apple's push service (APNs), with the owner's own push key
 * (a .p8 from their Apple developer account). A wake-up carries nothing but "check now": no title, no book.
 */
internal class Apns(
    private val key: ECPrivateKey,
    private val keyId: String,
    private val teamId: String,
    /** The app's bundle ID, which APNs calls the topic. */
    private val topic: String,
    private val base: URI = URI("https://api.push.apple.com/"),
    private val http: HttpClient = HttpClient.newBuilder().version(HttpClient.Version.HTTP_2).connectTimeout(Duration.ofSeconds(10)).build(),
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    private var token: Pair<String, Long>? = null

    /** APNs wants a fresh provider token at most once every 20 minutes and refuses one older than an hour. */
    @Synchronized internal fun providerToken(): String {
        token?.takeIf { now() - it.second < 40 * 60 }?.let { return it.first }
        val header = WebPush.b64("""{"alg":"ES256","kid":"$keyId"}""".encodeToByteArray())
        val issued = now()
        val claims = WebPush.b64("""{"iss":"$teamId","iat":$issued}""".encodeToByteArray())
        val der = Signature.getInstance("SHA256withECDSA").run { initSign(key); update("$header.$claims".encodeToByteArray()); sign() }
        val made = "$header.$claims.${WebPush.b64(WebPush.joseSignature(der))}"
        token = made to issued
        return made
    }

    enum class Outcome { SENT, GONE, RETRY }

    fun wake(device: String, collapse: String): Outcome {
        require(Regex("[0-9a-f]{64,200}").matches(device))
        val request = HttpRequest.newBuilder(base.resolve("3/device/$device")).timeout(Duration.ofSeconds(15))
            .header("authorization", "bearer ${providerToken()}")
            .header("apns-push-type", "background").header("apns-priority", "5")
            .header("apns-topic", topic).header("apns-collapse-id", collapse.take(64))
            .header("apns-expiration", (now() + 86_400).toString())
            .POST(HttpRequest.BodyPublishers.ofString("""{"aps":{"content-available":1}}""")).build()
        val response = http.send(request, HttpResponse.BodyHandlers.ofString())
        val reason = runCatching { Json.parseToJsonElement(response.body()).jsonObject["reason"]?.jsonPrimitive?.content }.getOrNull()
        return when {
            response.statusCode() == 200 -> Outcome.SENT
            response.statusCode() == 410 || reason == "BadDeviceToken" || reason == "DeviceTokenNotForTopic" -> Outcome.GONE
            else -> Outcome.RETRY
        }
    }

    companion object {
        /** Reads an Apple .p8 key: PKCS#8, PEM-armored. */
        fun key(file: Path): ECPrivateKey {
            val body = Files.readString(file).lines().filter { !it.startsWith("-----") }.joinToString("").trim()
            return KeyFactory.getInstance("EC").generatePrivate(PKCS8EncodedKeySpec(Base64.getDecoder().decode(body))) as ECPrivateKey
        }
    }
}

/**
 * `wordperch relay`: a small service, run beside WordPerch by an owner who has an Apple developer account. WordPerch
 * posts {"token","collapse"} to /v1/wake with the shared secret; the relay sends a silent APNs wake-up.
 */
internal fun runRelay(env: Map<String, String>) {
    fun need(name: String) = requireNotNull(env[name]?.takeIf(String::isNotBlank)) { "Set $name for the relay." }
    val apns = Apns(
        Apns.key(Path.of(need("WORDPERCH_RELAY_APNS_KEY_FILE"))), need("WORDPERCH_RELAY_APNS_KEY_ID"), need("WORDPERCH_RELAY_APNS_TEAM_ID"),
        env["WORDPERCH_RELAY_APNS_TOPIC"]?.takeIf(String::isNotBlank) ?: "com.wordperch.app",
        URI(if (env["WORDPERCH_RELAY_APNS_SANDBOX"] == "true") "https://api.sandbox.push.apple.com/" else "https://api.push.apple.com/"),
    )
    val secret = need("WORDPERCH_RELAY_SECRET").also { require(it.length >= 32) { "WORDPERCH_RELAY_SECRET must be at least 32 characters." } }
    embeddedServer(Netty, host = env["WORDPERCH_RELAY_BIND_ADDRESS"] ?: "127.0.0.1", port = (env["WORDPERCH_RELAY_PORT"] ?: "8786").toInt()) {
        routing { relayRoutes(apns::wake, secret) }
    }.start(wait = true)
}

internal fun io.ktor.server.routing.Route.relayRoutes(wake: (String, String) -> Apns.Outcome, secret: String) {
    post("/v1/wake") {
        val given = call.request.headers["Authorization"]?.removePrefix("Bearer ")?.encodeToByteArray() ?: ByteArray(0)
        if (!MessageDigest.isEqual(given, secret.encodeToByteArray())) { call.respond(HttpStatusCode.Unauthorized); return@post }
        val body = runCatching { Json.parseToJsonElement(call.receiveText().take(2_000)).jsonObject }.getOrNull()
        val device = body?.get("token")?.jsonPrimitive?.content?.takeIf { Regex("[0-9a-f]{64,200}").matches(it) }
        val collapse = body?.get("collapse")?.jsonPrimitive?.content?.takeIf { it.length in 1..64 } ?: "wordperch"
        if (device == null) { call.respond(HttpStatusCode.BadRequest); return@post }
        call.respond(when (runCatching { wake(device, collapse) }.getOrDefault(Apns.Outcome.RETRY)) {
            Apns.Outcome.SENT -> HttpStatusCode.Accepted
            Apns.Outcome.GONE -> HttpStatusCode.Gone
            Apns.Outcome.RETRY -> HttpStatusCode.BadGateway
        })
    }
}
