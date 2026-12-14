package wordperch.server.http

import wordperch.server.keys.ownerKey

import wordperch.server.display.*
import wordperch.server.install.*
import wordperch.server.library.*
import wordperch.server.reading.*
import wordperch.server.WebConfig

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

/** Request and response conventions shared by every feature's routes. */
internal val claimFormat = Regex("[A-Za-z0-9_-]{43}")
internal val kavitaKeyFormat = wordperch.server.library.LibraryWiring.KEY_FORMAT
internal val uuidFormat = Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}")
internal const val cookieName = "wordperch-owner"
internal const val readerCookie = "wordperch-reader"
internal const val displayCookie = "wordperch-display"
internal val pairingLimit = RateLimitName("display-pairing")
internal val displayCodeFormat = Regex("[23456789BCDFGHJKMNPQRSTVWXYZ]{8}")
internal val readerSignInLimit = RateLimitName("reader-sign-in")
/** Identity-provider sign-in: each sign-in is two requests, and its state is a 256-bit random value. */
internal val oidcSignInLimit = RateLimitName("oidc-sign-in")

/**
 * A drawn PDF page (#124). It never changes for its tag, so the reader's own browser may keep it, and asks again with
 * the tag to get a bare "not modified".
 */
internal suspend fun ApplicationCall.respondPage(page: wordperch.server.library.PageImage) {
    response.header(HttpHeaders.CacheControl, "private, max-age=604800")
    response.header("X-Content-Type-Options", "nosniff")
    response.header(HttpHeaders.ETag, page.tag)
    val bytes = page.bytes
    if (bytes == null) respond(HttpStatusCode.NotModified) else respondBytes(bytes, ContentType.parse(page.type))
}

internal fun ApplicationCall.privateResponse() {
    response.header(HttpHeaders.CacheControl, "no-store")
    response.header("X-Content-Type-Options", "nosniff")
}

internal suspend fun ApplicationCall.error(status: HttpStatusCode, code: String) {
    privateResponse()
    respond(status, Failure(code))
}

internal suspend fun ApplicationCall.sourceOwner(store: Store, config: WebConfig): String? {
    // A bearer key isn't sent by a browser on its own, so it needs no Origin check (#149).
    ownerKey()?.let { return it.token }
    if (request.headers[HttpHeaders.Origin] !in config.origins) {
        error(HttpStatusCode.Forbidden, "untrusted_origin")
        return null
    }
    val token = request.cookies[cookieName]
    if (token == null || withContext(Dispatchers.IO) { store.ownerForSession(token) } == null) {
        error(HttpStatusCode.Forbidden, "owner_required")
        return null
    }
    return token
}

internal suspend fun ApplicationCall.checkpointRecoveryCode(): String? {
    val code = sourceRequest<CheckpointRecoveryInput>("invalid_checkpoint_recovery")?.code ?: return null
    return code.takeIf(claimFormat::matches) ?: throw ReaderFailure("invalid_checkpoint_recovery")
}

internal fun ApplicationCall.displayId(): String = parameters["id"]?.takeIf(uuidFormat::matches)
    ?: throw ReaderFailure("invalid_display_request")

internal fun ApplicationCall.studyNoteId(): String = parameters["note"]?.takeIf(uuidFormat::matches)
    ?: throw ReaderFailure("study_note_not_found")

internal suspend fun ApplicationCall.displayCode(): String? {
    val code = sourceRequest<DisplayApproval>("invalid_display_request")?.code ?: return null
    return code.takeIf(displayCodeFormat::matches) ?: throw ReaderFailure("invalid_display_request")
}

internal suspend fun ApplicationCall.trustedMutation(config: WebConfig): Boolean {
    if (request.headers[HttpHeaders.Origin] in config.origins) return true
    // A script's key (#149) comes in an Authorization header a browser never adds by itself, so a page can't forge it.
    if (attributes.contains(wordperch.server.keys.ApiKeyAttribute)) return true
    error(HttpStatusCode.Forbidden, "untrusted_origin")
    return false
}


internal suspend inline fun <reified T> ApplicationCall.sourceRequest(errorCode: String = "invalid_library_configuration", maximum: Long = 2048): T? {
    if (!request.contentType().match(ContentType.Application.Json)) {
        error(HttpStatusCode.UnsupportedMediaType, "expected_json")
        return null
    }
    val body = request.receiveChannel().readBuffer(maximum + 1).readByteArray()
    if (body.size > maximum) {
        error(HttpStatusCode.PayloadTooLarge, "request_too_large")
        return null
    }
    return try {
        Json.decodeFromString<T>(body.decodeToString(throwOnInvalidSequence = true))
    } catch (_: IllegalArgumentException) {
        error(HttpStatusCode.BadRequest, errorCode)
        null
    }
}

@Serializable internal data class ClaimRequest(val code: String, val name: String)
@Serializable internal data class Health(val status: String)
@Serializable internal data class SetupStatus(val state: String)
@Serializable internal data class Owner(val name: String, val role: String)
@Serializable internal data class Failure(val code: String)

/** A reader signs in with a Kavita API key, or with a Kavita username and password the server exchanges for one. */
@Serializable internal data class SignInRequest(
    val key: String = "",
    val invitation: String? = null,
    val username: String? = null,
    val password: String? = null,
)
@Serializable internal data class InviteReaderRequest(val upstreamName: String)
@Serializable internal data class Features(val apiMajor: Int, val libraryConfigured: Boolean, val displayMajor: Int)

internal fun etag(revision: Int): String = "\"$revision\""
@Serializable internal data class StaleCheckpoint(val code: String, val current: Checkpoint?)
