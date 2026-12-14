package wordperch.server.auth

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.longOrNull
import java.math.BigInteger
import java.net.URI
import java.net.URLEncoder
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.nio.charset.StandardCharsets
import java.nio.file.Files
import java.nio.file.Path
import java.security.AlgorithmParameters
import java.security.KeyFactory
import java.security.MessageDigest
import java.security.PublicKey
import java.security.Signature
import java.security.interfaces.RSAPublicKey
import java.security.spec.ECGenParameterSpec
import java.security.spec.ECParameterSpec
import java.security.spec.ECPoint
import java.security.spec.ECPublicKeySpec
import java.security.spec.MGF1ParameterSpec
import java.security.spec.PSSParameterSpec
import java.security.spec.RSAPublicKeySpec
import java.time.Clock
import java.time.Duration
import java.util.Base64

/**
 * The owner's identity provider, from the environment. Readers link an account there to their WordPerch reader and
 * then sign in with it beside the Kavita sign-in. Claims map to a role: [readerRoles] limits who may sign in as a
 * reader (empty: any linked account) and [adminRoles] lets members administer the server (empty: nobody).
 */
internal data class OidcSettings(
    val issuer: String,
    val clientId: String,
    val clientSecret: String?,
    /** What the sign-in button calls the provider, such as "Authentik". */
    val name: String,
    val redirectUri: String,
    val scopes: List<String> = listOf("openid", "profile"),
    /** A claim name, or a dotted path into nested claims such as `realm_access.roles`. */
    val roleClaim: String = "groups",
    val readerRoles: Set<String> = emptySet(),
    val adminRoles: Set<String> = emptySet(),
    /** Plain HTTP to the provider, for a household provider on a private network. Loopback is always allowed. */
    val allowHttp: Boolean = false,
    /** How often WordPerch asks the provider, with each sign-in's refresh token, whether the account still has access. */
    val checkSeconds: Long = 15 * 60L,
    /** How long a sign-in lasts after the provider last confirmed it. Without a refresh token, that is the sign-in itself. */
    val confirmedSeconds: Long = 12 * 3600L,
) {
    init {
        require(clientId.isNotBlank() && clientId.length <= 256) { "Set WORDPERCH_OIDC_CLIENT_ID." }
        require(name.isNotBlank() && name.length <= 40 && name.none(Char::isISOControl)) { "Name the provider in 1 to 40 characters." }
        require("openid" in scopes && scopes.all { it.matches(Regex("[\\x21\\x23-\\x5B\\x5D-\\x7E]+")) }) { "Ask for the openid scope." }
        require(roleClaim.matches(Regex("[A-Za-z0-9_:/.-]{1,128}"))) { "Name the role claim with letters, digits and dots." }
        requireEndpoint(issuer, allowHttp)
        requireEndpoint(redirectUri, true)
        require(checkSeconds in 60..86_400) { "Check sign-ins every 1 to 1440 minutes." }
        require(confirmedSeconds in 600..30 * 86_400L && confirmedSeconds >= 2 * checkSeconds) {
            "Let a sign-in last 10 minutes to 30 days, and at least twice the check interval."
        }
    }

    override fun toString() = "OidcSettings(issuer=$issuer, clientId=$clientId, name=$name)"

    companion object {
        /** Null when no provider is configured. */
        fun fromEnvironment(env: Map<String, String>, publicOrigin: String, base: String, allowHttp: Boolean): OidcSettings? {
            val issuer = env["WORDPERCH_OIDC_ISSUER"]?.trim()?.takeIf(String::isNotEmpty) ?: return null
            fun list(name: String) = env[name].orEmpty().split(',').map(String::trim).filter(String::isNotEmpty)
            val secret = env["WORDPERCH_OIDC_CLIENT_SECRET_FILE"]?.takeIf(String::isNotBlank)?.let { file ->
                Files.readString(Path.of(file)).trim().also { require(it.isNotEmpty()) { "The OIDC client secret file is empty." } }
            }
            return OidcSettings(
                issuer = issuer,
                clientId = env["WORDPERCH_OIDC_CLIENT_ID"].orEmpty().trim(),
                clientSecret = secret,
                name = env["WORDPERCH_OIDC_NAME"]?.trim()?.takeIf(String::isNotEmpty) ?: "single sign-on",
                redirectUri = "$publicOrigin$base/api/v2/auth/oidc/callback",
                scopes = (listOf("openid") + list("WORDPERCH_OIDC_SCOPES").ifEmpty { listOf("profile") }).distinct(),
                roleClaim = env["WORDPERCH_OIDC_ROLE_CLAIM"]?.trim()?.takeIf(String::isNotEmpty) ?: "groups",
                readerRoles = list("WORDPERCH_OIDC_READER_ROLES").toSet(),
                adminRoles = list("WORDPERCH_OIDC_ADMIN_ROLES").toSet(),
                allowHttp = allowHttp,
                checkSeconds = number(env, "WORDPERCH_OIDC_CHECK_MINUTES")?.times(60) ?: 15 * 60L,
                confirmedSeconds = number(env, "WORDPERCH_OIDC_SESSION_HOURS")?.times(3600) ?: 12 * 3600L,
            )
        }
    }
}

