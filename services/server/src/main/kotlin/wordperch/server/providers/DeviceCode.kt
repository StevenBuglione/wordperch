package wordperch.server.providers

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.add
import wordperch.plugin.api.DeviceSignInEndpoints
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.SignIn
import wordperch.server.vault.VaultSecret
import java.net.URI
import java.net.URLEncoder
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.time.Duration
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.random.Random

/**
 * A provider's OAuth 2.0 device authorization grant (RFC 8628) (#101). The reader approves the code on the provider's
 * own page at [verificationHost], from any device, and the server collects the token itself, so no redirect has to
 * reach the server. Endpoints are https; [allowLoopback] lets a test serve them on 127.0.0.1. [client] gives the
 * household's public client id, registering it first when the provider asks for that.
 */
internal class DeviceAuthorization(
    private val client: () -> String,
    val deviceEndpoint: URI,
    val tokenEndpoint: URI,
    val verificationHost: String,
    val scope: String? = null,
    allowLoopback: Boolean = false,
) {
    constructor(clientId: String, deviceEndpoint: URI, tokenEndpoint: URI, verificationHost: String, scope: String? = null,
                allowLoopback: Boolean = false) : this({ clientId }, deviceEndpoint, tokenEndpoint, verificationHost, scope, allowLoopback) {
        require(DeviceSignInEndpoints.CLIENT.matches(clientId)) { "client id" }
    }

    init {
        for (endpoint in listOf(deviceEndpoint, tokenEndpoint)) require(endpoint.scheme == "https" ||
            (allowLoopback && endpoint.scheme == "http" && endpoint.host == "127.0.0.1")) { "device sign-in endpoints must be https" }
        require(verificationHost.isNotBlank())
    }

    val clientId: String get() = client()

    override fun toString() = "DeviceAuthorization($verificationHost)"

    companion object {
        /**
         * The device sign-in [endpoints] a provider declares in its manifest, refused unless every address is https on
         * the declared host. A provider that publishes no client is registered once, as a public client with no secret,
         * at its declared registration endpoint; [clients] keeps the id. [via] lets a test send the declared addresses
         * to a stand-in on 127.0.0.1 without changing what is checked.
         */
        fun declared(
            provider: String,
            endpoints: DeviceSignInEndpoints,
            clients: HouseholdClients,
            http: HttpClient = DeviceCodeAccounts.defaultHttp(),
            via: ((URI) -> URI)? = null,
        ): DeviceAuthorization {
            val problems = endpoints.problems()
            require(problems.isEmpty()) { "device sign-in for $provider: ${problems.joinToString("; ")}" }
            val route = via ?: { it }
            val client: () -> String = endpoints.clientId?.let { id -> { id } } ?: run {
                val registration = route(URI(endpoints.registrationEndpoint!!))
                ({ clients.clientId(provider) { register(registration, http, endpoints.scope) } })
            }
            return DeviceAuthorization(client, route(URI(endpoints.deviceEndpoint)), route(URI(endpoints.tokenEndpoint)),
                endpoints.verificationHost, endpoints.scope, allowLoopback = via != null)
        }

        /** RFC 7591 registration of a public client that may use the device grant and refresh its tokens. */
        private fun register(endpoint: URI, http: HttpClient, scope: String?): String {
            val body = buildJsonObject {
                put("client_name", "WordPerch")
                putJsonArray("grant_types") { add(DeviceCodeAccounts.GRANT); add("refresh_token") }
                put("token_endpoint_auth_method", "none")
                scope?.let { put("scope", it) }
            }.toString()
            val request = HttpRequest.newBuilder(endpoint).timeout(Duration.ofSeconds(20))
                .header("Content-Type", "application/json").header("Accept", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(body)).build()
            val response = runCatching { http.send(request, HttpResponse.BodyHandlers.ofByteArray()) }.getOrNull()
                ?.takeIf { it.statusCode() in 200..299 && it.body().size <= 16_384 }
                ?: throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The provider did not register this server")
            // A secret, if the provider sends one anyway, is not kept: this is a public client.
            val id = runCatching {
                Json.parseToJsonElement(response.body().decodeToString()).jsonObject["client_id"]?.jsonPrimitive?.contentOrNull
            }.getOrNull()?.takeIf { DeviceSignInEndpoints.CLIENT.matches(it) }
                ?: throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, "The provider's registration was incomplete")
            return id
        }
    }
}

