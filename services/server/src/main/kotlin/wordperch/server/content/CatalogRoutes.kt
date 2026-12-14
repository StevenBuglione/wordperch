package wordperch.server.content

import wordperch.server.keys.readerToken
import wordperch.server.library.providerIdParam
import wordperch.plugin.api.library.Cover

import wordperch.server.http.*
import wordperch.server.library.*
import wordperch.study.VoiceBookmarkGrant
import wordperch.study.VoiceBookmarkStart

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
/** A shelf request's search, writer, series, reading state and order, or null when one of them is not valid. */
internal fun shelfAsk(params: io.ktor.http.Parameters): ShelfAsk? {
    val query = params["query"].orEmpty().trim()
    val author = params["author"]?.let { providerIdParam(it) ?: return null }
    val series = params["series"]?.let { providerIdParam(it) ?: return null }
    val status = params["status"] ?: "all"
    // One of the reader's collections or smart shelves (#135), in its own order unless another is asked for.
    val shelf = params["shelf"]?.let { id -> id.takeIf { it.length in 8..64 && it.all { c -> c.isLetterOrDigit() || c == '-' || c == '_' } } ?: return null }
    val wpm = params["wpm"]?.let { it.toIntOrNull()?.takeIf { w -> w in 60..2400 } ?: return null }
    val sorts = if (shelf != null) setOf("added", "title", "author", "shelf") else setOf("added", "title", "author")
    val sort = params["sort"] ?: if (shelf != null) "shelf" else "added"
    if (query.length > 100 || status !in setOf("all", "reading", "unread", "finished") || sort !in sorts) return null
    return ShelfAsk(query, author, series, status, sort, shelf, wpm)
}

