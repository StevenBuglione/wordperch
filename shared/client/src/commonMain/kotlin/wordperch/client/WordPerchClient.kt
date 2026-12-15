package wordperch.client

import io.ktor.http.encodeURLParameter
import wordperch.study.*
import wordperch.reader.WordRequest
import io.ktor.utils.io.readUTF8Line
import io.ktor.client.plugins.timeout
import io.ktor.client.statement.bodyAsChannel
import io.ktor.client.request.preparePost
import io.ktor.client.request.prepareGet
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.cookies.AcceptAllCookiesStorage
import io.ktor.client.plugins.cookies.CookiesStorage
import io.ktor.client.plugins.cookies.HttpCookies
import io.ktor.client.plugins.defaultRequest
import io.ktor.client.plugins.websocket.webSocket
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.patch
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.URLBuilder
import io.ktor.http.contentType
import io.ktor.http.isSuccess
import io.ktor.http.takeFrom
import io.ktor.serialization.kotlinx.json.json
import kotlinx.serialization.json.Json
import kotlin.random.Random
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/** A failure the server explained, with its machine-readable code. */
class ApiException(val status: Int, val code: String) : Exception("$status $code")

fun ApiException.missingStudyRoute() =
    status in setOf(404, 405) && code in setOf("not_found", "http_404", "http_405", "method_not_allowed")

/**
 * Talks to one WordPerch server. Sessions are the same HttpOnly cookies the web reader uses, kept
 * in [cookies]; an app persists them by supplying its own storage. Mutations carry the server's
 * own origin, which the server checks to refuse cross-site requests.
 */
