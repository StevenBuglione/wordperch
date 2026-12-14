package wordperch.server.library

import wordperch.server.http.*
import wordperch.server.install.*

import io.ktor.http.ContentType
import io.ktor.http.Cookie
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.serialization.kotlinx.json.json
import io.ktor.server.application.Application
import io.ktor.server.application.ApplicationCall
import io.ktor.server.application.call
import io.ktor.server.application.install
import io.ktor.server.engine.embeddedServer
import io.ktor.server.http.content.staticFiles
import io.ktor.server.http.content.LocalPathContent
import io.ktor.server.plugins.partialcontent.PartialContent
import io.ktor.server.netty.Netty
import io.ktor.server.plugins.contentnegotiation.ContentNegotiation
import io.ktor.server.plugins.statuspages.StatusPages
import io.ktor.server.plugins.ratelimit.RateLimit
import io.ktor.server.plugins.ratelimit.RateLimitName
import io.ktor.server.plugins.ratelimit.rateLimit
import io.ktor.server.request.contentType
import io.ktor.server.request.receiveChannel
import io.ktor.server.response.header
import io.ktor.server.response.respond
import io.ktor.server.response.respondBytes
import io.ktor.server.response.respondRedirect
import io.ktor.server.routing.delete
import io.ktor.server.routing.get
import io.ktor.server.routing.patch
import io.ktor.server.routing.post
import io.ktor.server.routing.put
import io.ktor.server.routing.route
import io.ktor.server.routing.Route
import io.ktor.server.routing.routing
import io.ktor.utils.io.readBuffer
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.io.readByteArray
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.sql.SQLException
import java.time.Instant
import kotlin.io.path.Path
import kotlin.system.exitProcess
import kotlin.time.Duration.Companion.seconds
import wordperch.server.ServerContext

@Suppress("UNUSED_VARIABLE")
internal fun Route.sessionRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    get("/api/v2/capabilities") {
        call.privateResponse()
        val displayMajor = call.request.queryParameters["displayMajor"]
        if (displayMajor != null && displayMajor != "2") throw ReaderFailure("display_client_incompatible")
        call.respond(Features(2, setup?.active != null, 2))
    }
    get("/api/v2/reader/capabilities") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val result = library.readerCapabilities(call.request.cookies[readerCookie])
        call.privateResponse()
        call.respond(result)
    }
    rateLimit(readerSignInLimit) {
        post("/api/v2/auth/kavita") {
            val library = setup?.active
            val origin = call.request.headers[HttpHeaders.Origin]
            if (origin == null || origin !in config.origins) {
                call.error(HttpStatusCode.Forbidden, "untrusted_origin")
                return@post
            }
            if (library == null || !withContext(Dispatchers.IO) { store.claimed() }) {
                call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                return@post
            }
            if (!call.request.contentType().match(ContentType.Application.Json)) {
                call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
                return@post
            }
            val body = call.request.receiveChannel().readBuffer(513L).readByteArray()
            if (body.size > 512) {
                call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
                return@post
            }
            val request = try {
                Json.decodeFromString<SignInRequest>(body.decodeToString(throwOnInvalidSequence = true))
            } catch (_: IllegalArgumentException) {
                null
            }
            val username = request?.username?.trim().orEmpty()
            val password = request?.password.orEmpty()
            val withPassword = request != null && request.key.isBlank() && (username.isNotEmpty() || password.isNotEmpty())
            if (withPassword && (username.length !in 1..128 || password.length !in 1..256 || username.any(Char::isISOControl))) {
                call.error(HttpStatusCode.UnprocessableEntity, "invalid_credentials_format")
                return@post
            }
            val invitation = request?.invitation?.trim()?.takeIf(String::isNotEmpty)
            if (invitation != null && !claimFormat.matches(invitation)) {
                call.error(HttpStatusCode.UnprocessableEntity, "invalid_invitation_format")
                return@post
            }
            // The owner's browser admits its own Kavita account without an invitation (#76).
            val owner = withContext(Dispatchers.IO) { store.ownerForSession(call.request.cookies[cookieName]) } != null
            // With password sign-in off, readers sign in with the owner's provider; a new reader's invitation still
            // joins them once, so the owner can name their email before they first sign in (#138). The owner's own
            // browser can always reach its account.
            if (invitation == null && !owner && !withContext(Dispatchers.IO) { ctx.identity.passwordSignIn() }) {
                call.error(HttpStatusCode.Forbidden, "password_sign_in_off")
                return@post
            }
            // A username and password are traded for the account's key right away and then forgotten.
            val key = if (withPassword) library.kavitaKey(username, password) else request?.key?.trim().orEmpty()
            if (!key.matches(kavitaKeyFormat)) {
                call.error(HttpStatusCode.UnprocessableEntity, "invalid_key_format")
                return@post
            }
            val token = library.signIn(key, invitation, owner)
            call.response.cookies.append(Cookie(readerCookie, token, httpOnly = true, secure = origin.startsWith("https:"),
                maxAge = Store.READER_COOKIE_SECONDS, path = config.base.ifEmpty { "/" }, extensions = mapOf("SameSite" to "Strict")))
            call.privateResponse()
            call.respond(library.profile(token))
        }
    }
    post("/api/v2/auth/logout") {
        val library = setup?.active
        val origin = call.request.headers[HttpHeaders.Origin]
        if (origin == null || origin !in config.origins) {
            call.error(HttpStatusCode.Forbidden, "untrusted_origin")
            return@post
        }
        library?.signOut(call.request.cookies[readerCookie])
        call.response.cookies.append(Cookie(readerCookie, "", httpOnly = true, secure = origin.startsWith("https:"),
            maxAge = 0, expires = io.ktor.util.date.GMTDate(0), path = config.base.ifEmpty { "/" },
            extensions = mapOf("SameSite" to "Strict")))
        call.privateResponse()
        call.respond(HttpStatusCode.NoContent)
    }
    get("/api/v2/me") {
        val library = setup?.active
        val reader = call.request.cookies[readerCookie]
        if (reader != null && library != null) {
            call.privateResponse()
            call.respond(library.profile(reader))
            return@get
        }
        val name = withContext(Dispatchers.IO) { store.ownerForSession(call.request.cookies[cookieName]) }
        if (name == null) call.error(HttpStatusCode.Unauthorized, "sign_in_required")
        else {
            call.privateResponse()
            call.respond(Owner(name, "instance_administrator"))
        }
    }
}