internal fun Route.catalogRoutes(ctx: ServerContext) {
    val store = ctx.store
    val config = ctx.config
    val setup = ctx.setup
    val provider = ctx.provider
    val registry = ctx.registry
    get("/api/v2/books") {
        val library = setup?.active
        val ask = shelfAsk(call.request.queryParameters)
        val cursor = call.request.queryParameters["cursor"]
        if (ask == null || (cursor?.length ?: 0) > wordperch.server.library.MAX_CURSOR) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_catalog_query")
            return@get
        }
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        call.privateResponse()
        call.respond(library.shelf(call.readerToken(), ask, cursor))
    }
    // The issue after this one, offered at the end of a comic (#125).
    get("/api/v2/books/{id}/next-issue") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.nextIssue(call.readerToken(), requireNotNull(call.parameters["id"])))
    }
    route("/api/v2/books/{id}/notes") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.bookNotes(call.readerToken(), requireNotNull(call.parameters["id"])))
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<ReaderNoteInput>("invalid_note", 16_000) ?: return@post
            call.privateResponse()
            call.respond(HttpStatusCode.Created, library.addNote(call.readerToken(), requireNotNull(call.parameters["id"]),
                input, expectedReader = call.request.headers["X-WordPerch-Reader"]))
        }
    }
    // Notes a replaced book file lost the passage of: the closest spots, and the reader's choice for each.
    get("/api/v2/books/{id}/notes/review") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.noteReviews(call.readerToken(), requireNotNull(call.parameters["id"])))
    }
    post("/api/v2/notes/{note}/place") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val note = call.parameters["note"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
        val place = call.sourceRequest<wordperch.server.library.NotePlace>("invalid_note", 2_000) ?: return@post
        call.privateResponse()
        call.respond(library.placeNote(call.readerToken(), note, place))
    }
    post("/api/v2/notes/{note}/leave") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val note = call.parameters["note"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
        library.leaveNote(call.readerToken(), note)
        call.respond(HttpStatusCode.NoContent)
    }
    // Notes started on the TV to finish here.
    get("/api/v2/note-drafts") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        call.privateResponse()
        call.respond(library.noteDrafts(call.readerToken()))
    }
    delete("/api/v2/note-drafts/{draft}") {
        if (!call.trustedMutation(config)) return@delete
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val draft = call.parameters["draft"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
        library.discardNoteDraft(call.readerToken(), draft)
        call.respond(HttpStatusCode.NoContent)
    }
    route("/api/v2/books/{id}/intelligence/bookmark") {
        fun ApplicationCall.voiceLibrary(): Library {
            if (!config.voiceTrial) throw ReaderFailure("assistant_turn_not_found")
            privateResponse()
            return setup?.active ?: throw ReaderFailure("reader_unavailable")
        }
        post("/prepare") {
            if (!call.trustedMutation(config)) return@post
            val library = call.voiceLibrary()
            val start = call.sourceRequest<VoiceBookmarkStart>("invalid_bookmark", 256) ?: return@post
            call.respond(library.prepareVoiceBookmark(call.readerToken(), requireNotNull(call.parameters["id"]), start))
        }
        for (action in listOf("commit", "receipt", "cancel", "undo")) post("/" + action) {
            if (!call.trustedMutation(config)) return@post
            val library = call.voiceLibrary()
            val turn = call.sourceRequest<VoiceBookmarkGrant>("invalid_bookmark", 256) ?: return@post
            val token = call.readerToken()
            val book = requireNotNull(call.parameters["id"])
            if (action == "cancel" || action == "undo") {
                if (action == "undo") library.undoVoiceBookmark(token, book, turn)
                else library.cancelVoiceBookmark(token, book, turn)
                call.respond(HttpStatusCode.NoContent)
            } else call.respond(library.voiceBookmarkResult(token, book, turn, commit = action == "commit"))
        }
    }
    // Lending a book to another reader in the household (#100).
    route("/api/v2/books/{id}/loans") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.bookLoans(call.readerToken(), requireNotNull(call.parameters["id"])))
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<wordperch.server.library.LendInput>("invalid_loan", 1_000) ?: return@post
            if (input.borrower.length !in 1..64) throw ReaderFailure("invalid_loan")
            call.privateResponse()
            call.respond(HttpStatusCode.Created, library.lend(call.readerToken(), requireNotNull(call.parameters["id"]), input.borrower))
        }
    }
    post("/api/v2/loans/{loan}/renew") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val loan = call.parameters["loan"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("loan_not_found")
        call.privateResponse()
        call.respond(library.renewLoan(call.readerToken(), loan))
    }
    delete("/api/v2/loans/{loan}") {
        if (!call.trustedMutation(config)) return@delete
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val loan = call.parameters["loan"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("loan_not_found")
        library.endLoan(call.readerToken(), loan)
        call.respond(HttpStatusCode.NoContent)
    }
    route("/api/v2/books/{id}/bookmarks") {
        get {
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            call.privateResponse()
            call.respond(library.bookmarks(call.readerToken(), requireNotNull(call.parameters["id"])))
        }
        post {
            if (!call.trustedMutation(config)) return@post
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val input = call.sourceRequest<ReaderBookmarkInput>("invalid_bookmark", 4_000) ?: return@post
            call.privateResponse()
            call.respond(HttpStatusCode.Created, library.addBookmark(call.readerToken(), requireNotNull(call.parameters["id"]), input))
        }
    }
    delete("/api/v2/bookmarks/{bookmark}") {
        if (!call.trustedMutation(config)) return@delete
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val bookmark = call.parameters["bookmark"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("bookmark_not_found")
        library.deleteBookmark(call.readerToken(), bookmark)
        call.respond(HttpStatusCode.NoContent)
    }
    // The notebook's suggested changes: merge, tag and file, each accepted or skipped; Accept all sends them together.
    get("/api/v2/notes/suggestions") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val book = call.request.queryParameters["book"]?.takeIf { it.length in 1..64 }
        call.privateResponse()
        call.respond(library.noteSuggestions(call.readerToken(), book))
    }
    post("/api/v2/notes/suggestions/accept") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val request = call.sourceRequest<wordperch.server.library.AcceptSuggestions>("invalid_note", 16_000) ?: return@post
        call.privateResponse()
        call.respond(library.acceptNoteSuggestions(call.readerToken(), request))
    }
    post("/api/v2/notes/suggestions/{suggestion}/skip") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = call.parameters["suggestion"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("suggestion_not_found")
        library.skipNoteSuggestion(call.readerToken(), id)
        call.respond(HttpStatusCode.NoContent)
    }
    get("/api/v2/notes/{note}/revisions") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val note = call.parameters["note"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
        call.privateResponse()
        call.respond(library.noteRevisions(call.readerToken(), note))
    }
    post("/api/v2/notes/{note}/restore") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val note = call.parameters["note"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
        val request = call.sourceRequest<wordperch.server.library.NoteRestore>("invalid_note", 1_000) ?: return@post
        call.privateResponse()
        call.respond(library.restoreNote(call.readerToken(), note, request))
    }
    route("/api/v2/notes/{note}") {
        patch {
            if (!call.trustedMutation(config)) return@patch
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val note = call.parameters["note"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
            val change = call.sourceRequest<ReaderNoteChange>("invalid_note", 16_000) ?: return@patch
            call.privateResponse()
            call.respond(library.changeNote(call.readerToken(), note, change, call.request.headers["X-WordPerch-Reader"]))
        }
        delete {
            if (!call.trustedMutation(config)) return@delete
            val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
            val note = call.parameters["note"]?.takeIf { it.length == 36 } ?: throw ReaderFailure("note_not_found")
            library.deleteNote(call.readerToken(), note, call.request.headers["X-WordPerch-Reader"])
            call.respond(HttpStatusCode.NoContent)
        }
    }
    get("/api/v2/series/{id}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("series_not_found")
        call.privateResponse()
        call.respond(library.seriesDetail(call.readerToken(), id))
    }
    get("/api/v2/authors/{id}") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val id = providerIdParam(call.parameters["id"]) ?: throw ReaderFailure("author_not_found")
        call.privateResponse()
        call.respond(library.authorDetail(call.readerToken(), id))
    }
    get("/api/v2/search") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val query = call.request.queryParameters["query"].orEmpty().trim()
        if (query.length > 100) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_catalog_query")
            return@get
        }
        call.privateResponse()
        call.respond(library.search(call.readerToken(), query))
    }
    get("/api/v2/authors") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        call.privateResponse()
        call.respond(library.authors(call.readerToken()))
    }
    get("/api/v2/series") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        call.privateResponse()
        call.respond(library.seriesGroups(call.readerToken()))
    }
    get("/api/v2/books/{id}") {
        val library = setup?.active
        val source = library
        if (source == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val id = call.parameters["id"] ?: error("Book route missing its ID.")
        call.privateResponse()
        call.respond(source.detail(call.readerToken(), id))
    }
    post("/api/v2/notebook/review") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val grade = call.sourceRequest<wordperch.study.CardGrade>("invalid_card_grade", 512) ?: return@post
        call.privateResponse()
        call.respond(library.gradeCard(call.readerToken(), false, grade, call.request.headers["X-WordPerch-Reader"]))
    }
    get("/api/v2/notebook") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val query = call.request.queryParameters
        call.privateResponse()
        call.respond(library.notebook(call.readerToken(), false, query["before"], query["afterId"]))
    }
    // The reader's own highlights across every book (#143): searched, filtered and paged here, and exported.
    get("/api/v2/highlights") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val q = call.request.queryParameters
        call.privateResponse()
        call.respond(library.highlights(call.readerToken(), false, highlightFilter(q), q["cursor"]))
    }
    post("/api/v2/highlights/export-link") {
        if (!call.trustedMutation(config)) return@post
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val request = call.sourceRequest<HighlightExportRequest>("invalid_export", 2_000) ?: return@post
        val ticket = library.highlightExportTicket(call.readerToken(), request)
        call.privateResponse()
        call.respond(ExportLink("api/v2/highlights/export?ticket=$ticket"))
    }
    get("/api/v2/highlights/export") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val q = call.request.queryParameters
        val ticket = q["ticket"]?.takeIf { it.length == 43 }
        val file = if (ticket != null) library.highlightExportByTicket(ticket)
            else library.highlightExport(call.readerToken(), HighlightExportRequest(q["format"] ?: "markdown", highlightFilter(q)))
        call.privateResponse()
        call.response.header(HttpHeaders.ContentDisposition,
            io.ktor.http.ContentDisposition.Attachment.withParameter(io.ktor.http.ContentDisposition.Parameters.FileName, file.name).toString())
        call.respondBytes(file.bytes, if (file.name.endsWith(".csv")) ContentType.Text.CSV.withParameter("charset", "utf-8")
            else ContentType("text", "markdown").withParameter("charset", "utf-8"))
    }
    get("/api/v2/home") {
        val library = setup?.active
        val query = call.request.queryParameters["query"].orEmpty().trim()
        if (query.length > 100) {
            call.error(HttpStatusCode.UnprocessableEntity, "invalid_catalog_query")
            return@get
        }
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        call.privateResponse()
        call.respond(library.readerHome(call.readerToken(), query, call.request.queryParameters["wpm"]?.toIntOrNull(),
            call.request.queryParameters["utcOffset"]?.toIntOrNull()))
    }
    get("/api/v2/books/{id}/detail") {
        val library = setup?.active
        if (library == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val id = call.parameters["id"] ?: error("Book route missing its ID.")
        call.privateResponse()
        call.respond(library.readerBookDetail(call.readerToken(), id))
    }
    post("/api/v2/books/{id}/prepare") {
        val library = setup?.active
        val origin = call.request.headers[HttpHeaders.Origin]
        val source = library
        if (origin == null || origin !in config.origins) {
            call.error(HttpStatusCode.Forbidden, "untrusted_origin")
            return@post
        }
        if (source == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@post
        }
        val id = call.parameters["id"] ?: error("Prepare route missing its ID.")
        call.privateResponse()
        call.respond(source.prepare(call.readerToken(), id))
    }
    get("/api/v2/books/{id}/cover") {
        val library = setup?.active
        val source = library
        if (source == null) {
            call.error(HttpStatusCode.ServiceUnavailable, "reader_unavailable")
            return@get
        }
        val id = call.parameters["id"] ?: error("Cover route missing its ID.")
        val cover = source.cover(call.readerToken(), id)
        call.privateResponse()
        call.respondBytes(cover.bytes, ContentType.parse(cover.type))
    }
    get("/api/v2/editions/{edition}/publication") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val edition = requireNotNull(call.parameters["edition"])
        val data = library.editionMetadata(call.readerToken(), edition)
        call.privateResponse()
        if (data == null) call.respond(HttpStatusCode.NoContent) else call.respond(data)
    }
    get("/api/v2/editions/{edition}/publication/export") {
        val library = setup?.active ?: throw ReaderFailure("reader_unavailable")
        val edition = requireNotNull(call.parameters["edition"])
        val data = library.exportPublicationMetadata(call.readerToken(), edition)
        call.privateResponse()
        if (data == null) call.respond(HttpStatusCode.NoContent)
        else {
            call.response.header(HttpHeaders.ContentDisposition, "attachment; filename=wordperch-publication.json")
            call.respond(data)
        }
    }
}

/** A highlights filter (#143) from a request's query: q, book, tag, and from and to in epoch seconds. */
internal fun highlightFilter(q: io.ktor.http.Parameters): HighlightFilter {
    fun seconds(name: String) = q[name]?.let { it.toLongOrNull() ?: throw ReaderFailure("invalid_highlight_query") }
    return HighlightFilter(q["q"].orEmpty(), q["book"]?.takeIf { it.isNotEmpty() }, q["tag"]?.takeIf { it.isNotEmpty() }, seconds("from"), seconds("to"))
}
