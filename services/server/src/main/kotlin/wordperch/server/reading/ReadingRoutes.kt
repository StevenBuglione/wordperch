package wordperch.server.reading

import wordperch.server.keys.readerToken
import wordperch.server.http.*
import wordperch.server.library.*

import io.ktor.http.ContentDisposition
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

/**
 * The revision a progress save expects, from its headers: `If-None-Match: *` for a first save, or `If-Match` with the
 * current revision. Null, answered 428 `checkpoint_preconditions`, when they are missing or malformed, or when the
 * `Idempotency-Key` or `WordPerch-Reader` is. `tests/fixtures/reading-rules/checkpoint.json` pins it for the Rust server.
 */
internal fun checkpointPreconditions(match: String?, none: String?, operation: String?, principal: String?): Int? {
    val expected = when {
        match == null && none == "*" -> 0
        match != null && none == null && match.matches(Regex("\"[1-9][0-9]{0,9}\"")) ->
            match.drop(1).dropLast(1).toIntOrNull()
        else -> null
    }
    if (expected == null || operation == null || !operation.matches(Regex("[A-Za-z0-9_-]{16,100}")) ||
        principal == null || !principal.matches(Regex("[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}"))) return null
    return expected
}

@Suppress("UNUSED_VARIABLE")
internal fun Route.readingRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    get("/api/v2/editions/{edition}/manifest") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val edition = requireNotNull(call.parameters["edition"])
        call.privateResponse()
        call.respond(library.manifest(call.readerToken(), edition))
    }
    get("/api/v2/editions/{edition}/blocks/{id}") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val edition = requireNotNull(call.parameters["edition"])
        val id = requireNotNull(call.parameters["id"])
        call.privateResponse()
        call.respond(library.block(call.readerToken(), edition, id))
    }
    get("/api/v2/editions/{edition}/markup") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val href = call.request.queryParameters["href"]?.takeIf { it.isNotBlank() && it.length <= 512 } ?: throw ReaderFailure("invalid_markup")
        call.privateResponse()
        call.respond(library.markup(call.readerToken(), requireNotNull(call.parameters["edition"]), href))
    }
    get("/api/v2/editions/{edition}/image") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val path = call.request.queryParameters["path"]?.takeIf { it.isNotBlank() && it.length <= 512 } ?: throw ReaderFailure("invalid_markup")
        val (bytes, type) = library.image(call.readerToken(), requireNotNull(call.parameters["edition"]), path)
        call.privateResponse()
        call.respondBytes(bytes, ContentType.parse(type))
    }
    // A PDF in its original layout (#124): its pages, then each page drawn at a width the reader picks.
    get("/api/v2/editions/{edition}/pages") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.pdfLayout(call.readerToken(), requireNotNull(call.parameters["edition"])))
    }
    get("/api/v2/editions/{edition}/pages/{page}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.respondPage(library.pdfPage(call.readerToken(), requireNotNull(call.parameters["edition"]),
            call.parameters["page"]?.toIntOrNull() ?: throw ReaderFailure("invalid_page_request"),
            call.request.queryParameters["width"]?.toIntOrNull() ?: throw ReaderFailure("invalid_page_request"),
            call.request.headers[HttpHeaders.IfNoneMatch]))
    }
    get("/api/v2/editions/{edition}/pages/{page}/words") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.pdfWords(call.readerToken(), requireNotNull(call.parameters["edition"]),
            call.parameters["page"]?.toIntOrNull() ?: throw ReaderFailure("invalid_page_request")))
    }
    post("/api/v2/editions/{edition}/content-link") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val edition = requireNotNull(call.parameters["edition"])
        val ticket = library.originalTicket(call.readerToken(), edition)
        call.privateResponse()
        call.respond(ExportLink("api/v2/editions/$edition/content?ticket=$ticket"))
    }
    route("/api/v2/editions/{edition}/content") {
        install(PartialContent) { maxRangeCount = 1 }
        get {
            val library = setup?.active
            if (library == null) {
                call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
                return@get
            }
            val edition = requireNotNull(call.parameters["edition"])
            // A one-time ticket stands in for the sign-in when the device's own browser downloads it (#124).
            val ticket = call.request.queryParameters["ticket"]?.takeIf { it.length == 43 }
            val original = if (ticket != null) library.originalByTicket(ticket, edition)
                else library.original(call.readerToken(), edition)
            call.privateResponse()
            // The original file as the library gave it: the EPUB, or the PDF with its own layout (#124).
            call.response.header(HttpHeaders.ContentDisposition,
                ContentDisposition.Attachment.withParameter(ContentDisposition.Parameters.FileName, original.fileName).toString())
            call.response.header(HttpHeaders.ETag, "\"${original.sha256}\"")
            call.respond(LocalPathContent(original.path, ContentType.parse(original.contentType)))
        }
    }
    route("/api/v2/editions/{edition}/checkpoint-recovery") {
        post("/export") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.exportRecovery(call.readerToken(), requireNotNull(call.parameters["edition"])))
        }
        post("/preview") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val code = call.checkpointRecoveryCode() ?: return@post
            call.privateResponse()
            call.respond(library.previewRecovery(call.readerToken(),
                requireNotNull(call.parameters["edition"]), code))
        }
        post("/restore") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val code = call.checkpointRecoveryCode() ?: return@post
            call.privateResponse()
            call.respond(library.restoreRecovery(call.readerToken(),
                requireNotNull(call.parameters["edition"]), code))
        }
    }
    route("/api/v2/editions/{edition}/read-ranges") {
        get("/reach") {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.readingReach(call.readerToken(), false, requireNotNull(call.parameters["edition"])))
        }
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val href = call.request.queryParameters["href"]?.takeIf { it.length in 1..1024 }
                ?: throw ReaderFailure("invalid_anchor")
            call.privateResponse()
            call.respond(library.getReadingEvidence(call.readerToken(),
                requireNotNull(call.parameters["edition"]), href))
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val batch = call.sourceRequest<ReadingBatch>("invalid_reading_batch") ?: return@post
            if (!uuidFormat.matches(batch.epoch) || !uuidFormat.matches(batch.operationId) || batch.sequence <= 0)
                throw ReaderFailure("invalid_reading_batch")
            call.privateResponse()
            call.respond(library.acknowledgeReading(call.readerToken(),
                requireNotNull(call.parameters["edition"]), batch))
        }
        post("/writer") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<ReadingWriterInput>("invalid_reading_batch") ?: return@post
            if (input.href.length !in 1..1024 || input.baseRevision < 0) throw ReaderFailure("invalid_reading_batch")
            call.privateResponse()
            call.respond(library.startReading(call.readerToken(),
                requireNotNull(call.parameters["edition"]), input))
        }
        delete("/writer/{epoch}") {
            if (!call.trustedMutation(config)) return@delete
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val epoch = requireNotNull(call.parameters["epoch"])
            if (!uuidFormat.matches(epoch)) throw ReaderFailure("invalid_reading_batch")
            call.privateResponse()
            library.stopReading(call.readerToken(), requireNotNull(call.parameters["edition"]), epoch)
            call.respond(HttpStatusCode.NoContent)
        }
    }
    route("/api/v2/editions/{edition}/chapters") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.completedChapters(call.readerToken(), false, requireNotNull(call.parameters["edition"])))
        }
        post("/complete") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<ChapterCompleteInput>("invalid_completion") ?: return@post
            call.privateResponse()
            call.respond(library.completeChapter(call.readerToken(), false, requireNotNull(call.parameters["edition"]), input))
        }
    }
    get("/api/v2/editions/{edition}/progress") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val edition = requireNotNull(call.parameters["edition"])
        val checkpoint = library.readCheckpoint(call.readerToken(), edition)
        call.privateResponse()
        if (checkpoint == null) call.respond(HttpStatusCode.NoContent)
        else {
            call.response.header(HttpHeaders.ETag, etag(checkpoint.revision))
            call.respond(checkpoint)
        }
    }
    put("/api/v2/editions/{edition}/progress") {
        val library = setup?.active
        val origin = call.request.headers[HttpHeaders.Origin]
        if (origin == null || origin !in config.origins) {
            call.error(HttpStatusCode.Forbidden, "untrusted_origin")
            return@put
        }
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@put
        }
        val operation = call.request.headers["Idempotency-Key"]
        val principal = call.request.headers["WordPerch-Reader"]
        val expected = checkpointPreconditions(
            call.request.headers[HttpHeaders.IfMatch], call.request.headers[HttpHeaders.IfNoneMatch], operation, principal)
        if (expected == null || operation == null || principal == null) {
            call.error(HttpStatusCode.PreconditionRequired, "checkpoint_preconditions")
            return@put
        }
        if (!call.request.contentType().match(ContentType.Application.Json)) {
            call.error(HttpStatusCode.UnsupportedMediaType, "expected_json")
            return@put
        }
        val body = call.request.receiveChannel().readBuffer(2049L).readByteArray()
        if (body.size > 2048) {
            call.error(HttpStatusCode.PayloadTooLarge, "request_too_large")
            return@put
        }
        val request = try {
            Json.decodeFromString<CheckpointRequest>(body.decodeToString(throwOnInvalidSequence = true))
        } catch (_: IllegalArgumentException) {
            call.error(HttpStatusCode.BadRequest, "invalid_checkpoint")
            return@put
        }
        val edition = requireNotNull(call.parameters["edition"])
        val result = library.writeCheckpoint(call.readerToken(), edition, principal, operation, expected, request)
        call.privateResponse()
        when (result) {
            is CheckpointWrite.Saved -> {
                call.response.header(HttpHeaders.ETag, etag(result.checkpoint.revision))
                call.respond(result.checkpoint)
            }
            is CheckpointWrite.Stale -> {
                result.current?.let { call.response.header(HttpHeaders.ETag, etag(it.revision)) }
                call.respond(HttpStatusCode.PreconditionFailed, StaleCheckpoint("checkpoint_changed", result.current))
            }
            CheckpointWrite.Conflict -> call.error(HttpStatusCode.Conflict, "operation_reused")
        }
    }
}

