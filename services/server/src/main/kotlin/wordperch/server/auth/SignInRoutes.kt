package wordperch.server.auth

import wordperch.server.library.providerIdParam
import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.parseQueryString
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.call
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.request.contentType
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondRedirect
import io.ktor.server.routing.Route
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import kotlinx.coroutines.Dispatchers
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import wordperch.server.ServerContext
import wordperch.server.admin.owner
import wordperch.server.http.claimFormat
import wordperch.server.http.cookieName
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.http.oidcSignInLimit
import wordperch.server.http.sourceOwner
import wordperch.server.http.sourceRequest
import wordperch.server.http.trustedMutation
import wordperch.server.http.uuidFormat
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.ReaderFailure
import wordperch.server.library.activeSource
import java.security.MessageDigest
import java.time.Instant

/** The sign-in methods the sign-in screen offers. */
@Serializable internal data class SignInMethods(val kavita: Boolean = true, val oidc: OidcMethod? = null)
@Serializable internal data class OidcMethod(val name: String)

/** How the signed-in reader can sign in: Kavita always, and the identity provider once linked. */
@Serializable internal data class ReaderSignIn(val kavita: Boolean = true, val oidc: OidcMethod? = null, val linked: OidcLink? = null)
@Serializable internal data class OidcLink(val linkedAt: Long, val signedInAt: Long? = null)

/** The owner's view of one reader's permissions, with the libraries their Kavita account lists to choose from. */
@Serializable internal data class ReaderPermissionsPage(
    val reader: String,
    val name: String,
    val permissions: ReaderPermissions,
    val libraries: List<wordperch.server.library.ReaderLibrary>,
    /** False when Kavita could not list the reader's libraries just now; the saved choice still applies. */
    val librariesAvailable: Boolean = true,
    val oidcLinked: Boolean = false,
    /** The reader's totals: counts and reported costs only, never what they asked about. */
    val usage: wordperch.study.UsageSummary? = null,
)

private const val PENDING_SECONDS = 10 * 60L
private const val LOGOUT_BODY_BYTES = 32_768L
private const val bindingCookie = "wordperch-oidc"

/**
 * OpenID Connect sign-in beside the Kavita sign-in. A signed-in reader links their identity-provider account once;
 * from then on it signs them in. The browser goes to [start] by navigation and comes back to the callback, which ends
 * on the reader app with a result code and never a token in the address.
 */
