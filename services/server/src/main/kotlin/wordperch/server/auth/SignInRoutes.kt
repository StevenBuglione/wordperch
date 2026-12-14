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
    /** The email the owner expects this reader to sign in with at the provider (#138). */
    val signInEmail: String? = null,
    /** "owner" when the owner set these by hand, "groups" when the provider's groups did, or null for the default. */
    val setBy: String? = null,
    /** The provider groups named at the reader's last sign-in. */
    val groups: List<String> = emptyList(),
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
        call.respond(SignInMethods(kavita = ctx.identity.passwordSignIn(), oidc = ctx.oidc?.let { OidcMethod(it.settings.name) }))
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
                    // Not linked yet: a verified email the owner gave a reader links the account to them now (#138).
                    (linkedReader(db, identity) ?: emailMatch(db, identity, role, now))?.also { reader ->
                        db.prepareStatement("UPDATE reader_oidc_identity SET role=?,signed_in_at=?,groups=? WHERE issuer=? AND subject=?").use {
                            it.setString(1, role)
                            it.setLong(2, now)
                            it.setString(3, kotlinx.serialization.json.Json.encodeToString(identity.groups.sorted()))
                            it.setString(4, identity.issuer)
                            it.setString(5, identity.subject)
                            it.executeUpdate()
                        }
                        // The provider's groups set what the reader may do, unless the owner set it by hand.
                        GroupPermissions.apply(db, reader, identity.groups, now)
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
        call.respond(ReaderSignIn(kavita = ctx.identity.passwordSignIn(), oidc = oidc?.let { OidcMethod(it.settings.name) }, linked = link))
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
    // Hands a reader back to the provider's groups: the owner's own choice for them is dropped (#138).
    delete("/api/v2/admin/readers/{id}/permissions") {
        call.sourceOwner(store, config) ?: return@delete
        val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")
                val current = ReaderPermissionStore.read(db, id)
                val now = Instant.now().epochSecond
                // Kept limits stay; the rest comes from the groups the provider last named, or the default.
                ReaderPermissionStore.write(db, id, ReaderPermissions.ALL.copy(dailyRequests = current.dailyRequests,
                    monthlyRequests = current.monthlyRequests), now, setBy = "groups")
                GroupPermissions.apply(db, id, lastGroups(db, id), now)
            }
        }
        call.privateResponse()
        call.respond(permissionsPage(ctx, id))
    }
    // The email the owner expects a reader to sign in with; a provider account with that verified email is theirs.
    put("/api/v2/admin/readers/{id}/sign-in") {
        call.sourceOwner(store, config) ?: return@put
        val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
        val input = call.sourceRequest<ReaderSignInEmail>("invalid_email", 1_024) ?: return@put
        val email = input.email?.takeIf(String::isNotBlank)?.let { normalEmail(it) ?: return@put call.error(HttpStatusCode.UnprocessableEntity, "invalid_email") }
        val kept = withContext(Dispatchers.IO) {
            store.transaction { db ->
                readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")
                SignInEmails.set(db, id, email, Instant.now().epochSecond)
            }
        }
        if (!kept) return@put call.error(HttpStatusCode.Conflict, "email_in_use")
        call.privateResponse()
        call.respond(permissionsPage(ctx, id))
    }
    // The owner unlinks a reader's provider account; it can be linked again by email or by the reader.
    delete("/api/v2/admin/readers/{id}/sign-in/oidc") {
        call.sourceOwner(store, config) ?: return@delete
        val id = call.parameters["id"]?.takeIf(uuidFormat::matches) ?: throw ReaderFailure("provider_reader_not_found")
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")
                db.prepareStatement("DELETE FROM reader_oidc_identity WHERE principal_id=?").use { it.setString(1, id); it.executeUpdate() }
            }
        }
        call.privateResponse()
        call.respond(permissionsPage(ctx, id))
    }

    // The owner's identity provider, password sign-in and group permissions (#138).
    get("/api/v2/admin/sign-in") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.identity.body() })
    }
    put("/api/v2/admin/sign-in") {
        call.sourceOwner(store, config) ?: return@put
        val input = call.sourceRequest<IdentitySetupChange>("oidc_misconfigured", 16_384) ?: return@put
        ctx.identity.save(input, Instant.now().epochSecond)?.let { reason ->
            return@put call.error(if (reason == "oidc_managed_by_environment") HttpStatusCode.Conflict else HttpStatusCode.UnprocessableEntity, reason)
        }
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.identity.body() })
    }
    delete("/api/v2/admin/sign-in") {
        call.sourceOwner(store, config) ?: return@delete
        withContext(Dispatchers.IO) { ctx.identity.remove() }?.let { return@delete call.error(HttpStatusCode.Conflict, it) }
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.identity.body() })
    }
    put("/api/v2/admin/sign-in/password") {
        call.sourceOwner(store, config) ?: return@put
        val input = call.sourceRequest<PasswordSignInChange>("invalid_request", 256) ?: return@put
        withContext(Dispatchers.IO) { ctx.identity.passwordSignIn(input.on) }?.let { return@put call.error(HttpStatusCode.Conflict, it) }
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.identity.body() })
    }
    put("/api/v2/admin/sign-in/groups") {
        call.sourceOwner(store, config) ?: return@put
        val input = call.sourceRequest<List<GroupPermission>>("invalid_permissions", 65_536) ?: return@put
        if (!GroupPermissions.valid(input)) return@put call.error(HttpStatusCode.UnprocessableEntity, "invalid_permissions")
        withContext(Dispatchers.IO) {
            store.transaction { db -> GroupPermissions.replace(db, input, Instant.now().epochSecond) }
        }
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { ctx.identity.body() })
    }
}

