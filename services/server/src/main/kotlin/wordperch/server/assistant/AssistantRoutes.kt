package wordperch.server.assistant

import wordperch.server.http.*
import wordperch.server.library.*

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
internal fun Route.assistantRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    get("/api/v2/reader/local-provider") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.localProviderStatus(call.request.cookies[readerCookie], provider))
    }
    get("/api/v2/providers") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.providerDescriptors(call.request.cookies[readerCookie], registry))
    }
    get("/api/v2/notes/search") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val query = call.request.queryParameters["q"].orEmpty().trim()
        if (query.length > 200) throw ReaderFailure("invalid_assistant_turn")
        call.privateResponse()
        call.respond(library.searchNotesForReader(call.request.cookies[readerCookie], query))
    }
    post("/api/v2/books/{id}/ask") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<AskRequest>("invalid_question", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.askForReader(call.request.cookies[readerCookie], id, input, provider))
    }
    post("/api/v2/books/{id}/read-to-place") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.countReadToPlace(call.request.cookies[readerCookie], false, id))
    }
    get("/api/v2/books/{id}/xray") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val q = call.request.queryParameters
        call.privateResponse()
        call.respond(library.xray(call.request.cookies[readerCookie], false, id, q["scope"] ?: "book", q["href"], q["from"]?.toIntOrNull(), q["to"]?.toIntOrNull()))
    }
    get("/api/v2/books/{id}/debrief") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val chapter = call.request.queryParameters["chapter"]?.toIntOrNull() ?: throw ReaderFailure("invalid_xray")
        call.privateResponse()
        call.respond(library.chapterDebrief(call.request.cookies[readerCookie], false, id, chapter))
    }
    get("/api/v2/books/{id}/xray/person") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val q = call.request.queryParameters
        call.privateResponse()
        call.respond(library.xrayPerson(call.request.cookies[readerCookie], false, id, q["name"].orEmpty(), q["describe"] == "true", provider))
    }
    post("/api/v2/books/{id}/word") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<WordRequest>("invalid_word", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.wordForReader(call.request.cookies[readerCookie], id, input, provider, LocalDictionary.at(System.getenv("WORDPERCH_DICTIONARY"))))
    }
    post("/api/v2/assistant/turns") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val input = call.sourceRequest<AssistantTurnRequest>("invalid_assistant_turn", 16_384) ?: return@post
        call.privateResponse()
        call.respond(library.runAssistantTurnForReader(call.request.cookies[readerCookie], input))
    }
    route("/api/v2/displays/{id}/presentation") {
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.displayId()
            val input = call.sourceRequest<PresentOnDisplayRequest>("invalid_display_request", 16_384) ?: return@post
            call.privateResponse()
            call.respond(library.presentOnDisplayForReader(call.request.cookies[readerCookie], input.copy(displayId = id)))
        }
        post("/save-draft") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.displayId()
            val input = call.sourceRequest<SaveDisplayDraftRequest>("invalid_display_request") ?: return@post
            if (!uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_display_request")
            call.privateResponse()
            call.respond(library.saveDisplayDraftForReader(call.request.cookies[readerCookie], id, input))
        }
        post("/undo") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val id = call.displayId()
            val input = call.sourceRequest<UndoDisplayNoteRequest>("invalid_display_request") ?: return@post
            if (!uuidFormat.matches(input.operationId)) throw ReaderFailure("invalid_display_request")
            call.privateResponse()
            call.respond(library.undoDisplayNoteForReader(call.request.cookies[readerCookie], id, input))
        }
        delete {
            if (!call.trustedMutation(config)) return@delete
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            library.dismissDisplayForReader(call.request.cookies[readerCookie], call.displayId())
            call.privateResponse()
            call.respond(HttpStatusCode.NoContent)
        }
    }
}

