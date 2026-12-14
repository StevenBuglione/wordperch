package wordperch.server.display

import wordperch.server.library.providerIdParam
import wordperch.server.assistant.studyResponse
import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.server.content.shelfAsk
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
import wordperch.server.ServerContext

@Suppress("UNUSED_VARIABLE")
internal fun Route.displayRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    rateLimit(pairingLimit) {
        route("/api/v2/pairings") {
            post {
                if (!call.trustedMutation(config)) return@post
                if (setup?.active == null) throw ReaderFailure("reader_unavailable")
                val input = call.sourceRequest<DisplayRequest>("invalid_display_request") ?: return@post
                if (input.apiMajor != null && input.apiMajor != 2) throw ReaderFailure("display_client_incompatible")
                val name = input.name.trim().takeIf { it.length in 1..64 && it.none(Char::isISOControl) }
                    ?: throw ReaderFailure("invalid_display_request")
                val code = withContext(Dispatchers.IO) {
                    store.transaction { db -> newDisplay(db, name, Instant.now().epochSecond) }
                }
                call.privateResponse()
                call.respond(HttpStatusCode.Created, code)
            }
            post("/review") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val code = call.displayCode() ?: return@post
                val display = library.manageDisplays(call.request.cookies[readerCookie]) { db, _, now ->
                    inspectDisplay(db, code, now)
                }
                call.privateResponse()
                call.respond(display)
            }
            post("/{id}/approve") {
                if (!call.trustedMutation(config)) return@post
                val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
                val code = call.displayCode() ?: return@post
                val id = call.displayId()
                val readerToken = call.request.cookies[readerCookie]
                library.manageDisplays(readerToken) { db, user, now ->
                    approveDisplay(db, user, id, code, now)
                    // A TV approved from an identity-provider sign-in ends when that sign-in does.
                    wordperch.server.auth.ProviderSessions.recordDisplay(db, readerToken, id)
                }
                call.privateResponse()
                call.respond(HttpStatusCode.NoContent)
            }
            post("/{id}/cancel") {
                if (!call.trustedMutation(config)) return@post
                val proof = call.sourceRequest<DisplayExchange>("invalid_display_request")?.proof ?: return@post
                if (!claimFormat.matches(proof)) throw ReaderFailure("invalid_display_request")
                val id = call.displayId()
                withContext(Dispatchers.IO) { store.transaction { db -> cancelDisplay(db, id, proof) } }
                call.privateResponse()
                call.respond(HttpStatusCode.NoContent)
            }
            post("/{id}/exchange") {
                if (!call.trustedMutation(config)) return@post
                val proof = call.sourceRequest<DisplayExchange>("invalid_display_request")?.proof ?: return@post
                if (!claimFormat.matches(proof)) throw ReaderFailure("invalid_display_request")
                val id = call.displayId()
                val credential = withContext(Dispatchers.IO) {
                    store.transaction { db -> redeemDisplay(db, id, proof, Instant.now().epochSecond) }
                }
                call.privateResponse()
                val secure = call.request.headers[HttpHeaders.Origin]?.startsWith("https:") == true
                call.response.cookies.append(Cookie(displayCookie, credential.token, httpOnly = true, secure = secure,
                    maxAge = DISPLAY_SESSION_SECONDS, path = config.base.ifEmpty { "/" },
                    extensions = mapOf("SameSite" to "Strict")))
                call.respond(credential.device)
            }
        }
    }
    get("/api/v2/display") {
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val display = withContext(Dispatchers.IO) {
            store.dataSource.connection.use { db ->
                val now = Instant.now().epochSecond
                val self = displaySelf(db, token, now)
                val principal = wordperch.server.auth.ReaderPermissionStore.principalFor(db, null, token, now)
                self.copy(permissions = principal?.let { wordperch.server.auth.ReaderPermissionStore.read(db, it) })
            }
        }
        call.privateResponse()
        call.respond(display)
    }
    get("/api/v2/display/reading") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val reading = library.readDisplay(token)
        call.privateResponse()
        if (reading == null) call.respond(HttpStatusCode.NoContent) else call.respond(reading)
    }
    post("/api/v2/display/notebook/review") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val grade = call.sourceRequest<wordperch.study.CardGrade>("invalid_card_grade", 512) ?: return@post
        call.privateResponse()
        call.respond(library.gradeCard(call.request.cookies[displayCookie], true, grade, call.request.headers["X-WordPerch-Display"]))
    }
    get("/api/v2/display/notebook") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val query = call.request.queryParameters
        call.privateResponse()
        call.respond(library.notebook(call.request.cookies[displayCookie], true, query["before"], query["afterId"]))
    }
    get("/api/v2/display/highlights") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val q = call.request.queryParameters
        call.privateResponse()
        call.respond(library.highlights(call.request.cookies[displayCookie], true, wordperch.server.content.highlightFilter(q), q["cursor"]))
    }
    get("/api/v2/display/home") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val query = call.request.queryParameters["query"].orEmpty()
        call.privateResponse()
        call.respond(library.displayHome(token, query, call.request.queryParameters["wpm"]?.toIntOrNull(),
            call.request.queryParameters["utcOffset"]?.toIntOrNull()))
    }
    get("/api/v2/display/books") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val cursor = call.request.queryParameters["cursor"]
        val ask = shelfAsk(call.request.queryParameters)
        if ((cursor?.length ?: 0) > wordperch.server.library.MAX_CURSOR || ask == null) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_catalog_query")
            return@get
        }
        call.privateResponse()
        call.respond(library.displayShelf(token, cursor, ask))
    }
    get("/api/v2/display/series/{id}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("series_not_found")
        call.privateResponse()
        call.respond(library.displaySeriesDetail(token, id))
    }
    get("/api/v2/display/authors/{id}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("author_not_found")
        call.privateResponse()
        call.respond(library.displayAuthorDetail(token, id))
    }
    get("/api/v2/display/search") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val query = call.request.queryParameters["query"].orEmpty().trim()
        if (query.length > 100) throw ReaderFailure("invalid_catalog_cursor")
        call.privateResponse()
        call.respond(library.displaySearch(token, query))
    }
    get("/api/v2/display/authors") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        call.privateResponse()
        call.respond(library.displayAuthors(token))
    }
    get("/api/v2/display/series") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        call.privateResponse()
        call.respond(library.displaySeries(token))
    }
    get("/api/v2/display/covers/{id}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val cover = library.displayCover(token, id)
        call.privateResponse()
        call.respondBytes(cover.bytes, ContentType.parse(cover.type))
    }
    // The reader's highlights in a book, which a TV shows on a PDF's pages but doesn't change (#124).
    get("/api/v2/display/books/{id}/notes") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.bookNotes(token, id, display = true))
    }
    // The issue after this one, offered when a TV reaches the end of a comic (#125).
    get("/api/v2/display/books/{id}/next-issue") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.nextIssue(token, id, display = true))
    }
    get("/api/v2/display/books/{id}/bookmarks") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.bookmarks(token, id, display = true))
    }
    post("/api/v2/display/books/{id}/bookmarks") {
        if (!call.trustedMutation(ctx.config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.server.library.ReaderBookmarkInput>("invalid_bookmark", 4_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, library.addBookmark(token, id, input, display = true))
    }
    // A note the TV heard, pinned to the passage on screen: saved, or kept for the reader to finish on their phone.
    post("/api/v2/display/books/{id}/notes") {
        if (!call.trustedMutation(ctx.config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.server.library.ReaderNoteInput>("invalid_note", 16_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, library.addNote(token, id, input, display = true))
    }
    post("/api/v2/display/books/{id}/note-drafts") {
        if (!call.trustedMutation(ctx.config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.server.library.ReaderNoteInput>("invalid_note", 16_000) ?: return@post
        call.privateResponse()
        call.respond(HttpStatusCode.Created, library.addNoteDraft(token, id, input))
    }
    delete("/api/v2/display/bookmarks/{bookmark}") {
        if (!call.trustedMutation(ctx.config)) return@delete
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val bookmark = call.parameters["bookmark"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("bookmark_not_found")
        library.deleteBookmark(token, bookmark, display = true)
        call.respond(HttpStatusCode.NoContent)
    }
    post("/api/v2/display/books/{id}/study") {
        if (!call.trustedMutation(ctx.config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.study.StudyRequest>("invalid_question", 4096) ?: return@post
        call.studyResponse(library.study(token, true, id, input, ctx.registry.locals))
    }
    post("/api/v2/display/books/{id}/ask") {
        if (!call.trustedMutation(ctx.config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.server.assistant.AskRequest>("invalid_question", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.askForDisplay(token, id, input, ctx.registry.locals))
    }
    post("/api/v2/display/books/{id}/read-to-place") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.countReadToPlace(token, true, id))
    }
    get("/api/v2/display/books/{id}/xray") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val q = call.request.queryParameters
        call.privateResponse()
        call.respond(library.xray(token, true, id, q["scope"] ?: "book", q["href"], q["from"]?.toIntOrNull(), q["to"]?.toIntOrNull()))
    }
    // The chapter just finished, as the reader shown on this TV has read it.
    get("/api/v2/display/books/{id}/debrief") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val chapter = call.request.queryParameters["chapter"]?.toIntOrNull() ?: throw ReaderFailure("invalid_xray")
        call.privateResponse()
        call.respond(library.chapterDebrief(token, true, id, chapter))
    }
    get("/api/v2/display/books/{id}/xray/person") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val q = call.request.queryParameters
        call.privateResponse()
        call.respond(library.xrayPerson(token, true, id, q["name"].orEmpty(), ctx.registry.locals))
    }
    post("/api/v2/display/books/{id}/xray/person") {
        if (!call.trustedMutation(ctx.config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<wordperch.study.XrayDescription>("invalid_xray", 4096) ?: return@post
        call.privateResponse()
        call.respond(library.xrayPerson(token, true, id, input.name, ctx.registry.locals, input))
    }
    get("/api/v2/display/books/{id}/detail") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.displayBookDetail(token, id))
    }
    post("/api/v2/display/books/{id}/open") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val id = call.parameters["id"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        call.respond(library.openDisplayBook(token, id))
    }
    get("/api/v2/display/editions/{edition}/section") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val edition = call.parameters["edition"] ?: throw ReaderFailure("book_not_found")
        val href = call.request.queryParameters["href"]?.takeIf { it.isNotBlank() }
            ?: throw ReaderFailure("invalid_display_request")
        call.privateResponse()
        call.respond(library.displaySection(token, edition, href))
    }
    put("/api/v2/display/editions/{edition}/progress") {
        if (!call.trustedMutation(config)) return@put
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val edition = call.parameters["edition"] ?: throw ReaderFailure("book_not_found")
        val input = call.sourceRequest<DisplayProgressSave>("invalid_display_request") ?: return@put
        val reply = library.saveDisplayProgress(token, edition, input)
        call.privateResponse()
        call.respond(reply)
    }
    // The TV sets a book as the phone does: headings, emphasis, notes, epigraphs and pictures (F-11).
    // A PDF's pages on the TV (#124), as for a reader's own device.
    get("/api/v2/display/editions/{edition}/pages") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        call.privateResponse()
        call.respond(library.pdfLayout(token, requireNotNull(call.parameters["edition"]), display = true))
    }
    get("/api/v2/display/editions/{edition}/pages/{page}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        call.respondPage(library.pdfPage(token, requireNotNull(call.parameters["edition"]),
            call.parameters["page"]?.toIntOrNull() ?: throw ReaderFailure("invalid_page_request"),
            call.request.queryParameters["width"]?.toIntOrNull() ?: throw ReaderFailure("invalid_page_request"),
            call.request.headers[HttpHeaders.IfNoneMatch], display = true))
    }
    get("/api/v2/display/editions/{edition}/pages/{page}/words") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        call.privateResponse()
        call.respond(library.pdfWords(token, requireNotNull(call.parameters["edition"]),
            call.parameters["page"]?.toIntOrNull() ?: throw ReaderFailure("invalid_page_request"), display = true))
    }
    get("/api/v2/display/editions/{edition}/markup") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val href = call.request.queryParameters["href"]?.takeIf { it.isNotBlank() && it.length <= 512 } ?: throw ReaderFailure("invalid_markup")
        call.privateResponse()
        call.respond(library.markup(token, requireNotNull(call.parameters["edition"]), href, display = true))
    }
    get("/api/v2/display/editions/{edition}/image") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val path = call.request.queryParameters["path"]?.takeIf { it.isNotBlank() && it.length <= 512 } ?: throw ReaderFailure("invalid_markup")
        val (bytes, type) = library.image(token, requireNotNull(call.parameters["edition"]), path, display = true)
        call.privateResponse()
        call.respondBytes(bytes, io.ktor.http.ContentType.parse(type))
    }
    get("/api/v2/display/editions/{edition}/progress") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
            ?: throw ReaderFailure("sign_in_required")
        val edition = call.parameters["edition"] ?: throw ReaderFailure("book_not_found")
        call.privateResponse()
        val checkpoint = library.displayCheckpoint(token, edition)
        if (checkpoint == null) call.respond(HttpStatusCode.NoContent) else call.respond(checkpoint)
    }
    route("/api/v2/display/editions/{edition}/read-ranges") {
        get("/reach") {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
            call.privateResponse()
            call.respond(library.readingReach(token, true, requireNotNull(call.parameters["edition"])))
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
            val batch = call.sourceRequest<ReadingBatch>("invalid_reading_batch") ?: return@post
            if (!uuidFormat.matches(batch.epoch) || !uuidFormat.matches(batch.operationId) || batch.sequence <= 0)
                throw ReaderFailure("invalid_reading_batch")
            call.privateResponse()
            call.respond(library.acknowledgeDisplayReading(token, requireNotNull(call.parameters["edition"]), batch))
        }
        post("/writer") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
            val input = call.sourceRequest<ReadingWriterInput>("invalid_reading_batch") ?: return@post
            if (input.href.length !in 1..1024) throw ReaderFailure("invalid_reading_batch")
            call.privateResponse()
            call.respond(library.startDisplayReading(token, requireNotNull(call.parameters["edition"]), input))
        }
        delete("/writer/{epoch}") {
            if (!call.trustedMutation(config)) return@delete
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
            val epoch = requireNotNull(call.parameters["epoch"]).takeIf(uuidFormat::matches) ?: throw ReaderFailure("invalid_reading_batch")
            library.stopDisplayReading(token, requireNotNull(call.parameters["edition"]), epoch)
            call.privateResponse()
            call.respond(HttpStatusCode.NoContent)
        }
    }
    route("/api/v2/display/editions/{edition}/chapters") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
            call.privateResponse()
            call.respond(library.completedChapters(token, true, requireNotNull(call.parameters["edition"])))
        }
        post("/complete") {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
            val input = call.sourceRequest<ChapterCompleteInput>("invalid_completion") ?: return@post
            call.privateResponse()
            call.respond(library.completeChapter(token, true, requireNotNull(call.parameters["edition"]), input))
        }
    }
    route("/api/v2/display/session") { sharedPlaybackRoutes(config, false) { setup?.active } }
    delete("/api/v2/display") {
        if (!call.trustedMutation(config)) return@delete
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches)
        if (token != null) withContext(Dispatchers.IO) {
            store.transaction { db -> signOutDisplay(db, token) }
        }
        val secure = call.request.headers[HttpHeaders.Origin]?.startsWith("https:") == true
        call.response.cookies.append(Cookie(displayCookie, "", httpOnly = true, secure = secure,
            maxAge = 0, path = config.base.ifEmpty { "/" }, extensions = mapOf("SameSite" to "Strict")))
        call.privateResponse()
        call.respond(HttpStatusCode.NoContent)
    }
    // The TV says what it shows and takes what the reader's phone asked of it.
    put("/api/v2/display/now") {
        if (!call.trustedMutation(config)) return@put
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val token = call.request.cookies[displayCookie]?.takeIf(claimFormat::matches) ?: throw ReaderFailure("sign_in_required")
        val input = call.sourceRequest<DisplayNowInput>("invalid_display_request") ?: return@put
        call.privateResponse()
        call.respond(library.displayNow(token, input))
    }
    // The phone as the TV's remote: what the TV shows, and pause, play and page turns.
    get("/api/v2/devices/{id}/now") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val now = library.remoteNow(call.request.cookies[readerCookie], call.displayId())
        call.privateResponse()
        call.respond(now)
    }
    post("/api/v2/devices/{id}/commands") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val input = call.sourceRequest<RemoteCommandInput>("invalid_display_request") ?: return@post
        library.remoteCommand(call.request.cookies[readerCookie], call.displayId(), input.action)
        call.privateResponse()
        call.respond(HttpStatusCode.Accepted)
    }
    get("/api/v2/devices") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val devices = library.manageDisplays(call.request.cookies[readerCookie], ::displays)
        call.privateResponse()
        call.respond(devices)
    }
    delete("/api/v2/devices/{id}") {
        if (!call.trustedMutation(config)) return@delete
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.displayId()
        library.manageDisplays(call.request.cookies[readerCookie]) { db, user, _ -> revokeDisplay(db, user, id) }
        call.privateResponse()
        call.respond(HttpStatusCode.NoContent)
    }
    post("/api/v2/editions/{edition}/display") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val input = call.sourceRequest<DisplayReadingInput>("invalid_display_request") ?: return@post
        if (!uuidFormat.matches(input.deviceId) || input.href.length !in 1..1024)
            throw ReaderFailure("invalid_display_request")
        val update = library.sendDisplayReading(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), input)
        call.privateResponse()
        call.respond(update)
    }
    route("/api/v2/editions/{edition}/shared-reading") {
        sharedPlaybackRoutes(config, true) { setup?.active }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<SharedStart>("invalid_shared_command") ?: return@post
            if (!uuidFormat.matches(input.deviceId) || input.href.length !in 1..1024 || input.wpm !in 60..2400)
                throw ReaderFailure("invalid_shared_command")
            val state = library.startSharedPlayback(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]), input)
            call.privateResponse()
            call.respond(state)
        }
        delete {
            if (!call.trustedMutation(config)) return@delete
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            library.stopSharedPlayback(call.request.cookies[readerCookie], checkNotNull(call.parameters["edition"]))
            call.privateResponse()
            call.respond(HttpStatusCode.NoContent)
        }
    }
    put("/api/v2/editions/{edition}/display") {
        if (!call.trustedMutation(config)) return@put
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val command = call.sourceRequest<DisplayCommand>("invalid_display_request") ?: return@put
        if (!uuidFormat.matches(command.deviceId) || !uuidFormat.matches(command.epoch) ||
            !uuidFormat.matches(command.operationId) || command.href.length !in 1..1024 || command.revision < 1)
            throw ReaderFailure("invalid_display_request")
        val update = library.updateDisplayReading(call.request.cookies[readerCookie], requireNotNull(call.parameters["edition"]), command)
        call.privateResponse()
        call.respond(update)
    }
}