@Serializable internal data class ReaderSignInEmail(val email: String? = null)

/** The groups the provider named at the reader's last sign-in. */
private fun lastGroups(db: java.sql.Connection, principal: String): Set<String> =
    db.prepareStatement("SELECT groups FROM reader_oidc_identity WHERE principal_id=? AND groups IS NOT NULL ORDER BY signed_in_at DESC LIMIT 1").use {
        it.setString(1, principal)
        it.executeQuery().use { rows ->
            if (!rows.next()) emptySet()
            else runCatching { kotlinx.serialization.json.Json.decodeFromString<List<String>>(rows.getString(1)).toSet() }.getOrDefault(emptySet())
        }
    }

/**
 * The reader the owner named by [identity]'s verified email, linked to it now; null when no reader has that email,
 * or that reader already has another account at this provider (the owner unlinks it first).
 */
private fun emailMatch(db: java.sql.Connection, identity: OidcIdentity, role: String, now: Long): String? {
    val email = identity.email ?: return null
    val reader = SignInEmails.reader(db, email) ?: return null
    val taken = db.prepareStatement("SELECT 1 FROM reader_oidc_identity WHERE principal_id=? AND issuer=?").use {
        it.setString(1, reader)
        it.setString(2, identity.issuer)
        it.executeQuery().use { rows -> rows.next() }
    }
    if (taken) return null
    db.prepareStatement("INSERT INTO reader_oidc_identity(issuer,subject,principal_id,role,linked_at) VALUES(?,?,?,?,?)").use {
        it.setString(1, identity.issuer)
        it.setString(2, identity.subject)
        it.setString(3, reader)
        it.setString(4, role)
        it.setLong(5, now)
        it.executeUpdate()
    }
    return reader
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
    var email: String? = null
    var setBy: String? = null
    var groups: Set<String> = emptySet()
    val (name, permissions, linked) = withContext(Dispatchers.IO) {
        ctx.store.dataSource.connection.use { db ->
            usage = wordperch.server.providers.Intelligence.summary(db, id, Instant.now().epochSecond)
            val name = readerName(db, id) ?: throw ReaderFailure("provider_reader_not_found")
            val linked = db.prepareStatement("SELECT 1 FROM reader_oidc_identity WHERE principal_id=?").use {
                it.setString(1, id)
                it.executeQuery().use { rows -> rows.next() }
            }
            email = SignInEmails.of(db, id)
            setBy = ReaderPermissionStore.setBy(db, id)
            groups = lastGroups(db, id)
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
    return ReaderPermissionsPage(id, name, permissions, libraries.orEmpty(), libraries != null, linked,
        signInEmail = email, setBy = setBy, groups = groups.sorted(), usage = usage)
}

/** Ends a browser sign-in on the reader app. Only a short result code goes in the address. */
private suspend fun ApplicationCall.finish(base: String, result: String) {
    privateResponse()
    respondRedirect("$base/reader/?signin=$result")
}
