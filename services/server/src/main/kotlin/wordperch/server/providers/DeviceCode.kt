package wordperch.server.providers

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.SignIn
import java.net.URI
import java.net.URLEncoder
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * A provider's OAuth 2.0 device authorization grant (RFC 8628) (#101). The reader approves the code on the provider's
 * own page at [verificationHost], from any device, and the server collects the token itself, so no redirect has to
 * reach the server. Endpoints are https; [allowLoopback] lets a test serve them on 127.0.0.1.
 */
internal class DeviceAuthorization(
    val clientId: String,
    val deviceEndpoint: URI,
    val tokenEndpoint: URI,
    val verificationHost: String,
    val scope: String? = null,
    allowLoopback: Boolean = false,
) {
    init {
        for (endpoint in listOf(deviceEndpoint, tokenEndpoint)) require(endpoint.scheme == "https" ||
            (allowLoopback && endpoint.scheme == "http" && endpoint.host == "127.0.0.1")) { "device sign-in endpoints must be https" }
        require(clientId.isNotBlank() && clientId.length <= 200 && verificationHost.isNotBlank())
    }

    override fun toString() = "DeviceAuthorization($verificationHost)"
}

/**
 * Each reader's own account with a device-code provider. The token lands in that reader's vault slot through [keys]
 * and never leaves the server: a status says only connected or signed out. Polling follows the provider's interval,
 * slows down when told to, and stops at the code's expiry, a refusal or a cancel. Disconnecting removes the token
 * here; revoking it at the provider is the reader's step where the provider offers one.
 */