internal fun Route.sharedPlaybackRoutes(config: WebConfig, web: Boolean, active: () -> Library?) {
    val cookie = if (web) readerCookie else displayCookie
    get {
        val library = active() ?: throw ReaderFailure("reader_unavailable")
        val session = library.sharedPlayback(call.request.cookies[cookie], call.parameters["edition"])
        call.privateResponse()
        if (session == null) call.respond(HttpStatusCode.NoContent) else call.respond(session)
    }
    get("/text") {
        val library = active() ?: throw ReaderFailure("reader_unavailable")
        val href = call.request.queryParameters["href"]?.takeIf { it.length in 1..1024 }
            ?: throw ReaderFailure("invalid_shared_command")
        val result = library.sharedPlaybackText(call.request.cookies[cookie], call.parameters["edition"], href)
        call.privateResponse()
        call.respond(result)
    }
    post("/commands") {
        if (!call.trustedMutation(config)) return@post
        val library = active() ?: throw ReaderFailure("reader_unavailable")
        val command = call.sourceRequest<SharedCommand>("invalid_shared_command") ?: return@post
        val positioned = command.action in setOf("heartbeat", "pause", "offer", "finish", "speed", "cancel_offer")
        if (!uuidFormat.matches(command.epoch) || !uuidFormat.matches(command.operationId) || command.revision < 1 ||
            (command.action !in setOf("play", "accept", "reclaim", "next") && !positioned) ||
            (command.offset != null && !positioned) ||
            (command.observedEnd != null && (!positioned || command.action == "cancel_offer" || command.observedEnd <= 0)) ||
            ((command.action == "speed") != (command.wpm != null)) || (command.wpm != null && command.wpm !in 60..2400))
            throw ReaderFailure("invalid_shared_command")
        val response = library.sharedPlaybackCommand(call.request.cookies[cookie], call.parameters["edition"], command)
        call.privateResponse()
        call.respond(response)
    }
}