internal fun signInRoutes(route: Route, ctx: ServerContext) = with(route) {
    val store = ctx.store
    val config = ctx.config
    val base = config.base

    get("/api/v2/auth/methods") {
        call.privateResponse()
        call.respond(SignInMethods(oidc = ctx.oidc?.let { OidcMethod(it.settings.name) }))
    }

    rateLimit(oidcSignInLimit) {
        get("/api/v2/auth/oidc/start") {
            val oidc = ctx.oidc ?: return@get call.error(HttpStatusCode.NotFound, "oidc_not_configured")
            val intent = call.request.queryParameters["intent"] ?: "sign-in"
            if (intent !in setOf("sign-in", "link")) return@get call.error(HttpStatusCode.BadRequest, "invalid_oidc_intent")
            if (!withContext(Dispatchers.IO) { store.claimed() }) return@get call.finish(base, "reader_unavailable")
            // Linking needs a reader signed in here; the reader cookie is SameSite=Strict, so another site can't start it.
            val principal = if (intent == "link") {
                ctx.setup?.active?.principalOf(call.request.cookies[readerCookie]) ?: return@get call.finish(base, "sign_in_required")
            } else null
            val authorization = try { oidc.authorization() } catch (failure: OidcFailure) { return@get call.finish(base, failure.reason) }
            val binding = randomToken()
            withContext(Dispatchers.IO) {
                store.transaction { db ->
                    val now = Instant.now().epochSecond
                    db.prepareStatement("DELETE FROM oidc_pending WHERE expires_at<=?").use { it.setLong(1, now); it.executeUpdate() }
                    db.prepareStatement("INSERT INTO oidc_pending VALUES(?,?,?,?,?,?)").use {
                        it.setBytes(1, verifier(authorization.state))
                        it.setBytes(2, verifier(binding))
                        it.setString(3, authorization.codeVerifier)
                        it.setString(4, authorization.nonce)
                        it.setString(5, principal)
                        it.setLong(6, now + PENDING_SECONDS)
                        it.executeUpdate()
                    }
                }
            }
            // Binds the flow to this browser, so a callback started elsewhere can't sign this browser in (login CSRF).
            // Lax, because the provider sends the browser back with a cross-site navigation.
            call.response.cookies.append(Cookie(bindingCookie, binding, httpOnly = true, secure = oidc.settings.redirectUri.startsWith("https:"),
                maxAge = PENDING_SECONDS.toInt(), path = "$base/api/v2/auth/oidc", extensions = mapOf("SameSite" to "Lax")))
            call.privateResponse()
            call.respondRedirect(authorization.url)
        }

        get("/api/v2/auth/oidc/callback") {
            val oidc = ctx.oidc ?: return@get call.error(HttpStatusCode.NotFound, "oidc_not_configured")
            val secure = oidc.settings.redirectUri.startsWith("https:")
            val binding = call.request.cookies[bindingCookie]
            call.response.cookies.append(Cookie(bindingCookie, "", httpOnly = true, secure = secure, maxAge = 0,
                expires = io.ktor.util.date.GMTDate(0), path = "$base/api/v2/auth/oidc", extensions = mapOf("SameSite" to "Lax")))
            val parameters = call.request.queryParameters
            val state = parameters["state"]?.takeIf(claimFormat::matches) ?: return@get call.finish(base, "oidc_state_invalid")
            val pending = withContext(Dispatchers.IO) {
                store.transaction { db ->
                    db.prepareStatement("DELETE FROM oidc_pending WHERE state_verifier=? RETURNING binding_verifier,code_verifier,nonce,principal_id,expires_at").use {
                        it.setBytes(1, verifier(state))
                        it.executeQuery().use { rows ->
                            if (rows.next()) Pending(rows.getBytes(1), rows.getString(2), rows.getString(3), rows.getString(4), rows.getLong(5)) else null
                        }
                    }
                }
            }
            if (pending == null || pending.expiresAt <= Instant.now().epochSecond || binding == null || !claimFormat.matches(binding) ||
                !MessageDigest.isEqual(pending.binding, verifier(binding))) return@get call.finish(base, "oidc_state_invalid")
            parameters["error"]?.let { return@get call.finish(base, if (it == "access_denied") "oidc_cancelled" else "oidc_failed") }
            val code = parameters["code"]?.takeIf { it.isNotEmpty() && it.length <= 2048 } ?: return@get call.finish(base, "oidc_failed")
            val identity = try {
                oidc.complete(code, pending.codeVerifier, pending.nonce)
            } catch (failure: OidcFailure) {
                return@get call.finish(base, failure.reason)
            }
            val role = identity.role ?: return@get call.finish(base, "oidc_role_denied")
            val now = Instant.now().epochSecond

            if (pending.principal != null) {
                val linked = withContext(Dispatchers.IO) {
                    store.transaction { db ->
                        val holder = linkedReader(db, identity)
                        if (holder != null && holder != pending.principal) return@transaction false
                        // One account per provider for each reader: linking another replaces the first.
                        db.prepareStatement("DELETE FROM reader_oidc_identity WHERE principal_id=? AND issuer=?").use {
                            it.setString(1, pending.principal)
                            it.setString(2, identity.issuer)
                            it.executeUpdate()
                        }
                        db.prepareStatement("INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,?,?,?)").use {
                            it.setString(1, identity.issuer)
                            it.setString(2, identity.subject)
                            it.setString(3, pending.principal)
                            it.setString(4, role)
                            it.setLong(5, now)
                            it.executeUpdate()
                        }
                        true
                    }
                }
                return@get call.finish(base, if (linked) "oidc_linked" else "oidc_identity_in_use")
            }

            val principal = withContext(Dispatchers.IO) {
                store.transaction { db ->
                    linkedReader(db, identity)?.also { reader ->
                        db.prepareStatement("UPDATE reader_oidc_identity SET role=?,signed_in_at=? WHERE issuer=? AND subject=?").use {
                            it.setString(1, role)
                            it.setLong(2, now)
                            it.setString(3, identity.issuer)
                            it.setString(4, identity.subject)
                            it.executeUpdate()
                        }
                    }
                }
            }
            val readerToken = principal?.let { reader ->
                val library = ctx.setup?.active ?: return@get call.finish(base, "reader_unavailable")
                try { library.signInLinked(reader) } catch (failure: ReaderFailure) { return@get call.finish(base, failure.reason) }
            }
            val ownerToken = if (role == "administrator") withContext(Dispatchers.IO) { store.issueOwnerSession() } else null
            if (readerToken == null && ownerToken == null) return@get call.finish(base, "oidc_not_linked")
            // Recorded before the browser gets anything, so every session from this sign-in ends when the provider ends it.
            ctx.providerSessions?.let { sessions ->
                withContext(Dispatchers.IO) { sessions.record(identity, role, principal.takeIf { readerToken != null }, readerToken, ownerToken) }
            }
            readerToken?.let {
                call.response.cookies.append(Cookie(readerCookie, it, httpOnly = true, secure = secure, maxAge = Store.READER_COOKIE_SECONDS,
                    path = base.ifEmpty { "/" }, extensions = mapOf("SameSite" to "Strict")))
            }
            ownerToken?.let {
                call.response.cookies.append(Cookie(cookieName, it, httpOnly = true, secure = secure, maxAge = Store.SESSION_SECONDS,
                    path = base.ifEmpty { "/" }, extensions = mapOf("SameSite" to "Strict")))
            }
            call.finish(base, if (readerToken != null) "signed_in" else "owner_signed_in")
        }
    }

    // The provider calls this from its own server when an account signs out or loses access there
    // (OpenID Connect Back-Channel Logout 1.0). It carries no cookie; the signed logout token is the authority.
    rateLimit(oidcSignInLimit) {
        post("/api/v2/auth/oidc/backchannel-logout") {
            call.response.header(HttpHeaders.CacheControl, "no-store")
            val sessions = ctx.providerSessions ?: return@post call.error(HttpStatusCode.NotFound, "oidc_not_configured")
            if (!call.request.contentType().match(ContentType.Application.FormUrlEncoded)) {
                return@post call.error(HttpStatusCode.UnsupportedMediaType, "expected_form")
            }
            val body = call.request.receiveChannel().readBuffer(LOGOUT_BODY_BYTES + 1).readByteArray()
            if (body.size > LOGOUT_BODY_BYTES) return@post call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
            val token = try {
                parseQueryString(body.decodeToString(throwOnInvalidSequence = true)).getAll("logout_token")?.singleOrNull()
            } catch (_: Exception) { null } ?: return@post call.error(HttpStatusCode.BadRequest, "invalid_request")
            try {
                withContext(Dispatchers.IO) { sessions.logout(token) }
            } catch (failure: OidcFailure) {
                // The provider can retry an unreachable key set; anything else about the token is final.
                return@post call.error(
                    if (failure.reason == "oidc_unavailable") HttpStatusCode.ServiceUnavailable else HttpStatusCode.BadRequest,
                    if (failure.reason == "oidc_unavailable") "oidc_unavailable" else "invalid_request",
                )
            }
            call.respond(HttpStatusCode.OK, "")
        }
    }

    get("/api/v2/me/sign-in") {
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val principal = library.principalOf(call.request.cookies[readerCookie]) ?: throw ReaderFailure("sign_in_required")
        val oidc = ctx.oidc
        val link = if (oidc == null) null else withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                db.prepareStatement("SELECT linked_at,signed_in_at FROM reader_oidc_identity WHERE principal_id=? AND issuer=?").use {
                    it.setString(1, principal)
                    it.setString(2, oidc.settings.issuer)
                    it.executeQuery().use { rows -> if (rows.next()) OidcLink(rows.getLong(1), rows.getLong(2).takeIf { rows.getObject(2) != null }) else null }
                }
            }
        }
        call.privateResponse()
        call.respond(ReaderSignIn(oidc = oidc?.let { OidcMethod(it.settings.name) }, linked = link))
    }
    delete("/api/v2/me/sign-in/oidc") {
        if (!call.trustedMutation(config)) return@delete
        val library = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")
        val principal = library.principalOf(call.request.cookies[readerCookie]) ?: throw ReaderFailure("sign_in_required")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                db.prepareStatement("DELETE FROM reader_oidc_identity WHERE principal_id=?").use { it.setString(1, principal); it.executeUpdate() }
            }
        }
        call.privateResponse()
        call.respond(HttpStatusCode.NoContent)
    }

    get("/api/v2/admin/readers/{id}/permissions") {
        call.owner(ctx) ?: return@get
        val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
        call.privateResponse()
        call.respond(permissionsPage(ctx, id))
    }
    // Totals per reader for the owner: counts and reported costs, never tasks, books, models or times.
    get("/api/v2/admin/intelligence/usage") {
        call.owner(ctx) ?: return@get
        val totals = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val source = activeSource(db) ?: return@use emptyList()
                val now = Instant.now().epochSecond
                db.prepareStatement("SELECT id,name FROM library_reader WHERE connection_id=? ORDER BY name COLLATE NOCASE,id").use {
                    it.setString(1, source.id)
                    it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1) to rows.getString(2)) } }
                }.map { (id, name) -> wordperch.study.ReaderUsage(id, name,
                    // A reader's spend on their own key is theirs alone (#17).
                    wordperch.server.providers.Intelligence.summary(db, id, now).copy(spend = emptyList())) }
            }
        }
        call.privateResponse()
        call.respond(totals)
    }
    put("/api/v2/admin/readers/{id}/permissions") {
        call.sourceOwner(store, config) ?: return@put
        val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
        val input = call.sourceRequest<ReaderPermissions>("invalid_permissions", 16_384) ?: return@put
        if (input.libraries != null && (input.libraries.size > 1000 || input.libraries.any { providerIdParam(it) == null }) || !input.limitsValid())
            return@put call.error(HttpStatusCode.UnprocessableEntity, "invalid_permissions")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")
                ReaderPermissionStore.write(db, id, input, Instant.now().epochSecond)
            }
        }
        call.privateResponse()
        call.respond(permissionsPage(ctx, id))
    }
}