internal class DeviceCodeAccounts(
    private val authorization: DeviceAuthorization,
    private val keys: ReaderKeys,
    private val http: HttpClient = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10))
        .followRedirects(HttpClient.Redirect.NEVER).build(),
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
    /** Seconds between polls when the provider asks for less. */
    private val minimumInterval: Long = 5,
    /** The length of a second in milliseconds; tests shorten it. */
    private val second: Long = 1000,
) : ReaderAccounts {
    override suspend fun status(reader: String) = if (keys.has(reader)) AccountStatus.CONNECTED else AccountStatus.SIGNED_OUT

    override suspend fun disconnect(reader: String): Disconnection {
        keys.remove(reader)
        return Disconnection.REMOVED
    }

    override suspend fun beginSignIn(reader: String): SignIn {
        val reply = post(authorization.deviceEndpoint, listOfNotNull("client_id" to authorization.clientId,
            authorization.scope?.let { "scope" to it }))
            ?: throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The provider did not start a device sign-in")
        val deviceCode = reply.text("device_code")
        val userCode = reply.text("user_code")?.takeIf { Regex("[A-Za-z0-9-]{4,16}").matches(it) }
        val page = (reply.text("verification_uri") ?: reply.text("verification_url"))?.let { runCatching { URI(it) }.getOrNull() }
        if (deviceCode == null || userCode == null || page == null)
            throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The provider's device sign-in was incomplete")
        // The reader is sent only to the provider's own page.
        if (page.scheme != "https" || page.host != authorization.verificationHost)
            throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The provider named another sign-in page")
        val expires = now() + (reply.number("expires_in") ?: 600).coerceIn(60, 1800)
        val interval = (reply.number("interval") ?: 5).coerceIn(minimumInterval, 60)
        return DeviceSignIn(reader, deviceCode, userCode, page.toString(), expires, interval)
    }

    private inner class DeviceSignIn(
        private val reader: String,
        private val deviceCode: String,
        override val userCode: String,
        override val authorizeUrl: String,
        private val expires: Long,
        private var interval: Long,
    ) : SignIn {
        override val domain = authorization.verificationHost
        private val stopped = AtomicBoolean()
        /** Completed when polling ends: true once the token is in the vault, false for a refusal, expiry or cancel. */
        private val outcome = java.util.concurrent.CompletableFuture<Boolean>()
        override val finished: Boolean? get() = if (outcome.isDone) outcome.getNow(false) else null
        @Volatile private var next: ScheduledFuture<*>? = null

        init { schedule() }

        private fun schedule() {
            if (!stopped.get()) next = poller.schedule(::poll, interval * second, TimeUnit.MILLISECONDS)
        }

        private fun poll() {
            if (stopped.get()) return
            if (now() >= expires) { finish(false); return }
            val reply = try {
                post(authorization.tokenEndpoint, listOf("grant_type" to GRANT, "device_code" to deviceCode,
                    "client_id" to authorization.clientId), acceptErrors = true)
            } catch (_: Exception) {
                null
            }
            when (reply?.text("error")) {
                null -> {
                    val token = reply?.text("access_token")
                    if (token == null) { schedule(); return }
                    // The vault holds the provider's own token and refresh token; nothing else keeps them.
                    val sealed = buildJsonObject {
                        put("access_token", token)
                        reply.text("refresh_token")?.let { put("refresh_token", it) }
                        reply.number("expires_in")?.let { put("expires_at", now() + it) }
                    }.toString()
                    if (stopped.compareAndSet(false, true)) outcome.complete(runCatching { keys.link(reader, sealed) }.isSuccess)
                }
                "authorization_pending" -> schedule()
                "slow_down" -> { interval = (interval + 5).coerceAtMost(60); schedule() }
                else -> finish(false) // access_denied, expired_token or anything unknown: stop, never retry.
            }
        }

        private fun finish(signedIn: Boolean) {
            stopped.set(true)
            outcome.complete(signedIn)
        }

        /** Nothing is pasted back: the reader only confirms, with an empty code, that they entered [userCode]. */
        override fun prepare(pasted: String): String = pasted.takeIf { it.isBlank() }?.let { "" }
            ?: throw ProviderFailure(ProviderProblem.SIGN_IN_CODE_FORMAT, "This provider's sign-in finishes on its own page")

        /** Waits until the provider has answered: connected, or [ProviderProblem.SIGN_IN_FAILED] for a refusal or expiry. */
        override suspend fun submit(code: String): AccountStatus {
            val signedIn = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                runCatching { outcome.get(maxOf(1, expires - now()) * second + second, TimeUnit.MILLISECONDS) }.getOrDefault(false)
            }
            if (!signedIn) throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The device sign-in was not approved in time")
            return status(reader)
        }

        override fun cancel() {
            finish(false)
            next?.cancel(false)
        }

        override fun toString() = "DeviceSignIn(redacted)"
    }

    /** A form POST to the provider; the answer's JSON, or null for a failure the caller treats as not yet. */
    private fun post(endpoint: URI, form: List<Pair<String, String>>, acceptErrors: Boolean = false): JsonObject? {
        val body = form.joinToString("&") { (k, v) -> URLEncoder.encode(k, Charsets.UTF_8) + "=" + URLEncoder.encode(v, Charsets.UTF_8) }
        val request = HttpRequest.newBuilder(endpoint).timeout(Duration.ofSeconds(20))
            .header("Content-Type", "application/x-www-form-urlencoded").header("Accept", "application/json")
            .POST(HttpRequest.BodyPublishers.ofString(body)).build()
        val response = http.send(request, HttpResponse.BodyHandlers.ofByteArray())
        if (response.body().size > 16_384) return null
        if (response.statusCode() !in 200..299 && !(acceptErrors && response.statusCode() in 400..499)) return null
        return runCatching { Json.parseToJsonElement(response.body().decodeToString()).jsonObject }.getOrNull()
    }

    private fun JsonObject.text(key: String) = this[key]?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
        ?.takeIf { it.isNotBlank() && it.length <= 4096 }
    private fun JsonObject.number(key: String) = this[key]?.let { runCatching { it.jsonPrimitive.longOrNull }.getOrNull() }

    companion object {
        const val GRANT = "urn:ietf:params:oauth:grant-type:device_code"
        private val poller = Executors.newSingleThreadScheduledExecutor { Thread(it, "device-sign-in").apply { isDaemon = true } }
    }
}
