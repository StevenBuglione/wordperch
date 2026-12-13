package wordperch.connector

import com.nimbusds.jose.JWSAlgorithm
import com.nimbusds.jose.jwk.JWKSet
import com.nimbusds.jwt.SignedJWT
import com.nimbusds.oauth2.sdk.id.ClientID
import com.nimbusds.oauth2.sdk.id.Issuer
import com.nimbusds.openid.connect.sdk.Nonce
import com.nimbusds.openid.connect.sdk.validators.IDTokenValidator
import kotlinx.serialization.json.*
import java.time.Instant

/** No API keys, login hints, cookie access or ambient CLI sessions. Scope comes from the exchange. */
internal class ChatGpt(
    private val vault: Vault, private val http: Transport,
    private val now: () -> Long = { Instant.now().epochSecond },
) {
    enum class Grant { IDENTITY_ONLY, PLAN }

    fun connect(account: Account, login: BrowserLogin): Grant = checked(Problem.STORAGE) {
        require(account.route == Route.CHATGPT)
        val previous = vault.exclusive { vault.connection(account) }
        check(previous?.session == null && previous?.recovery == null)
        val authorization = login.chatGPT(vault.hostId(), previous?.registration)
        val client = requireNotNull(authorization.client)
        val reserved = vault.beginExchange(account, previous)
        val response = http.json(Call(Endpoint.TOKEN, form(
            "grant_type" to "authorization_code", "client_id" to client, "code" to authorization.code,
            "code_verifier" to authorization.verifier, "redirect_uri" to authorization.redirect,
            "resource" to RESOURCE,
        )))
        try {
            val registration = verifiedIdentity(response, client, authorization.nonce)
            if (previous != null && registration != previous.registration) throw ProviderFailure(Problem.IDENTITY)
            val session = session(response)
            vault.exclusive {
                if (vault.connection(account)?.revision != reserved?.revision) throw ProviderFailure(Problem.STALE)
                vault.save(account, Connection(registration, session))
            }
            if (session.plan) Grant.PLAN else Grant.IDENTITY_ONLY
        } catch (failure: Exception) {
            revokeIssued(client, response)
            // Only a confirmed cleanup can resolve an interrupted exchange automatically.
            if (reserved?.recovery == Recovery.CHECK_PROVIDER) vault.exclusive {
                if (vault.connection(account)?.revision == reserved.revision) vault.clearReview(account, reserved)
            }
            throw failure
        }
    }

    private fun verifiedIdentity(response: JsonObject, client: String, nonce: String?): Registration =
        checked(Problem.IDENTITY) {
            val token = SignedJWT.parse(response.string("id_token").opaque(16384))
            require(token.header.algorithm == JWSAlgorithm.RS256)
            val keys = JWKSet.parse(http.send(Call(Endpoint.KEYS)))
            val validator = IDTokenValidator(Issuer(ISSUER), ClientID(client), JWSAlgorithm.RS256, keys)
            validator.maxClockSkew = 0
            val claims = validator.validate(token, nonce?.let { Nonce(it) })
            val jwt = token.jwtClaimsSet
            require(jwt.audience == listOf(client) && jwt.issuer == ISSUER)
            require(jwt.expirationTime.toInstant().epochSecond > now() && jwt.issueTime.toInstant().epochSecond <= now() + 30)
            require(jwt.getStringClaim("azp")?.let { it == client } != false)
            if (nonce != null) require(jwt.getStringClaim("nonce") == nonce)
            Registration(client, claims.subject.value.opaque(255))
        }

    private fun session(response: JsonObject, old: Session? = null): Session = checked(Problem.SIGN_IN) {
        require(response.string("token_type").equals("Bearer", ignoreCase = true))
        val lifetime = response.number("expires_in").longValueExact()
        require(lifetime in 1..31_536_000)
        val scopes = response.optional("scope")?.split(' ')?.toSet()
        val plan = if ("scope" !in response && old != null) old.plan else
            scopes != null && "resource.invoke" in scopes && "chatgpt.tokens.use.direct" in scopes
        val refresh = if ("refresh_token" in response) response.string("refresh_token").opaque(8192) else old?.refresh
        Session(response.string("access_token").opaque(16384), now() + lifetime, refresh, plan)
    }

    /** Disarm the previous token before making the network call. A crash or lost response
     * requires deliberate reauthorization rather than replay of a possibly rotated token. */
    private fun active(account: Account): Session {
        val current = vault.connection(account) ?: throw ProviderFailure(Problem.SIGN_IN)
        val session = current.usableSession ?: throw ProviderFailure(Problem.SIGN_IN)
        if (!session.plan) throw ProviderFailure(Problem.PLAN)
        if (session.expires > now() + 60) return session
        val client = requireNotNull(current.registration).client
        val refresh = session.refresh ?: throw ProviderFailure(Problem.SIGN_IN)
        val pending = Connection(current.registration, recovery = if (account.personal) Recovery.CHECK_PROVIDER else null)
        vault.save(account, pending)
        val response = http.json(Call(Endpoint.TOKEN, form(
            "grant_type" to "refresh_token", "client_id" to client, "refresh_token" to refresh, "resource" to RESOURCE,
        )))
        val next = try {
            if ("id_token" in response && verifiedIdentity(response, client, null) != current.registration)
                throw ProviderFailure(Problem.IDENTITY)
            session(response, session).also { updated ->
                val preferred = if (updated.plan) current.preferred else null
                vault.save(account, Connection(current.registration, updated, preferred = preferred))
            }
        } catch (failure: Exception) {
            revokeIssued(client, response)
            if (account.personal) vault.clearReview(account, pending)
            throw failure
        }
        if (!next.plan) throw ProviderFailure(Problem.PLAN)
        return next
    }

    fun catalog(account: Account, qualified: Set<String>): List<Choice> =
        visible(account).filter { it.slug in qualified }

    fun visibleCount(account: Account): Int = visible(account).size

    internal fun visible(account: Account): List<Choice> = checked(Problem.STORAGE) {
        require(account.route == Route.CHATGPT)
        vault.exclusive { visibleLocked(account) }
    }

    /** The menu and its authorizing session revision must be read under the same lock. */
    internal fun visibleLocked(account: Account): List<Choice> {
        require(account.route == Route.CHATGPT)
        val token = active(account)
        val list = try {
            http.json(Call(Endpoint.MODELS, bearer = token.bearer))
        } catch (failure: ProviderFailure) {
            if (failure.problem == Problem.SIGN_IN) disconnectLocked(account)
            throw failure
        }
        return checked(Problem.INCOMPATIBLE) {
            list.getValue("models").jsonArray.mapNotNull {
                val model = it.jsonObject
                if (model.optional("visibility") != "list") return@mapNotNull null
                val slug = model.string("slug")
                Choice(slug, model.string("display_name"), model.modalities())
            }.also { models -> require(models.distinctBy { it.slug }.size == models.size) }
        }
    }

    /** Returns true only for a confirmed remote revocation. Keep the registration for sign-in. */
    fun disconnect(account: Account): Boolean = checked(Problem.STORAGE) {
        require(account.route == Route.CHATGPT)
        vault.exclusive { disconnectLocked(account) }
    }

    private fun disconnectLocked(account: Account): Boolean {
        val current = vault.connection(account) ?: return false
        val session = current.session ?: return false
        val registration = requireNotNull(current.registration)
        if (!account.personal) return try { revoke(registration.client, session.refresh) }
            finally { vault.save(account, Connection(registration)) }
        // A retry only needs the refresh token. Discard the access token before I/O.
        val closing = Session("", 0, refresh = session.refresh)
        vault.save(account, Connection(registration, closing, recovery = Recovery.CLOSING))
        val confirmed = revoke(registration.client, session.refresh)
        val review = if (confirmed) null else Recovery.CHECK_PROVIDER
        vault.save(account, Connection(registration, recovery = review))
        return confirmed
    }

    private fun revokeIssued(client: String, response: JsonObject) {
        val token = runCatching { response.optional("refresh_token") }.getOrNull()
        if (!revoke(client, token)) throw ProviderFailure(Problem.REVOKE)
    }

    private fun revoke(client: String, refresh: String?): Boolean {
        if (refresh == null) return false
        val call = Call(Endpoint.REVOKE, form(
            "token" to refresh, "token_type_hint" to "refresh_token", "client_id" to client,
        ))
        return try {
            http.send(call).isEmpty()
        } catch (failure: ProviderFailure) {
            if (failure.problem != Problem.NETWORK) return false
            // Revocation is idempotent. Never retry an exchange, a refresh or a model request.
            try {
                Thread.sleep(500)
                http.send(call).isEmpty()
            } catch (_: Exception) { false }
        } catch (_: Exception) { false }
    }
}
