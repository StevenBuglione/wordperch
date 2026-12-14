package wordperch.server.assistant

import wordperch.server.keys.readerToken
import wordperch.reader.WordRequest
import wordperch.study.StudyPage
import io.ktor.server.response.respondTextWriter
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
    get("/api/v2/me/intelligence") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        val token = call.request.cookies[readerCookie]
        val book = call.request.queryParameters["book"]
        val state = library.intelligence(token, false, registry.locals, book,
            expectedReader = call.request.headers["X-WordPerch-Reader"])
        val broker = ctx.demo
        val choices = if (book != null && !state.bookPrivate && broker != null &&
            (broker.highlightPractice || broker.noteTrials || broker.personalPassages)) {
            withContext(Dispatchers.IO) { broker.highlightRoutes(library.runtimeActor(token, false)).map { it.choice } }
        } else emptyList()
        val practice = book == null && broker?.companionPractice == true && withContext(Dispatchers.IO) {
            broker.canRequest(library.runtimeActor(token, false))
        }
        call.respond(state.copy(pairingAvailable = ctx.demo != null, planTrialAvailable = ctx.demo?.planTrials == true,
            personalPassages = broker?.personalPassages == true && !state.bookPrivate,
            companionPractice = practice, highlightChoices = choices, reviews = registry.reviews.visibleTo(state)))
    }
    get("/api/v2/display/intelligence") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        val token = call.request.cookies[displayCookie]
        val book = call.request.queryParameters["book"]
        val state = library.intelligence(token, true, registry.locals, book)
        val broker = ctx.demo
        val practice = book == null && broker?.companionPractice == true && withContext(Dispatchers.IO) {
            broker.canRequest(library.runtimeActor(token, true))
        }
        call.respond(state.copy(companionPractice = practice))
    }
    patch("/api/v2/me/intelligence") {
        if (!call.trustedMutation(config)) return@patch
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val change = call.sourceRequest<wordperch.study.IntelligenceChange>("invalid_preferences", 4096) ?: return@patch
        call.privateResponse()
        val state = library.intelligence(call.request.cookies[readerCookie], false, registry.locals, change = change,
            expectedReader = call.request.headers["X-WordPerch-Reader"])
        call.respond(state.copy(reviews = registry.reviews.visibleTo(state),
            pairingAvailable = ctx.demo != null, planTrialAvailable = ctx.demo?.planTrials == true))
    }
    put("/api/v2/me/books/{id}/intelligence") {
        if (!call.trustedMutation(config)) return@put
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val change = call.sourceRequest<wordperch.study.BookPrivacy>("invalid_preferences", 1024) ?: return@put
        call.privateResponse()
        call.respond(library.bookPrivacy(call.request.cookies[readerCookie], id, change, call.request.headers["X-WordPerch-Reader"]))
    }
    get("/api/v2/me/intelligence/usage") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.modelUsage(call.request.cookies[readerCookie], call.request.headers["X-WordPerch-Reader"]))
    }
    get("/api/v2/me/intelligence/usage/{id}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("intelligence_receipt_not_found")
        call.privateResponse()
        // An unknown receipt the provider named is checked against the provider's own record, read-only (#17).
        call.respond(library.checkReceipt(call.request.cookies[readerCookie], id, call.request.headers["X-WordPerch-Reader"]) { reader, named, reference ->
            ctx.aiSignIns.entries.firstOrNull { it.id == named }?.connections?.usage(reader, reference)
        })
    }
    put("/api/v2/me/intelligence/usage/{id}") {
        if (!call.trustedMutation(config)) return@put
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"]?.takeIf { it.length in 1..64 } ?: throw ReaderFailure("intelligence_receipt_not_found")
        val change = call.sourceRequest<wordperch.study.ReceiptResolution>("invalid_preferences", 256) ?: return@put
        call.privateResponse()
        call.respond(library.resolveReceipt(call.request.cookies[readerCookie], id, change, call.request.headers["X-WordPerch-Reader"]))
    }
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
        call.respond(library.searchNotesForReader(call.readerToken(), query))
    }
    post("/api/v2/books/{id}/study") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.study.StudyRequest>("invalid_question", 4096) ?: return@post
        call.studyResponse(library.study(call.request.cookies[readerCookie], false, id, input, registry.locals))
    }
    post("/api/v2/books/{id}/ask") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<AskRequest>("invalid_question", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.askForReader(call.request.cookies[readerCookie], id, input, registry.locals))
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
        call.respond(library.xrayPerson(call.request.cookies[readerCookie], false, id, q["name"].orEmpty(), registry.locals))
    }
    post("/api/v2/books/{id}/xray/person") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.study.XrayDescription>("invalid_xray", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.xrayPerson(call.request.cookies[readerCookie], false, id, input.name, registry.locals, input))
    }
    post("/api/v2/books/{id}/word") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<WordRequest>("invalid_word", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.wordForReader(call.request.cookies[readerCookie], id, input, registry.locals, LocalDictionary.at(System.getenv("WORDPERCH_DICTIONARY"))))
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


/** Flush the verified reading window immediately. Further frames carry only checked, complete components. */
internal suspend fun ApplicationCall.studyResponse(stream: StudyStream) {
    privateResponse()
    respondTextWriter(ContentType.parse("application/x-ndjson")) {
        write(Json.encodeToString(stream.first) + "\n")
        flush()
        stream.finish?.let { generate ->
            val page = try {
                generate { partial ->
                    write(Json.encodeToString(partial) + "\n")
                    flush()
                }
            } catch (failure: ReaderFailure) {
                StudyPage("error", message = accountProblem(failure.reason) ?: "Your reading position changed. Reopen this review.")
            }
            write(Json.encodeToString(page) + "\n")
            flush()
        }
    }
}

/**
 * What a reader is told when the AI account chosen for a task can't answer (#207), and what to do. The study stream
 * carries words, not codes, so these match the reader app's own.
 */
internal fun accountProblem(reason: String): String? = when (reason) {
    "ai_task_stopped" -> "Stopped. Nothing more will be sent."
    "openrouter_free_busy" -> "Free models are busy right now. Try again shortly. Nothing was sent."
    "openrouter_free_consent_required" -> "Accept the free-models notice in Settings → Intelligence → OpenCode → OpenRouter, or turn off Free models only. Nothing was sent."
    "openrouter_spend_limits_required" -> "Set a spending limit for your OpenRouter key in Settings → Intelligence → OpenCode → OpenRouter. With Free models only off, it can use paid models. Nothing was sent."
    "intelligence_account_required" -> "The AI account you chose for this isn’t offered by your server any more. " +
        "Choose another in Settings, under Intelligence. Nothing was sent."
    "remote_provider_consent_required" -> "Allow your AI key in Settings, under Intelligence, before WordPerch sends it any text. " +
        "Nothing was sent."
    "openrouter_signed_out" -> "OpenRouter stopped accepting your key. Add a new one in Settings, under Intelligence. Nothing was sent."
    "openrouter_credit" -> "Your OpenRouter key’s credit limit is used up, or too low for this. Raise it at openrouter.ai. Nothing was sent."
    "openrouter_account" -> "OpenRouter won’t run this model with your key. Check its privacy settings at openrouter.ai. Nothing was sent."
    "openrouter_quota" -> "This could cost more than your limit for one request. You can raise it in Settings, under Intelligence. Nothing was sent."
    "openrouter_unavailable" -> "OpenRouter isn’t answering right now. Try again in a moment. Nothing was sent."
    "openrouter_failed", "openrouter_outcome_unknown" -> "OpenRouter couldn’t finish this answer. Check Usage in Settings before trying again."
    else -> null
}