private data class Pending(val binding: ByteArray, val codeVerifier: String, val nonce: String, val principal: String?, val expiresAt: Long)

private fun linkedReader(db: java.sql.Connection, identity: OidcIdentity): String? =
    db.prepareStatement("SELECT principal_id FROM reader_oidc_identity WHERE issuer=? AND subject=?").use {
        it.setString(1, identity.issuer)
        it.setString(2, identity.subject)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    }

/** A reader of the active library, by ID. */
private fun readerName(db: java.sql.Connection, id: String): String? {
    val source = activeSource(db) ?: return null
    return db.prepareStatement("SELECT name FROM library_reader WHERE id=? AND connection_id=?").use {
        it.setString(1, id)
        it.setString(2, source.id)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    }
}

private suspend fun permissionsPage(ctx: ServerContext, id: String): ReaderPermissionsPage {
    var usage: wordperch.study.UsageSummary? = null
    val (name, permissions, linked) = withContext(Dispatchers.IO) {
        ctx.store.dataSource.connection.use { db ->
            usage = wordperch.server.providers.Intelligence.summary(db, id, Instant.now().epochSecond)
            val name = readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")
            val linked = db.prepareStatement("SELECT 1 FROM reader_oidc_identity WHERE principal_id=?").use {
                it.setString(1, id)
                it.executeQuery().use { rows -> rows.next() }
            }
            Triple(name, ReaderPermissionStore.read(db, id), linked)
        }
    }
    val libraries = try {
        ctx.setup?.active?.kavitaLibrariesOf(id)
    } catch (_: wordperch.plugin.api.library.LibraryFailure) {
        null
    } catch (_: ReaderFailure) {
        null
    } catch (_: java.security.GeneralSecurityException) {
        null
    }
    return ReaderPermissionsPage(id, name, permissions, libraries.orEmpty(), libraries != null, linked, usage)
}

/** Ends a browser sign-in on the reader app. Only a short result code goes in the address. */
private suspend fun ApplicationCall.finish(base: String, result: String) {
    privateResponse()
    respondRedirect("$base/reader/?signin=$result")
}