/** The public client id each provider gave this household, registered once and kept (#101). */
internal fun interface HouseholdClients {
    /** The id kept for [provider], or the one [register] returns, which is then kept. */
    fun clientId(provider: String, register: () -> String): String

    companion object {
        /** Ids kept in the server's settings, so a restart doesn't register the household again. */
        fun stored(store: wordperch.server.install.Store) = HouseholdClients { provider, register ->
            synchronized(HouseholdClients) {
                wordperch.server.admin.ServerSettings.aiClient(store, provider)
                    ?: register().also { wordperch.server.admin.ServerSettings.rememberAiClient(store, provider, it) }
            }
        }
    }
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
    private val http: HttpClient = defaultHttp(),
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
    /** Seconds between polls when the provider asks for less. */
    private val minimumInterval: Long = 5,
    /** The length of a second in milliseconds; tests shorten it. */
    private val second: Long = 1000,
    /** Extra seconds, 0 to [REFRESH_JITTER], each token is refreshed early by, so readers' refreshes don't line up. */
    private val jitter: () -> Long = { Random.nextLong(0, REFRESH_JITTER + 1) },
    /**
     * Seconds between sweeps for tokens due a refresh; null runs none, and a test calls [refreshDue] itself. None runs
     * when the front door refreshes them (S25), so a rotated refresh token is never used by two processes.
     */
    sweepEvery: Long? = sweepSeconds(wordperch.server.frontdoor.KotlinRunners.off),
) : ReaderAccounts {
    init {
        if (sweepEvery != null) poller.scheduleWithFixedDelay({ runCatching { refreshDue() } }, sweepEvery, sweepEvery, TimeUnit.SECONDS)
    }

    /** One refresh at a time for each reader, so a rotated refresh token is never used twice. */
    private val refreshing = ConcurrentHashMap<String, Any>()

    /**
     * The reader's access token for a task, refreshed first when it is due. Null when they have none, or it expired
     * and could not be refreshed; in that case Settings already says "Needs sign-in again".
     */
    fun accessToken(reader: String): VaultSecret? {
        val held = keys.key(reader)?.let(::open) ?: return null
        if (now() < held.refreshAt) return VaultSecret(held.access)
        return refresh(reader)?.let { VaultSecret(it.access) }
    }

    /** Refreshes every reader's token that is due. Returns how many were refreshed. */
    fun refreshDue(): Int = keys.readers().count { reader ->
        val held = keys.peek(reader)?.let(::open)
        held != null && now() >= held.refreshAt && refresh(reader)?.let { it.access != held.access } == true
    }

    /**
     * Uses the refresh token. A refusal from the provider (any OAuth error, such as `invalid_grant`) marks the sign-in
     * for the reader to repeat. A failure that may pass, such as no answer or a server error, keeps the token until it
     * actually expires, and only then asks for a new sign-in. So does a token that came without a refresh token.
     */
    private fun refresh(reader: String): Held? = synchronized(refreshing.computeIfAbsent(reader) { Any() }) {
        // Another call may have refreshed it while this one waited.
        val held = keys.peek(reader)?.let(::open) ?: return null
        if (now() < held.refreshAt) return held
        val refreshToken = held.refresh
        val reply = refreshToken?.let {
            try {
                post(authorization.tokenEndpoint, listOf("grant_type" to "refresh_token", "refresh_token" to it,
                    "client_id" to authorization.clientId), acceptErrors = true)
            } catch (_: Exception) {
                null
            }
        }
        val access = reply?.takeIf { it.text("error") == null }?.text("access_token")
        when {
            access != null -> {
                // The provider may rotate the refresh token; keep the old one when it doesn't send a new one.
                val sealed = seal(access, reply.text("refresh_token") ?: refreshToken, reply.number("expires_in"))
                runCatching { keys.link(reader, sealed) }.getOrNull() ?: return null
                open(VaultSecret(sealed))
            }
            reply?.text("error") != null -> { keys.refused(reader); null }
            now() >= held.expiresAt -> { keys.refused(reader); null }
            else -> held
        }
    }

    /** A token as the vault keeps it. [refreshAt] is when to refresh it, a little before [expiresAt]. */
    private class Held(val access: String, val refresh: String?, val expiresAt: Long, val refreshAt: Long) {
        override fun toString() = "Held(redacted)"
    }

    private fun open(secret: VaultSecret): Held? = runCatching {
        val sealed = Json.parseToJsonElement(secret.reveal()).jsonObject
        val access = sealed.text("access_token") ?: return null
        val expires = sealed.number("expires_at") ?: Long.MAX_VALUE
        Held(access, sealed.text("refresh_token"), expires, sealed.number("refresh_at") ?: expires)
    }.getOrNull()

    /**
     * The vault's copy of a token: the provider's own token and refresh token, when it expires, and when to refresh it.
     * That is [REFRESH_LEAD] seconds early plus [jitter], but never earlier than halfway through the token's life.
     */
    private fun seal(access: String, refresh: String?, expiresIn: Long?): String = buildJsonObject {
        put("access_token", access)
        refresh?.let { put("refresh_token", it) }
        expiresIn?.coerceIn(60, 400L * 24 * 3600)?.let { lifetime ->
            val at = now()
            put("expires_at", at + lifetime)
            put("refresh_at", at + lifetime - minOf(lifetime / 2, REFRESH_LEAD + jitter().coerceIn(0, REFRESH_JITTER)))
        }
    }.toString()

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
                    val sealed = seal(token, reply.text("refresh_token"), reply.number("expires_in"))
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
        /** Seconds before expiry a token is refreshed, plus up to [REFRESH_JITTER] more. */
        const val REFRESH_LEAD = 300L
        const val REFRESH_JITTER = 300L

        /** The sweep's interval in seconds, or null when [off] leaves device-code refreshes to the front door. */
        fun sweepSeconds(off: Set<wordperch.server.frontdoor.KotlinRunner>): Long? =
            if (wordperch.server.frontdoor.KotlinRunner.DEVICE_CODE in off) null else 60

        fun defaultHttp(): HttpClient = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10))
            .followRedirects(HttpClient.Redirect.NEVER).build()
        private val poller = Executors.newSingleThreadScheduledExecutor { Thread(it, "device-sign-in").apply { isDaemon = true } }
    }
}