class WordPerchClient(
    serverUrl: String,
    val cookies: CookiesStorage = AcceptAllCookiesStorage(),
    engine: HttpClient? = null,
) {
    val baseUrl: String = serverUrl.trim().trimEnd('/')
    private val origin: String = URLBuilder().takeFrom(baseUrl).let { "${it.protocol.name}://${it.host}" + portSuffix(it) }
    private val json = Json {
        ignoreUnknownKeys = true
        classDiscriminator = "type"
        // A plugin view part from a newer catalog than this app's is skipped, not a failed view (#107).
        serializersModule = kotlinx.serialization.modules.SerializersModule {
            polymorphicDefaultDeserializer(ViewNode::class) { ViewNode.Unsupported.serializer() }
        }
    }

    val http: HttpClient = (engine ?: HttpClient()).config {
        install(ContentNegotiation) { json(this@WordPerchClient.json) }
        install(HttpCookies) { storage = cookies }
        install(io.ktor.client.plugins.websocket.WebSockets)
        install(HttpTimeout) {
            requestTimeoutMillis = 30_000
            connectTimeoutMillis = 10_000
        }
        expectSuccess = false
        defaultRequest { url(baseUrl + "/") }
    }

    /** Lets go of the connection, for a client made for one background check. */
    fun close() = http.close()

    suspend fun setupStatus(): SetupStatus = http.get("api/v2/setup/status").ok()

    /** Signs in with the reader's own Kavita key. The server keeps the key; the app keeps a session. */
    suspend fun signIn(kavitaKey: String, invitation: String? = null): ReaderProfile =
        http.post("api/v2/auth/kavita") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(SignInBody(kavitaKey.trim(), invitation))
        }.ok()

    /** Signs in with the reader's Kavita username and password; the server keeps neither. */
    suspend fun signInWithPassword(username: String, password: String, invitation: String? = null): ReaderProfile =
        http.post("api/v2/auth/kavita") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(SignInBody("", invitation, username.trim(), password))
        }.ok()

    suspend fun me(): ReaderProfile = http.get("api/v2/me").ok()

    suspend fun signOut() {
        http.post("api/v2/auth/logout") { mutation() }
    }

    /** A page of books: every book, or only one writer's ([author]) or one series' ([series]). */
    /** A page of books; [status] is all, reading, unread or finished, [sort] added, title or author. */
    /** A page of the catalog; with [shelf], of one of the reader's collections or smart shelves (#135), [wpm] for its length rules. */
    suspend fun shelf(
        cursor: String? = null, author: String? = null, series: String? = null, query: String = "", status: String = "all", sort: String = "added",
        shelf: String? = null, wpm: Int? = null,
    ): Shelf = http.get("api/v2/books") { shelfParameters(cursor, author, series, query, status, sort, shelf, wpm) }.ok()
    suspend fun authors(): Authors = http.get("api/v2/authors").ok()
    suspend fun series(): SeriesGroups = http.get("api/v2/series").ok()
    suspend fun seriesDetail(id: String): SeriesDetail = http.get("api/v2/series/${id.encodeURLParameter()}").ok()
    suspend fun authorDetail(id: String): AuthorDetail = http.get("api/v2/authors/${id.encodeURLParameter()}").ok()
    suspend fun search(query: String): SearchResults = http.get("api/v2/search") { parameter("query", query) }.ok()
    suspend fun book(id: String): ShelfBook = http.get("api/v2/books/$id").ok()
    /** The issue after a comic in its series, for "Next issue" at its end (#125). */
    suspend fun nextIssue(bookId: String, display: Boolean = false): NextIssue =
        http.get(if (display) "api/v2/display/books/$bookId/next-issue" else "api/v2/books/$bookId/next-issue").ok()
    /** The reader's highlights and notes in a book, in reading order. */
    suspend fun notes(bookId: String, display: Boolean = false): ReaderNotes =
        http.get(if (display) "api/v2/display/books/$bookId/notes" else "api/v2/books/$bookId/notes").ok()
    /** Saves a note; a TV saves it for the reader it acts for. Sending the same [ReaderNoteInput.id] again returns the same note. */
    suspend fun addNote(bookId: String, input: ReaderNoteInput, display: Boolean = false, expectedReader: String? = null): ReaderNote =
        http.post("api/v2/${if (display) "display/" else ""}books/$bookId/notes") {
            if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
            mutation(); contentType(ContentType.Application.Json); setBody(input)
        }.ok()
    /** A TV keeps a note it heard for the reader to finish on their phone; [ReaderNoteInput.id] is the note's to be. */
    suspend fun addNoteDraft(bookId: String, input: ReaderNoteInput): NoteDraft = http.post("api/v2/display/books/$bookId/note-drafts") {
        mutation(); contentType(ContentType.Application.Json); setBody(input)
    }.ok()
    /** Notes started on another device for the reader to finish here. */
    suspend fun noteDrafts(): List<NoteDraft> = http.get("api/v2/note-drafts").ok<NoteDrafts>().drafts
    suspend fun discardNoteDraft(id: String) { http.delete("api/v2/note-drafts/$id") { mutation() }.ok<Unit>() }
    /** New words for a note; with [expectedRevision], refused (note_changed) if another device changed it since. */
    suspend fun changeNote(id: String, body: String, expectedRevision: Int? = null, expectedReader: String? = null): ReaderNote = http.patch("api/v2/notes/$id") {
        if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
        mutation(); contentType(ContentType.Application.Json); setBody(ReaderNoteChange(body, expectedRevision))
    }.ok()
    suspend fun chapterDebrief(bookId: String, chapter: Int, display: Boolean = false): ChapterDebrief =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/debrief") { parameter("chapter", chapter) }.ok()
    suspend fun noteRevisions(id: String): List<NoteRevision> = http.get("api/v2/notes/$id/revisions").ok<NoteRevisions>().revisions
    /** Restores an earlier revision as a new one. */
    suspend fun restoreNote(id: String, revision: Int, expectedRevision: Int): ReaderNote = http.post("api/v2/notes/$id/restore") {
        mutation(); contentType(ContentType.Application.Json); setBody(NoteRestore(revision, expectedRevision))
    }.ok()
    /** WordPerch's suggested changes to the notebook, in one book or all. */
    suspend fun notebookSuggestions(bookId: String? = null): List<NotebookSuggestion> = http.get("api/v2/notes/suggestions") {
        if (bookId != null) parameter("book", bookId)
    }.ok<NotebookSuggestions>().suggestions
    /** Accepts suggestions together; the same [operation] sent again changes nothing more. */
    suspend fun acceptSuggestions(operation: String, ids: List<String>): SuggestionsAccepted = http.post("api/v2/notes/suggestions/accept") {
        mutation(); contentType(ContentType.Application.Json); setBody(AcceptSuggestions(operation, ids))
    }.ok()
    suspend fun skipSuggestion(id: String) { http.post("api/v2/notes/suggestions/$id/skip") { mutation() }.ok<Unit>() }
    /** Notes in a book whose passage its new file lost, each with the closest spot. */
    suspend fun noteReviews(bookId: String): List<NoteReview> = http.get("api/v2/books/$bookId/notes/review").ok<NoteReviews>().reviews
    /** Puts a note on a passage of the book's current text; its quote becomes that passage. */
    suspend fun placeNote(id: String, place: NotePlace): ReaderNote = http.post("api/v2/notes/$id/place") {
        mutation(); contentType(ContentType.Application.Json); setBody(place)
    }.ok()
    suspend fun leaveNote(id: String) { http.post("api/v2/notes/$id/leave") { mutation() }.ok<Unit>() }
    suspend fun deleteNote(id: String, expectedReader: String? = null) {
        http.delete("api/v2/notes/$id") {
            if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
            mutation()
        }.ok<Unit>()
    }
    /** The reader's bookmarks in a book, in reading order; a TV reads them for the reader it acts for. */
    suspend fun bookmarks(bookId: String, display: Boolean = false): List<ReaderBookmark> =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/bookmarks").ok<ReaderBookmarks>().bookmarks
    suspend fun addBookmark(bookId: String, input: ReaderBookmarkInput, display: Boolean = false): ReaderBookmark =
        http.post("api/v2/${if (display) "display/" else ""}books/$bookId/bookmarks") {
            mutation(); contentType(ContentType.Application.Json); setBody(input)
        }.ok()
    internal suspend fun prepareVoiceBookmark(bookId: String, reader: String): VoiceBookmarkGrant =
        http.post("api/v2/books/$bookId/intelligence/bookmark/prepare") {
            mutation(); contentType(ContentType.Application.Json); setBody(VoiceBookmarkStart(reader))
        }.ok()

    internal suspend fun voiceBookmark(bookId: String, grant: VoiceBookmarkGrant, commit: Boolean): ReaderBookmark =
        http.post("api/v2/books/$bookId/intelligence/bookmark/${if (commit) "commit" else "receipt"}") {
            mutation(); contentType(ContentType.Application.Json); setBody(grant)
        }.ok()

    internal suspend fun undoVoiceBookmark(bookId: String, grant: VoiceBookmarkGrant) {
        val response = http.post("api/v2/books/$bookId/intelligence/bookmark/undo") {
            mutation(); contentType(ContentType.Application.Json); setBody(grant)
        }
        if (response.status.value != 204) {
            response.ok<Unit>()
            throw ApiException(response.status.value, "undo_unconfirmed")
        }
    }

    internal suspend fun cancelVoiceBookmark(bookId: String, grant: VoiceBookmarkGrant) {
        http.post("api/v2/books/$bookId/intelligence/bookmark/cancel") {
            mutation(); contentType(ContentType.Application.Json); setBody(grant)
        }.ok<Unit>()
    }

    suspend fun deleteBookmark(id: String, display: Boolean = false) {
        http.delete("api/v2/${if (display) "display/" else ""}bookmarks/$id") { mutation() }.ok<Unit>()
    }

    suspend fun gradeCard(display: Boolean, grade: wordperch.study.CardGrade, expectedOwner: String? = null): wordperch.study.CardReview =
        http.post("api/v2/" + (if (display) "display/" else "") + "notebook/review") {
            if (expectedOwner != null) header(if (display) "X-WordPerch-Display" else "X-WordPerch-Reader", expectedOwner) // i18n-ignore: an HTTP header name
            mutation(); contentType(ContentType.Application.Json); setBody(grade)
        }.ok()

    /** The reader's own highlights across books (#143), newest first, a page at a time; a TV asks for its reader's. */
    suspend fun highlights(display: Boolean, filter: HighlightFilter, cursor: String? = null): HighlightPage =
        http.get("api/v2/" + (if (display) "display/" else "") + "highlights") {
            highlightParameters(filter)
            if (cursor != null) parameter("cursor", cursor)
        }.ok()
    /** A link a browser can download the highlights export from, once, in the next five minutes. */
    suspend fun highlightExportLink(request: HighlightExportRequest): String = "$baseUrl/" + http.post("api/v2/highlights/export-link") {
        mutation(); contentType(ContentType.Application.Json); setBody(request)
    }.ok<ExportLink>().path
    /** The highlights export itself, as text, for a phone's share sheet. */
    suspend fun highlightExport(request: HighlightExportRequest): String = http.get("api/v2/highlights/export") {
        parameter("format", request.format)
        highlightParameters(request.filter)
    }.let { if (it.status.isSuccess()) it.body<ByteArray>().decodeToString() else it.ok<String>() }

    private fun io.ktor.client.request.HttpRequestBuilder.highlightParameters(filter: HighlightFilter) {
        if (filter.q.isNotBlank()) parameter("q", filter.q.trim())
        filter.book?.let { parameter("book", it) }
        filter.tag?.let { parameter("tag", it) }
        filter.from?.let { parameter("from", it) }
        filter.to?.let { parameter("to", it) }
    }

    /** A page across books, ordered by the last change and note id. */
    suspend fun notebook(display: Boolean, after: DisplayNote? = null): NotebookPage =
        http.get("api/v2/" + (if (display) "display/" else "") + "notebook") {
            if (after != null) {
                parameter("before", after.createdAt)
                parameter("afterId", after.id)
            }
        }.ok()

    /**
     * [wpm], the reader's Reading speed on this device, sizes Home's short reads (#99). [utcOffset], the device clock's
     * minutes ahead of UTC, keeps Home's rows the same through the reader's own day.
     */
    suspend fun home(query: String = "", wpm: Int? = null, utcOffset: Int? = null): DisplayHome =
        http.get("api/v2/home") {
            if (query.isNotBlank()) parameter("query", query); wpm?.let { parameter("wpm", it) }; utcOffset?.let { parameter("utcOffset", it) }
        }.ok()
    suspend fun bookDetail(id: String): DisplayBookDetail = http.get("api/v2/books/$id/detail").ok()

    suspend fun intelligence(display: Boolean = false, book: String? = null, expectedReader: String? = null): IntelligenceState =
        http.get(if (display) "api/v2/display/intelligence" else "api/v2/me/intelligence") {
            if (!display && expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
            book?.let { parameter("book", it) }
        }.ok()

    suspend fun changeIntelligence(change: IntelligenceChange, expectedReader: String? = null): IntelligenceState =
        http.patch("api/v2/me/intelligence") {
            if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
            mutation(); contentType(ContentType.Application.Json); setBody(change)
        }.ok()

    // AI providers the reader signs in to with their own account (#101). [surface] is "phone", "tablet", "desktop" or
    // "web": where the reader is. A TV reads the connections and may show a QR code, but never signs in.
    suspend fun aiConnections(): AiConnections = http.get("api/v2/me/ai").ok()

    /** Whether this reader may talk with the operator's ChatGPT voice now (#170). */
    suspend fun voiceAvailability(): VoiceAvailability = http.get("api/v2/me/voice").ok()

    /**
     * A live voice session about the passage at [href] and [offset] in [bookId], for as long as [session] runs. The
     * server takes the passage from its own copy, within what the reader has read; nothing is heard before
     * [VoiceSocket.listen].
     */
    suspend fun talk(bookId: String, href: String, offset: Int, spoken: Boolean, session: suspend VoiceSession.() -> Unit) {
        val url = URLBuilder().takeFrom(baseUrl).apply {
            protocol = if (protocol.name == "https") io.ktor.http.URLProtocol.WSS else io.ktor.http.URLProtocol.WS
            pathSegments = pathSegments.filter { it.isNotEmpty() } + listOf("api", "v2", "me", "voice", "live")
        }.buildString()
        http.webSocket(url, request = { mutation() }) {
            VoiceSocket(this).apply { open(bookId, href, offset, spoken) }.session()
        }
    }
    suspend fun beginAiSignIn(provider: String, surface: String): AiSignInStarted =
        http.post("api/v2/me/ai/$provider/sign-in") { mutation(); header("X-WordPerch-Surface", surface) }.ok()
    suspend fun aiSignInProgress(provider: String, flow: String): AiSignInProgress = http.get("api/v2/me/ai/$provider/sign-in/$flow").ok()
    /** Passes the provider's code once. Only the account category comes back. */
    suspend fun completeAiSignIn(provider: String, flow: String, code: String, surface: String): AiAccount =
        http.post("api/v2/me/ai/$provider/sign-in/$flow") {
            mutation(); header("X-WordPerch-Surface", surface); contentType(ContentType.Application.Json); setBody(AiCode(code))
        }.ok()
    suspend fun cancelAiSignIn(provider: String, flow: String) { http.delete("api/v2/me/ai/$provider/sign-in/$flow") { mutation() }.ok<Unit>() }
    suspend fun aiHandoff(provider: String, surface: String): AiHandoff =
        http.post("api/v2/me/ai/$provider/handoff") { mutation(); header("X-WordPerch-Surface", surface) }.ok()
    suspend fun redeemAiHandoff(provider: String, reference: String, surface: String): AiSignInStarted =
        http.post("api/v2/me/ai/$provider/handoff/redeem") {
            mutation(); header("X-WordPerch-Surface", surface); contentType(ContentType.Application.Json); setBody(AiHandoffRedeem(reference))
        }.ok()
    suspend fun disconnectAi(provider: String): AiDisconnected = http.delete("api/v2/me/ai/$provider") { mutation() }.ok()
    /** Seals an API key in this reader's vault slot (`kind/provider`). The key is never returned. */
    suspend fun linkAiKey(credential: String, key: String) {
        linkCredential(credential.substringBefore('/'), credential.substringAfter('/'), key)
    }

    suspend fun bookPrivacy(book: String, change: BookPrivacy, expectedReader: String? = null): BookPrivacy =
        http.put("api/v2/me/books/$book/intelligence") {
            if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
            mutation(); contentType(ContentType.Application.Json); setBody(change)
        }.ok()

    suspend fun createLink(): LinkCode = http.post("api/v2/intelligence/pairings") { mutation() }.ok()
    suspend fun linkStatus(): LinkCode = http.get("api/v2/intelligence/pairings").ok()
    suspend fun cancelLink(code: String) {
        http.post("api/v2/intelligence/pairings/cancel") {
            mutation(); contentType(ContentType.Application.Json); setBody(LinkCancellation(code))
        }.ok<Unit>()
    }
    suspend fun confirmLink(input: LinkConfirmation): LinkedDevice = http.post("api/v2/intelligence/pairings/confirm") {
        mutation(); contentType(ContentType.Application.Json); setBody(input)
    }.ok()
    suspend fun linkedDevices(): List<LinkedDevice> = http.get("api/v2/me/intelligence/devices").ok()
    suspend fun removeLink(device: String) {
        http.delete("api/v2/me/intelligence/devices/$device") { mutation() }.ok<Unit>()
    }
    suspend fun planTrial(input: TrialRequest): DemoResult = http.post("api/v2/intelligence/plan-trial") {
        mutation(); contentType(ContentType.Application.Json); setBody(input)
    }.ok()
    private fun companionPath(display: Boolean) = if (display) "api/v2/display/intelligence/companion" else "api/v2/intelligence/companion"
    suspend fun requestCompanion(display: Boolean, operation: String): CompanionHandoff = http.post(companionPath(display)) {
        mutation(); contentType(ContentType.Application.Json); setBody(CompanionRequest(operation))
    }.ok()
    suspend fun companionStatus(display: Boolean, operation: String): CompanionHandoff =
        http.get("${companionPath(display)}/$operation").ok()
    suspend fun stopCompanion(display: Boolean, operation: String): CompanionHandoff =
        http.post("${companionPath(display)}/$operation/cancel") { mutation() }.ok()
    suspend fun reviewCompanion(input: CompanionReview) {
        http.post("api/v2/intelligence/companion/review") {
            mutation(); contentType(ContentType.Application.Json); setBody(input)
        }.ok<Unit>()
    }

    suspend fun demo(input: DemoRequest): DemoResult = http.post("api/v2/intelligence/demo") {
        mutation(); contentType(ContentType.Application.Json); setBody(input)
    }.ok()
    suspend fun demoStatus(operation: String): DemoResult = http.get("api/v2/intelligence/operations/$operation").ok()
    suspend fun cancelDemo(operation: String): DemoResult =
        http.post("api/v2/intelligence/operations/$operation/cancel") { mutation() }.ok()

    suspend fun modelUsage(expectedReader: String? = null): List<ModelReceipt> = http.get("api/v2/me/intelligence/usage") {
        if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
    }.ok()

    /** One receipt, read again. Checking never sends anything to a model. */
    suspend fun modelReceipt(id: String, expectedReader: String? = null): ModelReceipt =
        http.get("api/v2/me/intelligence/usage/${receiptId(id)}") {
            if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
        }.ok()

    /** Marks an unknown request as not charged, or clears the mark. */
    suspend fun resolveReceipt(id: String, notCharged: Boolean, expectedReader: String? = null): ModelReceipt =
        http.put("api/v2/me/intelligence/usage/${receiptId(id)}") {
            mutation(); contentType(ContentType.Application.Json); setBody(wordperch.study.ReceiptResolution(notCharged))
            if (expectedReader != null) header("X-WordPerch-Reader", expectedReader) // i18n-ignore: an HTTP header name
        }.ok()

    /** For the owner: each reader's totals, without what they asked about. */
    suspend fun readerUsage(): List<wordperch.study.ReaderUsage> = http.get("api/v2/admin/intelligence/usage").ok()

    private fun receiptId(id: String) = id.also { require(it.matches(Regex("[A-Za-z0-9_-]{1,64}"))) }

    private fun studyBase(display: Boolean) = if (display) "api/v2/display" else "api/v2"

    private fun aiTaskBase(display: Boolean) = if (display) "api/v2/display/me/ai/tasks" else "api/v2/me/ai/tasks"

    /** The reader's AI tasks (#211, #212): what is running now, and what ran in the last seven days. A TV lists its reader's. */
    suspend fun aiTasks(display: Boolean = false): AiTasks = http.get(aiTaskBase(display)).ok()

    suspend fun aiTask(id: String, display: Boolean = false): AiTask = http.get("${aiTaskBase(display)}/${taskId(id)}").ok()

    /** Stops a task on the server, whatever kind it is. A task that already ended comes back as it is. */
    suspend fun cancelAiTask(id: String, display: Boolean = false): AiTask =
        http.post("${aiTaskBase(display)}/${taskId(id)}/cancel") { mutation() }.ok()

    /**
     * Follows the reader's task stream until the server or the network closes it, handing each event to [onEvent]: a
     * snapshot of what is running first, then every change. An event this app doesn't know yet is skipped.
     */
    suspend fun aiTaskEvents(display: Boolean = false, onEvent: suspend (AiTaskEvent) -> Unit) {
        http.prepareGet("${aiTaskBase(display)}/events") {
            // The stream stays open; the server's pings show it is alive.
            timeout { requestTimeoutMillis = Long.MAX_VALUE; socketTimeoutMillis = 90_000 }
        }.execute { response ->
            if (!response.status.isSuccess()) response.ok<Unit>()
            val body = response.bodyAsChannel()
            while (true) {
                val line = body.readUTF8Line(1024 * 1024) ?: return@execute
                if (line.isBlank()) continue
                val event = try { json.decodeFromString<AiTaskEvent>(line) }
                    catch (_: kotlinx.serialization.SerializationException) { continue }
                    catch (_: IllegalArgumentException) { continue }
                onEvent(event)
            }
        }
    }

    private fun aiThreadBase(display: Boolean) = if (display) "api/v2/display/me/ai/threads" else "api/v2/me/ai/threads"

    /** The reader's saved conversations (#211), pinned first, then the most recently used. [q] searches what was said. */
    suspend fun aiThreads(
        book: String? = null, mode: String? = null, q: String? = null, archived: Boolean = false, display: Boolean = false,
    ): AiThreads = http.get(aiThreadBase(display)) {
        book?.let { parameter("book", it) }; mode?.let { parameter("mode", it) }; q?.let { parameter("q", it) }
        if (archived) parameter("archived", "true")
    }.ok()

    suspend fun createAiThread(input: NewAiThread, display: Boolean = false): AiThread =
        http.post(aiThreadBase(display)) { mutation(); contentType(ContentType.Application.Json); setBody(input) }.ok()

    /** A thread with its messages, oldest first. */
    suspend fun aiThread(id: String, display: Boolean = false): AiThreadPage = http.get("${aiThreadBase(display)}/${taskId(id)}").ok()

    suspend fun changeAiThread(id: String, change: AiThreadChange, display: Boolean = false): AiThread =
        http.patch("${aiThreadBase(display)}/${taskId(id)}") { mutation(); contentType(ContentType.Application.Json); setBody(change) }.ok()

    suspend fun deleteAiThread(id: String, display: Boolean = false) {
        http.delete("${aiThreadBase(display)}/${taskId(id)}") { mutation() }.ok<Unit>()
    }

    /** Sends a message; its answer arrives on the task stream. [send]'s operation id makes a retry the same send. */
    suspend fun sendAiMessage(id: String, send: AiSend, display: Boolean = false): AiSendResult =
        http.post("${aiThreadBase(display)}/${taskId(id)}/messages") { mutation(); contentType(ContentType.Application.Json); setBody(send) }.ok()

    /** The chat composer's model sheet: the accounts and models the reader may pick, and their default per mode. */
    suspend fun aiModels(display: Boolean = false): wordperch.study.AiModels =
        http.get(if (display) "api/v2/display/me/ai/models" else "api/v2/me/ai/models").ok()

    /** Stars models in the chat's model menu (#241); the server keeps them for every device. */
    suspend fun favorAiModels(favorites: List<wordperch.study.AiModelChoice>, display: Boolean = false): wordperch.study.AiModelFavorites =
        http.put(if (display) "api/v2/display/me/ai/models/favorites" else "api/v2/me/ai/models/favorites") {
            mutation(); contentType(ContentType.Application.Json); setBody(wordperch.study.AiModelFavorites(favorites))
        }.ok()

    /** Stops the answer being written in a thread. */
    suspend fun stopAiThread(id: String, display: Boolean = false): AiThread =
        http.post("${aiThreadBase(display)}/${taskId(id)}/stop") { mutation() }.ok()

    /** The owner's view of background AI work, and how many reader tasks are running. */
    suspend fun adminAiTasks(): AdminAiTasks = http.get("api/v2/admin/ai/tasks").ok()

    suspend fun cancelBackgroundAiTask(id: String): AiTask =
        http.post("api/v2/admin/ai/tasks/${taskId(id)}/cancel") { mutation() }.ok()

    private fun taskId(id: String) = id.takeIf { it.matches(Regex("[A-Za-z0-9_-]{1,64}")) }
        ?: throw ApiException(404, "ai_task_not_found")
    private fun operationPath(id: String, display: Boolean): String {
        require(id.matches(Regex("[0-9a-fA-F-]{36}")))
        return "${studyBase(display)}/intelligence/operations/$id"
    }

    /** Where a personal recap can start and end, from the reader's own history. Asks no model (#61). */
    suspend fun recapScopes(book: String, display: Boolean = false): wordperch.study.RecapScopes =
        http.get("${studyBase(display)}/books/$book/recap-scopes").ok()

    suspend fun prepareStudy(book: String, input: StudyRequest, display: Boolean = false): PreparedStudy =
        http.post("${studyBase(display)}/books/$book/intelligence/prepare") {
            mutation(); contentType(ContentType.Application.Json); setBody(input)
        }.ok()

    /** Retrieval only. In particular, a missing route must never trigger a legacy study request. */
    suspend fun restoreStudy(
        book: String, plan: PreparedStudy, display: Boolean = false, quizSession: String? = null,
    ): StudyPage {
        val page = http.post("${studyBase(display)}/books/$book/intelligence/restore") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(StudyRun(plan.operationId, plan.preparationId))
        }.ok<StudyPage>()
        val expected = when (plan.task) {
            "quiz" -> !quizSession.isNullOrBlank() && page.session == quizSession &&
                page.questions.isNotEmpty() && page.results.isNotEmpty() && page.blocks.isEmpty()
            "explain", "recap" -> quizSession == null && page.session == null &&
                page.blocks.isNotEmpty() && page.questions.isEmpty()
            else -> false
        }
        if (!expected || page.mode != plan.task || page.upTo != plan.throughChapter ||
            page.preparing || !page.valid() || page.message != null) throw ApiException(409, "intelligence_conflict")
        return page
    }

    suspend fun saveParagraph(book: String, selection: StudySave, display: Boolean = false): SavedParagraph =
        http.post("${studyBase(display)}/books/$book/intelligence/save") {
            mutation(); contentType(ContentType.Application.Json); setBody(selection)
        }.ok()

    suspend fun studyOperation(id: String, display: Boolean = false): StudyOperation =
        http.get(operationPath(id, display)).ok()

    suspend fun cancelStudy(id: String, display: Boolean = false): StudyOperation =
        http.post(operationPath(id, display) + "/cancel") { mutation() }.ok()

    private suspend fun runStudy(book: String, run: StudyRun, display: Boolean, preview: (StudyPage) -> Unit) =
        http.preparePost("${studyBase(display)}/books/$book/intelligence/run") {
            mutation()
            timeout { requestTimeoutMillis = 90_000 }
            contentType(ContentType.Application.Json)
            setBody(run)
        }.execute { it.studyFrames(preview) }

    /** Only old servers with a missing prepare route use the single-step protocol. Once prepared,
     * never redispatch through another route, even on a lost stream or an expired operation. */
    suspend fun study(
        bookId: String, request: StudyRequest, display: Boolean = false,
        onPrepared: (PreparedStudy) -> Unit = {}, preview: (StudyPage) -> Unit = {},
    ): StudyPage {
        if (request.resumeOnly && (request.operationId == null || request.mode != "quiz" || request.choice != "source" || request.restart))
            throw ApiException(409, "intelligence_conflict")
        if (request.compareTo != null || HighlightTarget.from(request.choice) != null)
            throw ApiException(409, "intelligence_confirmation_required")
        return executeStudy(bookId, request, display, onPrepared, preview) { it.automaticFor(request) }
    }

    /** Never forward text or issue a legacy request. Match the server preview to
     * the exact highlight displayed before the reader chose Send for approval. */
    suspend fun explainOnComputer(
        book: String, note: String, source: StudySource, choice: TrialChoice, operation: String,
        onPrepared: (PreparedStudy) -> Unit = {},
    ): StudyPage {
        val target = HighlightTarget.from(choice.id)
        if (target == null || !target.accepts(choice) ||
            target.fixedSample && source.quote != HighlightTarget.sampleQuote)
            throw ApiException(409, "intelligence_confirmation_required")
        val request = StudyRequest("explain", noteId = note, choice = choice.id, operationId = operation)
        var through: Int? = null
        val result = executeStudy(book, request, false, { through = it.throughChapter; onPrepared(it) }, {}) { plan ->
            val page = plan.preview
            plan.operationId == operation && plan.preparationId.isNotBlank() && plan.task == "explain" &&
                plan.destination == target.destination && plan.recipient == target.recipient &&
                plan.modelId == choice.id && plan.model == choice.label && plan.billing == target.billing &&
                !plan.includesNoteBody && plan.excerpts == 1 && plan.needs.isEmpty() && plan.supportsSaving &&
                plan.compareTo == null && !plan.comparisonAllowed && plan.cachedModel == null &&
                page == StudyPage("explain", plan.throughChapter, sources = listOf(source), preparing = true) &&
                page.valid()
        }
        return verifiedHighlight(result, through, source, target)
    }

    suspend fun restoreHighlight(book: String, plan: PreparedStudy, source: StudySource): StudyPage {
        val choice = plan.answerModel() ?: throw ApiException(409, "intelligence_conflict")
        val target = HighlightTarget.from(choice.id)
        if (target == null || !target.accepts(choice) || plan.destination != target.destination ||
            plan.recipient != target.recipient || plan.billing != target.billing ||
            target.fixedSample && source.quote != HighlightTarget.sampleQuote)
            throw ApiException(409, "intelligence_conflict")
        return verifiedHighlight(restoreStudy(book, plan), plan.throughChapter, source, target)
    }

    private fun verifiedHighlight(result: StudyPage, through: Int?, source: StudySource, target: HighlightTarget): StudyPage {
        val points = result.blocks.filter { it.ai }
        val cited = target == HighlightTarget.PERSONAL && points.map { it.kind } == listOf("Meaning", "Detail") && // i18n-ignore: block kinds the server's answer is checked against
            points.last().text.length in 4..120 && points.last().text in source.quote
        if (result.mode != "explain" || result.upTo != through || result.chapter != null ||
            result.sources != listOf(source) || result.preparing || result.cached || result.session != null ||
            !result.valid() || result.quality().outcome == QualityOutcome.Rejected ||
            result.questions.isNotEmpty() || (points.size > 1 && !cited) || points.any {
                it.kind !in setOf("Meaning", "Detail") || it.sources != listOf(0) || it.text.isBlank() || // i18n-ignore: block kinds the server's answer is checked against
                    it.text.length > 450 || it.text.any { ch -> ch.isISOControl() || ch.category == CharCategory.FORMAT }
            })
            throw ApiException(409, "intelligence_conflict")
        return result
    }

    /**
     * Called only by the explicit Compare action. Neither answer is serialized as part of the request, and the first
     * is reused, never asked again. A comparison the reader pays for runs only if [confirm] returns true after showing
     * the prepared account and cost; nothing is sent before that, and a free or local route isn't asked (#67).
     */
    suspend fun compareStudy(
        bookId: String, request: StudyRequest, original: PreparedStudy, first: StudyPage,
        selected: ModelOption, operationId: String, display: Boolean = false,
        confirm: suspend (PreparedStudy) -> Boolean = { false },
        onPrepared: (PreparedStudy) -> Unit = {},
    ): StudyPage {
        val next = request.copy(choice = selected.id, operationId = operationId, compareTo = original.operationId)
        if (!original.comparisonAllowed || request.compareTo != null || request.mode !in setOf("explain", "recap") ||
            operationId == original.operationId) throw ApiException(409, "intelligence_confirmation_required")
        val answer = executeStudy(bookId, next, display, onPrepared, {}) {
            it.approvedComparison(next, original, first, selected) && (!it.paid || confirm(it))
        }
        return verifiedComparison(first, answer)
    }

    suspend fun restoreComparison(book: String, plan: PreparedStudy, first: StudyPage, display: Boolean): StudyPage =
        verifiedComparison(first, restoreStudy(book, plan, display))

    private fun verifiedComparison(first: StudyPage, answer: StudyPage): StudyPage {
        if (answer.mode != first.mode || answer.sources != first.sources || answer.upTo != first.upTo ||
            answer.chapter != first.chapter || answer.preparing || !answer.valid() || answer.blocks.none { it.ai } ||
            answer.quality().outcome == QualityOutcome.Rejected)
            throw ApiException(409, "intelligence_conflict")
        return answer
    }

    private suspend fun executeStudy(
        bookId: String, request: StudyRequest, display: Boolean, onPrepared: (PreparedStudy) -> Unit,
        preview: (StudyPage) -> Unit, approved: suspend (PreparedStudy) -> Boolean,
    ): StudyPage {
        if (request.operationId != null && request.mode in setOf("explain", "recap", "quiz")) {
            val plan = try {
                prepareStudy(bookId, request, display)
            } catch (e: ApiException) {
                if (request.resumeOnly || request.compareTo != null || HighlightTarget.from(request.choice) != null || !e.missingStudyRoute()) throw e
                null
            }
            if (plan != null) {
                val id = requireNotNull(request.operationId)
                var finished = false
                try {
                    if (!approved(plan)) throw ApiException(409, "intelligence_confirmation_required")
                    onPrepared(plan)
                    plan.preview?.let(preview)
                    // The confirmation goes back only once approved: for a paid comparison, after the reader confirmed.
                    val run = StudyRun(id, plan.preparationId, plan.confirmation)
                    val page = try {
                        runStudy(bookId, run, display, preview)
                    } catch (failure: Exception) {
                        if (failure !is IncompleteStudy && failure !is kotlinx.io.IOException) throw failure
                        val current = studyOperation(id, display)
                        if (current.operation != id || current.status !in setOf("running", "completed")) throw failure
                        runStudy(bookId, run, display, preview)
                    }
                    if (request.resumeOnly && (!page.cached || page.mode != "quiz" || page.session.isNullOrBlank() ||
                            page.questions.isEmpty() || page.results.size >= page.questions.size))
                        throw ApiException(409, "intelligence_conflict")
                    finished = true
                    return page
                } catch (e: ApiException) {
                    if (e.status == 404 || e.status == 405) throw ApiException(409, "intelligence_conflict")
                    throw e
                } finally {
                    if (!finished) withContext(NonCancellable) {
                        withTimeoutOrNull(2000) {
                            try { cancelStudy(id, display) }
                            catch (e: CancellationException) { throw e }
                            catch (_: Exception) { /* Expiry also invalidates an unreachable operation. */ }
                        }
                    }
                }
            }
        }
        return http.preparePost("${studyBase(display)}/books/$bookId/study") {
            mutation()
            timeout { requestTimeoutMillis = 90_000 }
            contentType(ContentType.Application.Json)
            setBody(request)
        }.execute { it.studyFrames(preview) }
    }

    private class IncompleteStudy : Exception("Study stream closed early") // i18n-ignore: an internal exception, never shown

    private suspend fun HttpResponse.studyFrames(preview: (StudyPage) -> Unit): StudyPage {
        if (!status.isSuccess()) ok<Unit>()
        val body = bodyAsChannel()
        while (true) {
            val line = body.readUTF8Line(256 * 1024) ?: throw IncompleteStudy()
            if (line.isBlank()) continue
            val frame = try { json.decodeFromString<StudyPage>(line) }
                catch (_: kotlinx.serialization.SerializationException) { throw ApiException(422, "study_unchecked") }
            // A malformed frame is never shown. The reader is offered the original passages instead.
            if (!frame.valid()) throw ApiException(422, "study_unchecked")
            if (!frame.preparing) return frame
            if (frame.sources.isNotEmpty()) preview(frame)
        }
    }

    suspend fun ask(bookId: String, question: String, previous: String? = null, noteId: String? = null,
        choice: String? = null, operationId: String? = null): AskAnswer = http.post("api/v2/books/$bookId/ask") {
        mutation(); contentType(ContentType.Application.Json); setBody(AskRequest(question, previous, noteId, choice, operationId))
    }.ok()
    /** X-Ray for this page ([href] from [from] to [to]), this chapter ([href]) or the book so far; a TV reads it for its reader. */
    suspend fun xray(bookId: String, scope: String, href: String? = null, from: Int? = null, to: Int? = null, display: Boolean = false): XrayIndex =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/xray") {
            parameter("scope", scope); href?.let { parameter("href", it) }; from?.let { parameter("from", it) }; to?.let { parameter("to", it) }
        }.ok()
    /** One person or place in X-Ray; [describe] asks the server's AI who they are so far, which takes longer. */
    suspend fun xrayPerson(bookId: String, name: String, display: Boolean = false): XrayPerson =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/xray/person") {
            parameter("name", name)
        }.ok()
    suspend fun describePerson(bookId: String, request: XrayDescription, display: Boolean = false): XrayPerson =
        http.post("api/v2/${if (display) "display/" else ""}books/$bookId/xray/person") {
            mutation(); contentType(ContentType.Application.Json); setBody(request)
        }.ok()
    /** Defines a word picked in a book, translates it on request, and finds it in what's been read. */
    suspend fun lookUpWord(bookId: String, request: WordRequest): WordLookup =
        http.post("api/v2/books/$bookId/word") {
            mutation(); contentType(ContentType.Application.Json); setBody(request)
        }.ok()
    suspend fun prepare(bookId: String): ReadingCopy = http.post("api/v2/books/$bookId/prepare") { mutation() }.ok()
    suspend fun manifest(edition: String): ReadingManifest = http.get("api/v2/editions/$edition/manifest").ok()
    /** Text this device saved for reading without the server; asked before the server is. */
    var savedText: ((edition: String, id: String) -> String?)? = null

    suspend fun block(edition: String, id: String): TextBlock =
        savedText?.invoke(edition, id)?.let { TextBlock(BlockDescriptor(id, "", 0, 0, it.length, ""), it) }
            ?: http.get("api/v2/editions/$edition/blocks/$id").ok()

    /** Text saved on this device for a chapter's markup; asked before the server is. */
    var savedMarkup: ((edition: String, href: String) -> List<ReadingMark>?)? = null

    /** A chapter's headings, emphasis, notes and pictures. */
    /** A prepared PDF's pages, to read in their original layout (#124). */
    suspend fun pdfLayout(edition: String, display: Boolean = false): PdfLayout =
        http.get(if (display) "api/v2/display/editions/$edition/pages" else "api/v2/editions/$edition/pages").ok()
    /** Page [page] (from 1) drawn [width] pixels wide, one of the layout's widths. */
    suspend fun pdfPage(edition: String, page: Int, width: Int, display: Boolean = false): ByteArray? =
        http.get(if (display) "api/v2/display/editions/$edition/pages/$page" else "api/v2/editions/$edition/pages/$page") {
            parameter("width", width)
        }.bytesOrNull()
    /** The words on page [page] (from 1) of a text PDF and where each is in its chapter's text; none on a scan. */
    suspend fun pdfWords(edition: String, page: Int, display: Boolean = false): PdfWords =
        http.get(if (display) "api/v2/display/editions/$edition/pages/$page/words" else "api/v2/editions/$edition/pages/$page/words").ok()
    /** A link the device's own browser can download the book's original file from, once, in the next five minutes. */
    suspend fun originalLink(edition: String): String = "$baseUrl/" + http.post("api/v2/editions/$edition/content-link") { mutation() }.ok<ExportLink>().path
    suspend fun markup(edition: String, href: String, display: Boolean = false): ChapterMarkup =
        (if (display) null else savedMarkup?.invoke(edition, href)?.let { ChapterMarkup(href, it) })
            ?: http.get(if (display) "api/v2/display/editions/$edition/markup" else "api/v2/editions/$edition/markup") { parameter("href", href) }.ok()

    /** A picture from the book. */
    suspend fun bookImage(edition: String, path: String, display: Boolean = false): ByteArray? =
        http.get(if (display) "api/v2/display/editions/$edition/image" else "api/v2/editions/$edition/image") { parameter("path", path) }.bytesOrNull()

    suspend fun progress(edition: String): Checkpoint? {
        val response = http.get("api/v2/editions/$edition/progress")
        return if (response.status == HttpStatusCode.NoContent) null else response.ok()
    }

    /**
     * Saves the reading position. [expectedRevision] is the revision this device last saw (0 for
     * none); when another device moved on, the server answers with its position instead.
     */
    suspend fun saveProgress(edition: String, readerId: String, href: String, offset: Int, expectedRevision: Int, device: String? = null): SaveResult {
        val response = http.put("api/v2/editions/$edition/progress") {
            mutation()
            header("Idempotency-Key", operationId()) // i18n-ignore: an HTTP header name
            header("WordPerch-Reader", readerId) // i18n-ignore: an HTTP header name
            if (expectedRevision == 0) header(HttpHeaders.IfNoneMatch, "*") else header(HttpHeaders.IfMatch, "\"$expectedRevision\"")
            contentType(ContentType.Application.Json)
            setBody(CheckpointBody(href, offset, device))
        }
        return when (response.status) {
            HttpStatusCode.PreconditionFailed -> SaveResult.Moved(response.body<StaleBody>().current)
            else -> SaveResult.Saved(response.ok())
        }
    }

    suspend fun cover(id: String): ByteArray? = http.get("api/v2/books/$id/cover").bytesOrNull()

    /** Covers for the sign-in wall. Needs no sign-in, and names no book. */
    suspend fun showcase(): Showcase = http.get("api/v2/showcase").ok()

    /** The server's version and build, for Settings → About. Needs no sign-in. */
    suspend fun release(): ServerRelease = http.get("api/v2/release").ok()

    /** The server's release-notes page, to open in a browser. */
    fun releaseNotesUrl(): String = "$baseUrl/release-notes"

    /** This reader's jobs on the server and the server's own (#150), read-only; [display] for a paired TV. */
    suspend fun serverJobs(display: Boolean = false): List<ServerJob> =
        http.get(if (display) "api/v2/display/jobs" else "api/v2/jobs").ok<ServerJobs>().jobs

    suspend fun showcaseCover(path: String): ByteArray? =
        if (path.matches(Regex("showcase/[0-9]{1,2}"))) http.get("api/v2/$path").bytesOrNull() else null

    // Pairing: the TV side.
    suspend fun startPairing(deviceName: String): PairingCode = http.post("api/v2/pairings") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(PairingRequest(deviceName, 2))
    }.ok()

    /** Null while no reader has approved the code yet. */
    suspend fun finishPairing(code: PairingCode): DisplayDevice? {
        val response = http.post("api/v2/pairings/${code.id}/exchange") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(ProofBody(code.proof))
        }
        if (response.status == HttpStatusCode.Conflict) return null
        return response.ok()
    }

    /** Drops a code this TV no longer shows, so a phone that scanned it hears it's gone (#196). */
    suspend fun cancelPairing(code: PairingCode) {
        http.post("api/v2/pairings/${code.id}/cancel") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(ProofBody(code.proof))
        }.ok<Unit>()
    }

    // Pairing: the reader side, from a phone, tablet or the web.
    suspend fun reviewPairing(code: String): PairingCandidate = http.post("api/v2/pairings/review") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(CodeBody(code.uppercase().filter { it.isLetterOrDigit() }))
    }.ok()

    suspend fun approvePairing(candidate: PairingCandidate, code: String) {
        http.post("api/v2/pairings/${candidate.id}/approve") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(CodeBody(code.uppercase().filter { it.isLetterOrDigit() }))
        }.ok<Unit>()
    }

    // The paired display's own API.
    suspend fun display(): DisplayDevice = http.get("api/v2/display").ok()
    suspend fun displayHome(query: String = "", wpm: Int? = null, utcOffset: Int? = null): DisplayHome =
        http.get("api/v2/display/home") {
            if (query.isNotBlank()) parameter("query", query); wpm?.let { parameter("wpm", it) }; utcOffset?.let { parameter("utcOffset", it) }
        }.ok()
    suspend fun displayDetail(bookId: String): DisplayBookDetail = http.get("api/v2/display/books/$bookId/detail").ok()
    /** One writer's or one series' books, as a paired TV sees them. */
    suspend fun displayShelf(
        cursor: String? = null, author: String? = null, series: String? = null, query: String = "", status: String = "all", sort: String = "added",
        shelf: String? = null, wpm: Int? = null,
    ): Shelf = http.get("api/v2/display/books") { shelfParameters(cursor, author, series, query, status, sort, shelf, wpm) }.ok()
    suspend fun displayAuthors(): Authors = http.get("api/v2/display/authors").ok()
    suspend fun displaySeries(): SeriesGroups = http.get("api/v2/display/series").ok()
    suspend fun displaySeriesDetail(id: String): SeriesDetail = http.get("api/v2/display/series/${id.encodeURLParameter()}").ok()
    suspend fun displayAuthorDetail(id: String): AuthorDetail = http.get("api/v2/display/authors/${id.encodeURLParameter()}").ok()
    suspend fun displaySearch(query: String): SearchResults = http.get("api/v2/display/search") { parameter("query", query) }.ok()
    suspend fun displayCover(bookId: String): ByteArray? = http.get("api/v2/display/covers/$bookId").bytesOrNull()
    suspend fun displayAsk(bookId: String, question: String, previous: String? = null, noteId: String? = null,
        choice: String? = null, operationId: String? = null): AskAnswer = http.post("api/v2/display/books/$bookId/ask") {
        mutation(); contentType(ContentType.Application.Json); setBody(AskRequest(question, previous, noteId, choice, operationId))
    }.ok()
    suspend fun displayOpen(bookId: String): DisplayBookOpen = http.post("api/v2/display/books/$bookId/open") { mutation() }.ok()
    suspend fun displaySection(edition: String, href: String): SectionText =
        http.get("api/v2/display/editions/$edition/section") { parameter("href", href) }.ok()
    /**
     * Saves where the TV is. With [expectedRevision], a place another device saved since is kept and comes back
     * unsaved, for the TV to offer; null on a server too old to say.
     */
    suspend fun displaySaveProgress(edition: String, href: String, offset: Int, expectedRevision: Int? = null): DisplaySaveReply? {
        val response = http.put("api/v2/display/editions/$edition/progress") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(DisplaySaveBody(href, offset, expectedRevision))
        }
        return if (response.status == HttpStatusCode.NoContent) { response.ok<Unit>(); null } else response.ok()
    }
    /** The reader's saved place in a book the TV has open; null when there is none. */
    suspend fun displayProgress(edition: String): Checkpoint? {
        val response = http.get("api/v2/display/editions/$edition/progress")
        return if (response.status == HttpStatusCode.NoContent) null else response.ok()
    }
    /*
     * What the reader actually read (F-07). A writer covers one section from where reading began;
     * each batch says how far on the text was read. The server refuses a batch that came faster than
     * anyone reads, so a scrub or a seek never counts. [reach] is how far gap-free reading got.
     */
    private fun ranges(display: Boolean, edition: String) =
        if (display) "api/v2/display/editions/$edition/read-ranges" else "api/v2/editions/$edition/read-ranges"
    suspend fun startReading(edition: String, href: String, offset: Int, baseRevision: Int, display: Boolean = false): ReadingWriter =
        http.post("${ranges(display, edition)}/writer") {
            mutation(); contentType(ContentType.Application.Json); setBody(ReadingWriterBody(href, offset, baseRevision))
        }.ok()
    suspend fun readTo(edition: String, epoch: String, sequence: Int, end: Int, operationId: String, display: Boolean = false): ReadingAck =
        http.post(ranges(display, edition)) {
            mutation(); contentType(ContentType.Application.Json); setBody(ReadingBatchBody(epoch, sequence, end, operationId))
        }.ok()
    suspend fun stopReading(edition: String, epoch: String, display: Boolean = false) {
        http.delete("${ranges(display, edition)}/writer/$epoch") { mutation() }.ok<Unit>()
    }
    suspend fun reach(edition: String, display: Boolean = false): ReadingReach = http.get("${ranges(display, edition)}/reach").ok()
    private fun chapters(display: Boolean, edition: String) =
        if (display) "api/v2/display/editions/$edition/chapters" else "api/v2/editions/$edition/chapters"
    /** The chapters the reader completed in [edition]. */
    suspend fun completedChapters(edition: String, display: Boolean = false): CompletedChapters = http.get(chapters(display, edition)).ok()
    /**
     * Marks [href] completed, read in [mode] ("page", "focus" or "listen"). The server refuses ("chapter_not_read")
     * until the chapter has been read through, so the reader's last batch must be in first.
     */
    suspend fun completeChapter(edition: String, href: String, mode: String, display: Boolean = false): CompletedChapters =
        http.post("${chapters(display, edition)}/complete") {
            mutation(); contentType(ContentType.Application.Json); setBody(ChapterCompleteBody(href, mode))
        }.ok()
    /** Counts everything before the reader's saved place in [bookId] as read, for a reader who read it elsewhere. */
    suspend fun countReadToPlace(bookId: String, display: Boolean = false): ReadingReach =
        http.post(if (display) "api/v2/display/books/$bookId/read-to-place" else "api/v2/books/$bookId/read-to-place") { mutation() }.ok()

    /** The TVs paired with this reader's account. */
    suspend fun devices(): List<DisplayDevice> = http.get("api/v2/devices").ok()

    /** The TV tells the server what it shows, and gets back what the reader's phone asked of it. */
    suspend fun displayNow(input: DisplayNowInput): DisplayNowReply = http.put("api/v2/display/now") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(input)
    }.ok()

    /** What one of the reader's TVs shows now, for the phone's remote. */
    suspend fun remoteNow(deviceId: String): RemoteNow = http.get("api/v2/devices/$deviceId/now").ok()

    /** Asks the TV to "pause", "play", or turn to the "next" or "previous" page. */
    suspend fun remoteCommand(deviceId: String, action: String) {
        http.post("api/v2/devices/$deviceId/commands") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(RemoteCommandInput(action))
        }.ok<Unit>()
    }

    /** Unpairs one of this reader's TVs; it loses access at once. */
    suspend fun removeDevice(id: String) {
        http.delete("api/v2/devices/$id") { mutation() }.ok<Unit>()
    }

    /** The OPDS catalog other reading apps add, with a password from [createReadingApp]. */
    val opdsCatalog: String get() = "$baseUrl/opds/"

    /** The reader's reading-app passwords, active first, each with its latest downloads. */
    suspend fun readingApps(): ReadingAppList = http.get("api/v2/me/reading-apps").ok()

    /** A new password for one reading app; its secret is in the reply only this once. */
    suspend fun createReadingApp(label: String): ReadingAppCreated = http.post("api/v2/me/reading-apps") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(ReadingAppInput(label))
    }.ok()

    /** Revokes a reading-app password: the app's next request is refused. */
    suspend fun revokeReadingApp(id: String) {
        http.delete("api/v2/me/reading-apps/$id") { mutation() }.ok<Unit>()
    }

    /** Plugins the owner approved from a registry, with whether this reader turned each on. */
    suspend fun readerPlugins(): ReaderPlugins = http.get("api/v2/me/plugins").ok()

    /** Turns an approved plugin on or off for this reader, from their next request. */
    suspend fun choosePlugin(id: String, on: Boolean): ReaderPlugin = http.put("api/v2/me/plugins/$id") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(ReaderPluginChange(on))
    }.ok()

    /** The address a reader's own AI agent connects to over MCP, with a token from [createAgentToken]. */
    val mcpEndpoint: String get() = "$baseUrl/mcp"

    /** The reader's AI agent tokens, active first, each with what it did lately. */
    suspend fun agentTokens(): AgentTokenList = http.get("api/v2/me/agents").ok()

    /** A new token for one agent; its secret is in the reply only this once. */
    suspend fun createAgentToken(label: String, allowChanges: Boolean): AgentTokenCreated = http.post("api/v2/me/agents") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(AgentTokenInput(label, allowChanges))
    }.ok()

    /** Lets an agent add notes and bookmarks, or stops it, from its next call. */
    suspend fun allowAgentChanges(id: String, allow: Boolean): AgentToken = http.patch("api/v2/me/agents/$id") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(AgentTokenChange(allow))
    }.ok()

    /** Revokes an agent's token: its next call is refused. */
    suspend fun revokeAgentToken(id: String) {
        http.delete("api/v2/me/agents/$id") { mutation() }.ok<Unit>()
    }

    /** Where a script sends its requests, with `Authorization: Bearer` and one of the reader's API keys (#149). */
    val apiEndpoint: String get() = "$baseUrl/api/v2"

    /** The reader's API keys for scripts, live first, and the libraries a new key can be limited to. */
    suspend fun apiKeys(): ApiKeyList = http.get("api/v2/me/keys").ok()

    /** A new key; its secret is in the reply only this once. */
    suspend fun createApiKey(input: ApiKeyInput): ApiKeyCreated = http.post("api/v2/me/keys") {
        mutation(); contentType(ContentType.Application.Json); setBody(input)
    }.ok()

    suspend fun revokeApiKey(id: String) {
        http.delete("api/v2/me/keys/$id") { mutation() }.ok<Unit>()
    }

    /** The reader's automations (#108), and what this server lets them automate. */
    suspend fun automations(): AutomationList = http.get("api/v2/me/automations").ok()

    /** A new automation. A webhook's signing secret is in the reply only this once. */
    suspend fun createAutomation(input: AutomationInput): AutomationCreated = http.post("api/v2/me/automations") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(input)
    }.ok()

    /** Pauses or resumes an automation, renames it, or changes its events. */
    suspend fun changeAutomation(id: String, change: AutomationChange): Automation = http.patch("api/v2/me/automations/$id") {
        mutation()
        contentType(ContentType.Application.Json)
        setBody(change)
    }.ok()

    /** Deletes an automation and what it still had to send. */
    suspend fun deleteAutomation(id: String) {
        http.delete("api/v2/me/automations/$id") { mutation() }.ok<Unit>()
    }

    /** An automation's latest sends, newest first: the receipt of everything it sent. */
    suspend fun automationDeliveries(id: String): AutomationDeliveries = http.get("api/v2/me/automations/$id/deliveries").ok()

    /** Checks the automation can reach where it sends, without sending the reader's data. */
    suspend fun testAutomation(id: String): AutomationTestResult = http.post("api/v2/me/automations/$id/test") { mutation() }.ok()

    /** Tries the automation's failed sends again, in order. */
    suspend fun retryAutomation(id: String): Automation = http.post("api/v2/me/automations/$id/retry") { mutation() }.ok()

    suspend fun unpair() {
        http.delete("api/v2/display") { mutation() }
    }

    // Settings kept on the server. A paired TV passes display = true and acts for its reader.
    private fun me(display: Boolean) = if (display) "api/v2/display/me" else "api/v2/me"
    suspend fun preferences(display: Boolean = false): Map<String, String> = http.get("${me(display)}/preferences").ok<ReaderPreferences>().values
    suspend fun changePreferences(values: Map<String, String>, display: Boolean = false): Map<String, String> =
        http.put("${me(display)}/preferences") { mutation(); contentType(ContentType.Application.Json); setBody(ReaderPreferences(values)) }
            .ok<ReaderPreferences>().values
    suspend fun readerData(display: Boolean = false): ReaderData = http.get("${me(display)}/data").ok()
    suspend fun aiLog(display: Boolean = false): AiReadLog = http.get("${me(display)}/ai-log").ok()
    /** The reader's own reading statistics, with days in [zone] (an IANA name such as `Europe/Paris`). A TV reads them too. */
    suspend fun readingStats(zone: String, display: Boolean = false): wordperch.reader.ReadingStats =
        http.get("${me(display)}/stats") { parameter("zone", zone) }.ok()
    /** Sets or clears the reader's goals; fails with `reading_goals_changed` if another device changed them first. */
    suspend fun setReadingGoals(change: wordperch.reader.GoalsChange): wordperch.reader.ReadingGoals =
        http.put("${me(false)}/stats/goals") { mutation(); contentType(ContentType.Application.Json); setBody(change) }.ok()
    /** Moves, removes or adds one finish date; returns that book's finishes, oldest first. */
    suspend fun changeFinish(change: wordperch.reader.FinishChange): List<Long> =
        http.post("${me(false)}/stats/finishes") { mutation(); contentType(ContentType.Application.Json); setBody(change) }
            .ok<wordperch.reader.FinishDates>().finishes
    /** The fonts the reader added for their own reading (#144); a paired TV reads them too. */
    // Collections and smart shelves (#135). A TV reads them; only the reader's own devices change them.
    /** The reader's shelves and the household's shared collections; with [book], each collection says whether it holds it. */
    suspend fun shelves(display: Boolean = false, book: String? = null): wordperch.reader.ReaderShelves =
        http.get("${me(display)}/shelves") { book?.let { parameter("book", it) } }.ok()
    suspend fun shelfInfo(id: String, display: Boolean = false): wordperch.reader.ReaderShelf = http.get("${me(display)}/shelves/$id").ok()
    suspend fun createShelf(input: wordperch.reader.ShelfInput): wordperch.reader.ReaderShelf =
        http.post("${me(false)}/shelves") { mutation(); contentType(ContentType.Application.Json); setBody(input) }.ok()
    suspend fun updateShelf(id: String, input: wordperch.reader.ShelfInput): wordperch.reader.ReaderShelf =
        http.put("${me(false)}/shelves/$id") { mutation(); contentType(ContentType.Application.Json); setBody(input) }.ok()
    suspend fun removeShelf(id: String) { http.delete("${me(false)}/shelves/$id") { mutation() }.ok<Unit>() }
    suspend fun orderShelves(ids: List<String>) {
        http.put("${me(false)}/shelves/order") { mutation(); contentType(ContentType.Application.Json); setBody(wordperch.reader.ShelfOrder(ids)) }.ok<Unit>()
    }
    suspend fun changeShelfBooks(id: String, add: List<String> = emptyList(), remove: List<String> = emptyList()): wordperch.reader.ReaderShelf =
        http.post("${me(false)}/shelves/$id/books") { mutation(); contentType(ContentType.Application.Json); setBody(wordperch.reader.ShelfBooksChange(add, remove)) }.ok()
    suspend fun orderShelfBooks(id: String, books: List<String>) {
        http.put("${me(false)}/shelves/$id/books/order") { mutation(); contentType(ContentType.Application.Json); setBody(wordperch.reader.ShelfOrder(books)) }.ok<Unit>()
    }
    /** How many books [rules] would hold, at the reader's [wpm]. */
    suspend fun previewShelf(rules: wordperch.reader.ShelfRules, wpm: Int? = null): wordperch.reader.ShelfPreview =
        http.post("${me(false)}/shelves/preview") { mutation(); wpm?.let { parameter("wpm", it) }; contentType(ContentType.Application.Json); setBody(rules) }.ok()
    suspend fun fonts(display: Boolean = false): wordperch.reader.ReaderFonts = http.get("${me(display)}/fonts").ok()
    /** One of the reader's fonts as plain OpenType, or null once it's gone. */
    suspend fun fontFile(id: String, display: Boolean = false): ByteArray? = http.get("${me(display)}/fonts/$id").bytesOrNull()
    /** Adds a TTF, OTF, WOFF or WOFF2 file; the server checks it first and refuses a damaged or oversized one. */
    suspend fun addFont(fileName: String, file: ByteArray): wordperch.reader.ReaderFont = http.post("${me(false)}/fonts") {
        mutation(); parameter("name", fileName); contentType(ContentType.Application.OctetStream); setBody(file)
    }.ok()
    /** Renames the typeface the font [id] belongs to. */
    suspend fun renameFont(id: String, family: String): wordperch.reader.ReaderFonts =
        http.put("${me(false)}/fonts/$id") { mutation(); contentType(ContentType.Application.Json); setBody(wordperch.reader.FontRename(family)) }.ok()
    suspend fun removeFont(id: String) { http.delete("${me(false)}/fonts/$id") { mutation() }.ok<Unit>() }
    suspend fun bookMarks(bookId: String, display: Boolean = false): BookMarks = http.get("${me(display)}/books/$bookId/marks").ok()
    suspend fun markBook(bookId: String, finished: Boolean? = null, hidden: Boolean? = null, next: Boolean? = null, display: Boolean = false, rating: String? = null): BookMarks =
        http.put("${me(display)}/books/$bookId/marks") { mutation(); contentType(ContentType.Application.Json); setBody(BookMarksChange(finished, hidden, next, rating)) }.ok()
    suspend fun startOver(bookId: String, display: Boolean = false) { http.post("${me(display)}/books/$bookId/start-over") { mutation() }.ok<Unit>() }
    /** The reader's Kavita reading lists; with [bookId], each says whether it holds that book. */
    suspend fun readingLists(bookId: String? = null, display: Boolean = false): List<ReadingListSummary> =
        http.get("${me(display)}/lists") { bookId?.let { parameter("book", it) } }.ok<ReadingLists>().lists
    suspend fun readingList(id: String, display: Boolean = false): ReadingListDetail = http.get("${me(display)}/lists/${id.encodeURLParameter()}").ok()
    /** Adds a book to a list, or to a new list called [title]. */
    suspend fun addToList(bookId: String, listId: String? = null, title: String? = null): List<ReadingListSummary> =
        http.post("${me(false)}/books/$bookId/lists") { mutation(); contentType(ContentType.Application.Json); setBody(ReadingListAdd(listId, title)) }
            .ok<ReadingLists>().lists
    suspend fun removeFromList(bookId: String, listId: String): List<ReadingListSummary> =
        http.delete("${me(false)}/books/$bookId/lists/${listId.encodeURLParameter()}") { mutation() }.ok<ReadingLists>().lists
    /** Puts Up next in this order, first first. */
    suspend fun reorderUpNext(books: List<String>, display: Boolean = false) {
        http.put("${me(display)}/up-next") { mutation(); contentType(ContentType.Application.Json); setBody(UpNextOrder(books)) }.ok<Unit>()
    }
    suspend fun inbox(display: Boolean = false): Inbox = http.get("${me(display)}/inbox").ok()
    suspend fun inboxSeen(display: Boolean = false) { http.post("${me(display)}/inbox/seen") { mutation() }.ok<Unit>() }
    /** The server's Web Push key, and whether the owner turned on the relay for iPhone and iPad. */
    suspend fun pushConfig(): PushConfig = http.get("api/v2/me/push/config").ok()
    /** Asks the server to tell this device about Inbox news while WordPerch is closed. */
    suspend fun pushRegister(device: String, input: PushDeviceInput) {
        http.put("api/v2/me/push/$device") { mutation(); contentType(ContentType.Application.Json); setBody(input) }.ok<Unit>()
    }
    suspend fun pushRemove(device: String) { http.delete("api/v2/me/push/$device") { mutation() }.ok<Unit>() }
    /** Sends this device one alert now; false when its push service didn't take it. */
    suspend fun pushTest(device: String): Boolean = http.post("api/v2/me/push/$device/test") { mutation() }.ok<PushTestResult>().sent
    suspend fun sendFeedback(input: FeedbackInput, display: Boolean = false): FeedbackItem =
        http.post("${me(display)}/feedback") { mutation(); contentType(ContentType.Application.Json); setBody(input) }.ok()
    /** A ZIP of everything the server keeps for the reader. */
    suspend fun exportData(): ByteArray? = http.get("api/v2/me/export").bytesOrNull()
    /** A link the system browser can download the export from, once, in the next five minutes. */
    suspend fun exportLink(options: ExportOptions? = null): String = "$baseUrl/" + http.post("api/v2/me/export-link") {
        mutation(); if (options != null) { contentType(ContentType.Application.Json); setBody(options) }
    }.ok<ExportLink>().path
    /** Puts back a `wordperch.json`, or the export ZIP that holds it, from any WordPerch server. */
    suspend fun importArchive(file: ByteArray): ImportReport = http.post("api/v2/me/import") {
        mutation(); contentType(ContentType.Application.OctetStream); setBody(file)
    }.ok()
    suspend fun forgetBook(id: String) { http.delete("api/v2/me/books/$id") { mutation() }.ok<Unit>() }
    suspend fun clearAskHistory() { http.delete("api/v2/me/ask-history") { mutation() }.ok<Unit>() }

    /** The reader's secrets on their server, without values; on a paired TV, the reader's, to look at only. */
    suspend fun credentials(display: Boolean = false): CredentialList = http.get("${me(display)}/credentials").ok()
    /** Links a secret in a slot, or replaces the one there. The server never sends it back. */
    suspend fun linkCredential(kind: String, provider: String, secret: String, label: String? = null): CredentialStatus =
        http.put("api/v2/me/credentials/$kind/$provider") {
            mutation(); contentType(ContentType.Application.Json); setBody(CredentialInput(secret, label))
        }.ok()
    suspend fun removeCredential(handle: String) { http.delete("api/v2/me/credentials/$handle") { mutation() }.ok<Unit>() }

    private fun libraryKey(id: String) = id.also { require(it.matches(Regex("[a-z0-9]{1,16}"))) }
    /** The other libraries where readers link their own accounts, and whether this reader has (#186). */
    suspend fun libraryAccounts(): List<LibraryAccount> = http.get("api/v2/me/libraries").ok<LibraryAccounts>().libraries
    /** Links the reader's account on library [id] once that library accepts [secret]; its books then show for them alone. */
    suspend fun linkLibraryAccount(id: String, secret: String): List<LibraryAccount> =
        http.put("api/v2/me/libraries/${libraryKey(id)}") {
            mutation(); contentType(ContentType.Application.Json); setBody(CredentialInput(secret))
        }.ok<LibraryAccounts>().libraries
    /** Unlinks it. Its books leave the reader's shelves; their places and notes in them stay. */
    suspend fun unlinkLibraryAccount(id: String): List<LibraryAccount> =
        http.delete("api/v2/me/libraries/${libraryKey(id)}") { mutation() }.ok<LibraryAccounts>().libraries

    private fun aiProvider(id: String) = id.also { require(it.matches(Regex("[a-z0-9-]{1,40}"))) }
    /** What allowing [provider] on the reader's own key means, and the consent they gave, if any (#17). */
    suspend fun consentTerms(provider: String): ConsentTerms = http.get("api/v2/me/ai/${aiProvider(provider)}/consent").ok()
    /** Allows [provider] once, or changes its spend bounds. Sends nothing to the provider. */
    suspend fun allowProvider(provider: String, change: ConsentChange): SpendConsent =
        http.put("api/v2/me/ai/${aiProvider(provider)}/consent") {
            mutation(); contentType(ContentType.Application.Json); setBody(change)
        }.ok()
    /** Withdraws the consent: nothing more is sent through [provider] until the reader allows it again. */
    suspend fun withdrawProvider(provider: String) { http.delete("api/v2/me/ai/${aiProvider(provider)}/consent") { mutation() }.ok<Unit>() }
    suspend fun deleteProfile() { http.delete("api/v2/me") { mutation() }.ok<Unit>() }

    suspend fun pluginViews(slot: String, bookId: String? = null, href: String? = null): List<PluginViewOut> =
        http.get("api/v2/plugin-views") {
            parameter("slot", slot)
            bookId?.let { parameter("book", it) }
            href?.let { parameter("href", it) }
        }.ok<PluginViews>().views

    /**
     * Runs one of a plugin view's declared actions on the server (#107) and returns the view as it is now, or null when
     * the plugin shows nothing after it.
     */
    suspend fun actOnPluginView(view: PluginViewOut, slot: String, action: String, on: Boolean? = null, value: String? = null,
                                bookId: String? = null, href: String? = null): PluginViewOut? {
        val response = http.post("api/v2/plugin-views/${view.plugin}/${view.view}/actions") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(PluginViewActionInput(slot, action, on, value, bookId, href))
        }
        return if (response.status == HttpStatusCode.NoContent) null else response.ok<PluginViewOut>()
    }

    suspend fun suggestions(bookId: String): List<Suggestion> = http.get("api/v2/books/$bookId/suggestions").ok<Suggestions>().suggestions

    suspend fun callPlugin(plugin: String, endpoint: String, body: kotlinx.serialization.json.JsonElement?) {
        http.post("api/v2/plugins/$plugin/api/$endpoint") {
            mutation()
            contentType(ContentType.Application.Json)
            setBody(body ?: kotlinx.serialization.json.JsonObject(emptyMap()))
        }.ok<Unit>()
    }

    private fun io.ktor.client.request.HttpRequestBuilder.mutation() = header(HttpHeaders.Origin, origin)

    private suspend inline fun <reified T> HttpResponse.ok(): T {
        if (!status.isSuccess()) {
            val code = runCatching { body<Failure>().code }.getOrDefault("http_${status.value}")
            throw ApiException(status.value, code)
        }
        @Suppress("UNCHECKED_CAST")
        return if (T::class == Unit::class) Unit as T else body()
    }

    private suspend fun HttpResponse.bytesOrNull(): ByteArray? =
        if (status.isSuccess()) body<ByteArray>() else if (status == HttpStatusCode.NotFound) null else ok<ByteArray>()

    private fun portSuffix(url: URLBuilder): String {
        val default = if (url.protocol.name == "https") 443 else 80
        return if (url.port == default || url.port == 0) "" else ":${url.port}"
    }

    private fun operationId(): String = buildString { repeat(24) { append("abcdefghijklmnopqrstuvwxyz0123456789"[Random.nextInt(36)]) } }

    @kotlinx.serialization.Serializable private data class ReadingWriterBody(val href: String, val offset: Int, val baseRevision: Int)
    @kotlinx.serialization.Serializable private data class ReadingBatchBody(val epoch: String, val sequence: Int, val end: Int, val operationId: String)
    @kotlinx.serialization.Serializable private data class ChapterCompleteBody(val href: String, val mode: String)

    @kotlinx.serialization.Serializable private data class SignInBody(
        val key: String, val invitation: String? = null, val username: String? = null, val password: String? = null,
    )
    @kotlinx.serialization.Serializable private data class DisplaySaveBody(val href: String, val offset: Int, val expectedRevision: Int? = null)
    @kotlinx.serialization.Serializable private data class CheckpointBody(val href: String, val offset: Int, val device: String? = null)
    @kotlinx.serialization.Serializable private data class PairingRequest(val name: String, val apiMajor: Int)
    @kotlinx.serialization.Serializable private data class ProofBody(val proof: String)
    @kotlinx.serialization.Serializable private data class CodeBody(val code: String)
    @kotlinx.serialization.Serializable private data class StaleBody(val code: String, val current: Checkpoint? = null)
}

sealed interface SaveResult {
    data class Saved(val checkpoint: Checkpoint) : SaveResult
    data class Moved(val current: Checkpoint?) : SaveResult
}


private fun io.ktor.client.request.HttpRequestBuilder.shelfParameters(
    cursor: String?, author: String?, series: String?, query: String, status: String, sort: String, shelf: String? = null, wpm: Int? = null,
) {
    cursor?.let { parameter("cursor", it) }
    shelf?.let { parameter("shelf", it) }
    wpm?.let { parameter("wpm", it) }
    author?.let { parameter("author", it) }
    series?.let { parameter("series", it) }
    if (query.isNotBlank()) parameter("query", query)
    if (status != "all") parameter("status", status)
    if (sort != "added") parameter("sort", sort)
}
