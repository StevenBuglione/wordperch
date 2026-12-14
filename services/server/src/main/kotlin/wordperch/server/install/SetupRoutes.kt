package wordperch.server.install

import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.server.admin.owner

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
internal fun Route.setupRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    post("/api/v2/setup/claim") {
        val origin = call.request.headers[HttpHeaders.Origin]
        if (origin !in config.origins || origin == null) {
            call.error(HttpStatusCode.Forbidden, "untrusted_origin")
            return@post
        }
        if (!call.request.contentType().match(ContentType.Application.Json)) {
            call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
            return@post
        }
        val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
        if (body.size > 2048) {
            call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
            return@post
        }
        val request = try {
            Json.decodeFromString<ClaimRequest>(body.decodeToString(throwOnInvalidSequence = true))
        } catch (_: IllegalArgumentException) {
            call.error(HttpStatusCode.BadRequest, "invalid_claim_request")
            return@post
        }
        val name = request.name.trim()
        if (!claimFormat.matches(request.code) || name.length !in 1..80 || name.any { it.isISOControl() }) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_claim_request")
            return@post
        }
        when (val result = withContext(Dispatchers.IO) { store.claim(request.code, name) }) {
            is Claim.Success -> {
                call.response.cookies.append(Cookie(
                    name = cookieName, value = result.session, httpOnly = true, secure = origin.startsWith("https:"),
                    maxAge = Store.SESSION_SECONDS, path = config.base.ifEmpty { "/" },
                    extensions = mapOf("SameSite" to "Strict"),
                ))
                call.privateResponse()
                call.respond(HttpStatusCode.Created, SetupStatus("owner_ready"))
            }
            Claim.Invalid -> call.error(HttpStatusCode.Unauthorized, "claim_invalid_or_expired")
            Claim.Unavailable -> call.error(HttpStatusCode.Conflict, "owner_exists")
            Claim.RateLimited -> call.error(HttpStatusCode.TooManyRequests, "issue_new_claim_code")
        }
    }
    get("/api/v2/setup/status") {
        val state = withContext(Dispatchers.IO) { if (store.claimed()) "owner_exists" else "claim_required" }
        call.privateResponse()
        call.respond(SetupStatus(state))
    }
    post("/api/v2/admin/library") {
        val origin = call.request.headers[HttpHeaders.Origin]
        if (origin == null || origin !in config.origins) {
            call.error(HttpStatusCode.Forbidden, "untrusted_origin")
            return@post
        }
        val owner = withContext(Dispatchers.IO) { store.ownerForSession(call.request.cookies[cookieName]) }
        if (owner == null) {
            call.error(HttpStatusCode.Forbidden, "owner_required")
            return@post
        }
        if (setup == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@post
        }
        if (!call.request.contentType().match(ContentType.Application.Json)) {
            call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
            return@post
        }
        val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
        if (body.size > 2048) {
            call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
            return@post
        }
        val request = try {
            Json.decodeFromString<LibraryConfiguration>(body.decodeToString(throwOnInvalidSequence = true))
        } catch (_: IllegalArgumentException) {
            call.error(HttpStatusCode.BadRequest, "invalid_library_configuration")
            return@post
        }
        if (request.origin.length > 768 || !request.authKey.trim().matches(kavitaKeyFormat)) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_library_configuration")
            return@post
        }
        call.privateResponse()
        call.respond(setup.configure(request.origin, request.authKey.trim()))
    }
    post("/api/v2/admin/library/replacement/preview") {
        val owner = call.sourceOwner(store, config) ?: return@post
        val library = setup ?: throw ReaderFailure("source_not_configured")
        val request = call.sourceRequest<LibraryConfiguration>() ?: return@post
        if (request.origin.length > 768 || !request.authKey.trim().matches(kavitaKeyFormat)) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_library_configuration")
            return@post
        }
        call.privateResponse()
        call.respond(library.reviewReplacement(owner, request.origin, request.authKey.trim()))
    }
    post("/api/v2/admin/library/replacement/activate") {
        val owner = call.sourceOwner(store, config) ?: return@post
        val library = setup ?: throw ReaderFailure("source_not_configured")
        val request = call.sourceRequest<SourceReplacementInput>() ?: return@post
        if (!uuidFormat.matches(request.reviewId) || !request.authKey.trim().matches(kavitaKeyFormat)) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_source_review")
            return@post
        }
        call.privateResponse()
        call.respond(library.replace(owner, request.reviewId, request.authKey.trim()))
    }
    // The household's setup (#76): where each step stands, and the owner's skips.
    get("/api/v2/admin/setup") {
        call.owner(ctx) ?: return@get
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { store.transaction { db -> HouseholdSetup.progress(db) } })
    }
    post("/api/v2/admin/setup") {
        call.sourceOwner(store, config) ?: return@post
        val change = call.sourceRequest<SetupChange>("invalid_setup_change") ?: return@post
        call.privateResponse()
        call.respond(withContext(Dispatchers.IO) { store.transaction { db -> HouseholdSetup.change(db, change) } })
    }
    post("/api/v2/admin/reader-invitations") {
        if (call.request.headers[HttpHeaders.Origin] !in config.origins) {
            call.error(HttpStatusCode.Forbidden, "untrusted_origin")
            return@post
        }
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@post
        }
        if (!call.request.contentType().match(ContentType.Application.Json)) {
            call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
            return@post
        }
        val body = call.request.receiveChannel().readBuffer(1025L).readByteArray()
        if (body.size > 1024) {
            call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
            return@post
        }
        val name = try {
            Json.decodeFromString<InviteReaderRequest>(body.decodeToString(throwOnInvalidSequence = true)).upstreamName.trim()
        } catch (_: IllegalArgumentException) {
            ""
        }
        if (name.length !in 1..80 || name.any { it.isISOControl() }) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_reader_name")
            return@post
        }
        val invitation = library.invite(call.request.cookies[cookieName], name)
        call.privateResponse()
        call.respond(HttpStatusCode.Created, invitation)
    }
}