private fun number(env: Map<String, String>, name: String): Long? = env[name]?.trim()?.takeIf(String::isNotEmpty)?.let {
    requireNotNull(it.toLongOrNull()?.takeIf { value -> value > 0 }) { "Set $name to a whole number." }
}

private val loopback = setOf("localhost", "127.0.0.1", "[::1]", "::1")

private fun requireEndpoint(value: String, allowHttp: Boolean): URI {
    val uri = try { URI(value) } catch (_: Exception) { throw OidcFailure("oidc_misconfigured") }
    if (uri.host == null || uri.userInfo != null || uri.rawFragment != null) throw OidcFailure("oidc_misconfigured")
    if (uri.scheme != "https" && !(uri.scheme == "http" && (allowHttp || uri.host in loopback))) throw OidcFailure("oidc_misconfigured")
    return uri
}

internal class OidcFailure(val reason: String) : Exception(reason)

/** Who the provider says signed in, and the role their claims map to. */
internal data class OidcIdentity(
    val issuer: String,
    val subject: String,
    val name: String?,
    val role: String?,
    /** The provider's session ID, for a back-channel logout that names the session rather than the account. */
    val sid: String? = null,
    val refreshToken: String? = null,
    /** The account's email, only when the provider says it verified it, in lower case; matches a reader the owner named (#138). */
    val email: String? = null,
    /** The values of the role claim, such as the account's groups; the owner maps them to permissions (#138). */
    val groups: Set<String> = emptySet(),
) {
    override fun toString() = "OidcIdentity(issuer=$issuer, subject=$subject, role=$role)"
}

/** What the provider said when WordPerch used a sign-in's refresh token. */
internal sealed interface OidcRefresh {
    /** The provider no longer honours the sign-in: the account, its access or the grant is gone. */
    data object Rejected : OidcRefresh
    /** The provider couldn't be asked just now. */
    data object Unavailable : OidcRefresh
    /** Still valid. [claims] is null when the provider sent no new ID token to read the account's role from. */
    data class Renewed(val refreshToken: String?, val claims: JsonObject?) : OidcRefresh {
        override fun toString() = "Renewed"
    }
}

/** A verified back-channel logout token: the account, the provider session, or both. */
internal data class OidcLogout(val issuer: String, val subject: String?, val sid: String?, val jti: String, val expiresAt: Long)

/** Where to send the browser, with the values the callback must find again. */
internal data class OidcAuthorization(val url: String, val state: String, val nonce: String, val codeVerifier: String)

/**
 * An OpenID Connect relying party for the authorization-code flow with PKCE: discovery, the authorization request,
 * the code exchange and ID token checks. Signatures are checked with the JDK against the provider's published keys;
 * only asymmetric algorithms are accepted.
 */
internal class OpenIdConnect(
    val settings: OidcSettings,
    private val clock: Clock = Clock.systemUTC(),
    private val http: HttpClient = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10))
        .followRedirects(HttpClient.Redirect.NEVER).build(),
) {
    private val json = Json { ignoreUnknownKeys = true }
    private val lock = Mutex()
    @Volatile private var discovered: Pair<Discovery, Long>? = null
    @Volatile private var keys: Pair<JsonArray, Long>? = null

    internal data class Discovery(val issuer: String, val authorization: String, val token: String, val jwks: String)

    suspend fun discovery(): Discovery = lock.withLock {
        val now = clock.millis()
        discovered?.takeIf { now - it.second < CACHE_MILLIS }?.let { return it.first }
        val document = getJson(settings.issuer.trimEnd('/') + "/.well-known/openid-configuration")
        fun field(name: String) = (document[name] as? JsonPrimitive)?.contentOrNull ?: throw OidcFailure("oidc_unavailable")
        val result = Discovery(field("issuer"), field("authorization_endpoint"), field("token_endpoint"), field("jwks_uri"))
        // The issuer the provider names must be the one the owner configured (OpenID Connect Discovery 4.3).
        if (result.issuer != settings.issuer) throw OidcFailure("oidc_issuer_mismatch")
        listOf(result.authorization, result.token, result.jwks).forEach { requireEndpoint(it, settings.allowHttp) }
        (document["code_challenge_methods_supported"] as? JsonArray)?.let { methods ->
            if (methods.none { (it as? JsonPrimitive)?.contentOrNull == "S256" }) throw OidcFailure("oidc_pkce_unsupported")
        }
        discovered = result to now
        result
    }

    suspend fun authorization(): OidcAuthorization {
        val endpoint = discovery().authorization
        val state = randomToken()
        val nonce = randomToken()
        val verifier = randomToken()
        val challenge = base64Url(MessageDigest.getInstance("SHA-256").digest(verifier.toByteArray(StandardCharsets.US_ASCII)))
        val query = form(
            "response_type" to "code",
            "client_id" to settings.clientId,
            "redirect_uri" to settings.redirectUri,
            "scope" to settings.scopes.joinToString(" "),
            "state" to state,
            "nonce" to nonce,
            "code_challenge" to challenge,
            "code_challenge_method" to "S256",
        )
        val url = endpoint + (if ('?' in endpoint) "&" else "?") + query
        return OidcAuthorization(url, state, nonce, verifier)
    }

    /** Trades the one-time code for an ID token and returns who it names, after every check passes. */
    suspend fun complete(code: String, codeVerifier: String, nonce: String): OidcIdentity {
        val endpoints = discovery()
        val fields = mutableListOf(
            "grant_type" to "authorization_code",
            "code" to code,
            "redirect_uri" to settings.redirectUri,
            "code_verifier" to codeVerifier,
        )
        val response = tokenRequest(endpoints, fields)
        if (response.first !in 200..299) throw OidcFailure("oidc_code_rejected")
        val body = parse(response.second)
        val idToken = (body["id_token"] as? JsonPrimitive)?.contentOrNull ?: throw OidcFailure("oidc_token_invalid")
        val claims = verify(idToken, endpoints.issuer, nonce)
        val subject = (claims["sub"] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotEmpty() && it.length <= 255 }
            ?: throw OidcFailure("oidc_token_invalid")
        val name = listOf("preferred_username", "name", "email").firstNotNullOfOrNull { (claims[it] as? JsonPrimitive)?.contentOrNull }
            ?.trim()?.take(128)?.takeIf { it.isNotEmpty() && it.none(Char::isISOControl) }
        return OidcIdentity(endpoints.issuer, subject, name, role(claims), sid(claims), refreshToken(body), verifiedEmail(claims),
            claimValues(claims, settings.roleClaim).filter { it.length <= 128 && it.none(Char::isISOControl) }.take(64).toSet())
    }

    /**
     * Uses a sign-in's refresh token (RFC 6749 6). A refused grant means the provider ended the sign-in; a new ID token
     * must name the same account (OIDC Core 12.2), and its claims give the account's current role.
     */
    suspend fun refresh(refreshToken: String, subject: String): OidcRefresh {
        val endpoints = try { discovery() } catch (_: OidcFailure) { return OidcRefresh.Unavailable }
        val response = try {
            tokenRequest(endpoints, mutableListOf("grant_type" to "refresh_token", "refresh_token" to refreshToken))
        } catch (_: OidcFailure) {
            return OidcRefresh.Unavailable
        }
        if (response.first == 400 || response.first == 401) {
            val error = try { (parse(response.second)["error"] as? JsonPrimitive)?.contentOrNull } catch (_: OidcFailure) { null }
            // invalid_grant: the refresh token was revoked or expired, or the account was disabled (RFC 6749 5.2).
            return if (error == null || error == "invalid_grant" || response.first == 401) OidcRefresh.Rejected else OidcRefresh.Unavailable
        }
        if (response.first !in 200..299) return OidcRefresh.Unavailable
        val body = try { parse(response.second) } catch (_: OidcFailure) { return OidcRefresh.Unavailable }
        val idToken = (body["id_token"] as? JsonPrimitive)?.contentOrNull
        val claims = idToken?.let {
            val claims = try { verify(it, endpoints.issuer, nonce = null) } catch (failure: OidcFailure) {
                return if (failure.reason == "oidc_unavailable") OidcRefresh.Unavailable else OidcRefresh.Rejected
            }
            if ((claims["sub"] as? JsonPrimitive)?.contentOrNull != subject) return OidcRefresh.Rejected
            claims
        }
        return OidcRefresh.Renewed(refreshToken(body), claims)
    }

    /** Checks a back-channel logout token (OpenID Connect Back-Channel Logout 1.0, 2.6). */
    suspend fun verifyLogout(token: String): OidcLogout {
        val issuer = discovery().issuer
        val (header, claims) = verifySigned(token, issuer)
        // Explicitly typed logout tokens are recommended but not required; any other type is refused.
        (header["typ"] as? JsonPrimitive)?.contentOrNull?.lowercase()?.removePrefix("application/")?.let {
            if (it != "logout+jwt" && it != "jwt") throw OidcFailure("oidc_token_invalid")
        }
        val events = claims["events"] as? JsonObject ?: throw OidcFailure("oidc_token_invalid")
        if (events[LOGOUT_EVENT] !is JsonObject) throw OidcFailure("oidc_token_invalid")
        // A logout token is never an ID token: refusing a nonce keeps one from being replayed as the other.
        if (claims["nonce"] != null) throw OidcFailure("oidc_token_invalid")
        fun text(name: String) = (claims[name] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it.isNotEmpty() && it.length <= 255 }
        val subject = text("sub")
        val sid = text("sid")
        if (subject == null && sid == null) throw OidcFailure("oidc_token_invalid")
        val jti = text("jti") ?: throw OidcFailure("oidc_token_invalid")
        val now = clock.instant().epochSecond
        val issued = (claims["iat"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull ?: throw OidcFailure("oidc_token_invalid")
        if (issued < now - LOGOUT_AGE_SECONDS) throw OidcFailure("oidc_token_expired")
        val expiry = (claims["exp"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
        if (expiry != null && expiry + SKEW_SECONDS <= now) throw OidcFailure("oidc_token_expired")
        return OidcLogout(issuer, subject, sid, jti, maxOf(expiry ?: 0, issued + LOGOUT_AGE_SECONDS) + SKEW_SECONDS)
    }

    private suspend fun tokenRequest(endpoints: Discovery, fields: MutableList<Pair<String, String>>): Pair<Int, ByteArray> {
        val request = HttpRequest.newBuilder(URI(endpoints.token)).timeout(Duration.ofSeconds(15))
            .header("Content-Type", "application/x-www-form-urlencoded").header("Accept", "application/json")
        if (settings.clientSecret != null) {
            // client_secret_basic: both parts are form-encoded before joining (RFC 6749 2.3.1).
            val pair = enc(settings.clientId) + ":" + enc(settings.clientSecret)
            request.header("Authorization", "Basic " + Base64.getEncoder().encodeToString(pair.toByteArray(StandardCharsets.UTF_8)))
        } else fields += "client_id" to settings.clientId
        return send(request.POST(HttpRequest.BodyPublishers.ofString(form(*fields.toTypedArray()))).build())
    }

    private fun refreshToken(body: JsonObject) =
        (body["refresh_token"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it.isNotEmpty() && it.length <= 4096 }

    private fun sid(claims: JsonObject) =
        (claims["sid"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.takeIf { it.isNotEmpty() && it.length <= 255 }

    /** The email the provider verified (`email_verified` true, as a boolean or the string "true"), or null. */
    private fun verifiedEmail(claims: JsonObject): String? {
        val verified = (claims["email_verified"] as? JsonPrimitive)?.let { it.content == "true" } ?: false
        return (claims["email"] as? JsonPrimitive)?.takeIf { verified && it.isString }?.content?.trim()?.lowercase()
            ?.takeIf { normalEmail(it) != null }
    }

    /** "administrator", "reader", or null when the claims grant neither. */
    internal fun role(claims: JsonObject): String? {
        val values = claimValues(claims, settings.roleClaim)
        return when {
            settings.adminRoles.isNotEmpty() && values.any { it in settings.adminRoles } -> "administrator"
            settings.readerRoles.isEmpty() || values.any { it in settings.readerRoles } -> "reader"
            else -> null
        }
    }

    /**
     * The payload of a signed ID token, after the signature, issuer, audience, time and nonce checks (OIDC Core 3.1.3.7).
     * A null [nonce] is for an ID token from a refresh, which need not repeat one.
     */
    internal suspend fun verify(token: String, issuer: String, nonce: String?): JsonObject {
        val claims = verifySigned(token, issuer).second
        val now = clock.instant().epochSecond
        val expiry = (claims["exp"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull ?: throw OidcFailure("oidc_token_invalid")
        if (expiry + SKEW_SECONDS <= now) throw OidcFailure("oidc_token_expired")
        if (nonce != null) {
            val sent = (claims["nonce"] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: throw OidcFailure("oidc_token_invalid")
            if (!MessageDigest.isEqual(sent.toByteArray(), nonce.toByteArray())) throw OidcFailure("oidc_token_invalid")
        }
        return claims
    }

    /** The header and payload of a JWT the provider signed for this client: signature, issuer, audience, iat and nbf. */
    private suspend fun verifySigned(token: String, issuer: String): Pair<JsonObject, JsonObject> {
        val parts = token.split('.')
        if (parts.size != 3 || token.length > 16_384) throw OidcFailure("oidc_token_invalid")
        val header = decodeObject(parts[0])
        val claims = decodeObject(parts[1])
        val signature = try { Base64.getUrlDecoder().decode(parts[2]) } catch (_: IllegalArgumentException) { throw OidcFailure("oidc_token_invalid") }
        val alg = (header["alg"] as? JsonPrimitive)?.contentOrNull ?: throw OidcFailure("oidc_token_invalid")
        val algorithm = algorithms[alg] ?: throw OidcFailure("oidc_algorithm_rejected")
        if (header["crit"] != null) throw OidcFailure("oidc_token_invalid")
        val kid = (header["kid"] as? JsonPrimitive)?.contentOrNull
        val signed = (parts[0] + "." + parts[1]).toByteArray(StandardCharsets.US_ASCII)
        val candidates = signingKeys(kid, algorithm, refresh = false).ifEmpty { signingKeys(kid, algorithm, refresh = true) }
        if (candidates.none { algorithm.verifies(it, signed, signature) }) throw OidcFailure("oidc_signature_invalid")

        fun text(name: String) = (claims[name] as? JsonPrimitive)?.takeIf { it.isString }?.content
        fun number(name: String) = (claims[name] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
        if (text("iss") != issuer) throw OidcFailure("oidc_token_invalid")
        val audience = when (val aud = claims["aud"]) {
            is JsonPrimitive -> listOfNotNull(aud.contentOrNull)
            is JsonArray -> aud.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }
            else -> emptyList()
        }
        if (settings.clientId !in audience) throw OidcFailure("oidc_token_invalid")
        if (audience.size > 1 && text("azp") != settings.clientId) throw OidcFailure("oidc_token_invalid")
        val now = clock.instant().epochSecond
        number("iat")?.let { if (it - SKEW_SECONDS > now) throw OidcFailure("oidc_token_invalid") }
        number("nbf")?.let { if (it - SKEW_SECONDS > now) throw OidcFailure("oidc_token_invalid") }
        return header to claims
    }

    private suspend fun signingKeys(kid: String?, algorithm: Algorithm, refresh: Boolean): List<PublicKey> {
        val set = lock.withLock {
            val now = clock.millis()
            val cached = keys
            // A key rotation shows up as an unknown key ID: fetch again, but not more than once a minute.
            if (cached != null && (if (refresh) now - cached.second < REFRESH_MILLIS else now - cached.second < CACHE_MILLIS)) cached.first
            else {
                val jwks = discovered?.first?.jwks ?: throw OidcFailure("oidc_unavailable")
                val fetched = getJson(jwks)["keys"] as? JsonArray ?: throw OidcFailure("oidc_unavailable")
                keys = fetched to now
                fetched
            }
        }
        return set.mapNotNull { it as? JsonObject }.filter { key ->
            fun field(name: String) = (key[name] as? JsonPrimitive)?.contentOrNull
            (kid == null || field("kid") == kid) && field("kty") == algorithm.keyType &&
                (field("use") == null || field("use") == "sig") && (field("alg") == null || field("alg") == algorithm.name)
        }.mapNotNull { algorithm.publicKey(it) }
    }

    private suspend fun getJson(url: String): JsonObject {
        val (status, body) = send(HttpRequest.newBuilder(URI(url)).timeout(Duration.ofSeconds(15)).header("Accept", "application/json").GET().build())
        if (status !in 200..299) throw OidcFailure("oidc_unavailable")
        return parse(body)
    }

    private suspend fun send(request: HttpRequest): Pair<Int, ByteArray> = withContext(Dispatchers.IO) {
        try {
            val response = http.send(request, HttpResponse.BodyHandlers.ofInputStream())
            val bytes = response.body().use { it.readNBytes(MAX_RESPONSE + 1) }
            if (bytes.size > MAX_RESPONSE) throw OidcFailure("oidc_unavailable")
            response.statusCode() to bytes
        } catch (failure: OidcFailure) {
            throw failure
        } catch (_: java.io.IOException) {
            throw OidcFailure("oidc_unavailable")
        }
    }

    private fun parse(bytes: ByteArray): JsonObject = try {
        json.parseToJsonElement(bytes.decodeToString(throwOnInvalidSequence = true)).jsonObject
    } catch (_: Exception) {
        throw OidcFailure("oidc_unavailable")
    }

    private fun decodeObject(part: String): JsonObject = try {
        json.parseToJsonElement(Base64.getUrlDecoder().decode(part).decodeToString(throwOnInvalidSequence = true)).jsonObject
    } catch (_: Exception) {
        throw OidcFailure("oidc_token_invalid")
    }

    companion object {
        private const val CACHE_MILLIS = 60 * 60 * 1000L
        private const val REFRESH_MILLIS = 60 * 1000L
        private const val SKEW_SECONDS = 120L
        /** A logout token older than this is refused, so the replay record can forget it after the same time. */
        private const val LOGOUT_AGE_SECONDS = 10 * 60L
        private const val LOGOUT_EVENT = "http://schemas.openid.net/event/backchannel-logout"
        private const val MAX_RESPONSE = 256 * 1024

        /** Strings found at a dotted claim path: one string, a list of strings, or a space-separated string. */
        internal fun claimValues(claims: JsonObject, path: String): Set<String> {
            var current: JsonElement? = claims
            for (segment in path.split('.')) current = (current as? JsonObject)?.get(segment)
            return when (val found = current) {
                is JsonArray -> found.mapNotNull { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content }.toSet()
                is JsonPrimitive -> if (found.isString) found.content.split(' ').filter(String::isNotEmpty).toSet() else emptySet()
                else -> emptySet()
            }
        }
    }
}

internal fun randomToken(): String = wordperch.server.install.secretToken()

/** An email in the shape `local@domain`, trimmed and in lower case, or null. Not a full RFC 5322 check: it only has to match. */
internal fun normalEmail(raw: String): String? = raw.trim().lowercase().takeIf {
    it.length in 3..254 && it.none { c -> c.isWhitespace() || c.isISOControl() } && it.count { c -> c == '@' } == 1 &&
        it.substringBefore('@').isNotEmpty() && '.' in it.substringAfter('@') && !it.endsWith('.')
}

private fun base64Url(bytes: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(bytes)
private fun enc(value: String) = URLEncoder.encode(value, StandardCharsets.UTF_8)
private fun form(vararg fields: Pair<String, String>) = fields.joinToString("&") { (k, v) -> enc(k) + "=" + enc(v) }

/** An asymmetric JWS algorithm (RFC 7518) and how to build its key from a JWK. */
internal sealed class Algorithm(val name: String, val keyType: String) {
    abstract fun publicKey(jwk: JsonObject): PublicKey?
    abstract fun signature(): Signature

    fun verifies(key: PublicKey, data: ByteArray, signature: ByteArray): Boolean = try {
        signature().run { initVerify(key); update(data); verify(signature) }
    } catch (_: java.security.GeneralSecurityException) {
        false
    }

    class Rsa(name: String, private val jca: String, private val pss: PSSParameterSpec? = null) : Algorithm(name, "RSA") {
        override fun publicKey(jwk: JsonObject): PublicKey? {
            val n = jwk.number("n") ?: return null
            val e = jwk.number("e") ?: return null
            if (n.bitLength() < 2048) return null
            return KeyFactory.getInstance("RSA").generatePublic(RSAPublicKeySpec(n, e)) as RSAPublicKey
        }
        override fun signature(): Signature = Signature.getInstance(jca).also { s -> pss?.let(s::setParameter) }
    }

    class Ec(name: String, private val curve: String, private val curveName: String, private val jca: String) : Algorithm(name, "EC") {
        override fun publicKey(jwk: JsonObject): PublicKey? {
            if ((jwk["crv"] as? JsonPrimitive)?.contentOrNull != curve) return null
            val x = jwk.number("x") ?: return null
            val y = jwk.number("y") ?: return null
            val parameters = AlgorithmParameters.getInstance("EC").apply { init(ECGenParameterSpec(curveName)) }
                .getParameterSpec(ECParameterSpec::class.java)
            return try {
                KeyFactory.getInstance("EC").generatePublic(ECPublicKeySpec(ECPoint(x, y), parameters))
            } catch (_: java.security.GeneralSecurityException) {
                null
            }
        }
        override fun signature(): Signature = Signature.getInstance(jca)
    }
}

private fun JsonObject.number(name: String): BigInteger? = (this[name] as? JsonPrimitive)?.contentOrNull?.let {
    try { BigInteger(1, Base64.getUrlDecoder().decode(it)) } catch (_: IllegalArgumentException) { null }
}

private fun pss(hash: String, mgf: MGF1ParameterSpec, salt: Int) = PSSParameterSpec(hash, "MGF1", mgf, salt, 1)

/** The algorithms an ID token may be signed with. "none" and the shared-secret HMAC family are refused. */
internal val algorithms: Map<String, Algorithm> = listOf(
    Algorithm.Rsa("RS256", "SHA256withRSA"),
    Algorithm.Rsa("RS384", "SHA384withRSA"),
    Algorithm.Rsa("RS512", "SHA512withRSA"),
    Algorithm.Rsa("PS256", "RSASSA-PSS", pss("SHA-256", MGF1ParameterSpec.SHA256, 32)),
    Algorithm.Rsa("PS384", "RSASSA-PSS", pss("SHA-384", MGF1ParameterSpec.SHA384, 48)),
    Algorithm.Ec("ES256", "P-256", "secp256r1", "SHA256withECDSAinP1363Format"),
    Algorithm.Ec("ES384", "P-384", "secp384r1", "SHA384withECDSAinP1363Format"),
).associateBy { it.name }
