package wordperch.client

import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.plugins.HttpTimeout
import io.ktor.client.plugins.contentnegotiation.ContentNegotiation
import io.ktor.client.plugins.cookies.AcceptAllCookiesStorage
import io.ktor.client.plugins.cookies.CookiesStorage
import io.ktor.client.plugins.cookies.HttpCookies
import io.ktor.client.plugins.defaultRequest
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

/** A failure the server explained, with its machine-readable code. */
class ApiException(val status: Int, val code: String) : Exception("$status $code")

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
    private val json = Json { ignoreUnknownKeys = true; classDiscriminator = "type" }

    val http: HttpClient = (engine ?: HttpClient()).config {
        install(ContentNegotiation) { json(this@WordPerchClient.json) }
        install(HttpCookies) { storage = cookies }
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
    suspend fun shelf(
        cursor: String? = null, author: Int? = null, series: Int? = null, query: String = "", status: String = "all", sort: String = "added",
    ): Shelf = http.get("api/v2/books") { shelfParameters(cursor, author, series, query, status, sort) }.ok()
    suspend fun authors(): Authors = http.get("api/v2/authors").ok()
    suspend fun series(): SeriesGroups = http.get("api/v2/series").ok()
    suspend fun seriesDetail(id: Int): SeriesDetail = http.get("api/v2/series/$id").ok()
    suspend fun authorDetail(id: Int): AuthorDetail = http.get("api/v2/authors/$id").ok()
    suspend fun search(query: String): SearchResults = http.get("api/v2/search") { parameter("query", query) }.ok()
    suspend fun book(id: String): ShelfBook = http.get("api/v2/books/$id").ok()
    /** The reader's highlights and notes in a book, in reading order. */
    suspend fun notes(bookId: String): ReaderNotes = http.get("api/v2/books/$bookId/notes").ok()
    /** Saves a note; a TV saves it for the reader it acts for. Sending the same [ReaderNoteInput.id] again returns the same note. */
    suspend fun addNote(bookId: String, input: ReaderNoteInput, display: Boolean = false): ReaderNote =
        http.post("api/v2/${if (display) "display/" else ""}books/$bookId/notes") {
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
    suspend fun changeNote(id: String, body: String, expectedRevision: Int? = null): ReaderNote = http.patch("api/v2/notes/$id") {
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
    suspend fun deleteNote(id: String) { http.delete("api/v2/notes/$id") { mutation() }.ok<Unit>() }
    /** The reader's bookmarks in a book, in reading order; a TV reads them for the reader it acts for. */
    suspend fun bookmarks(bookId: String, display: Boolean = false): List<ReaderBookmark> =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/bookmarks").ok<ReaderBookmarks>().bookmarks
    suspend fun addBookmark(bookId: String, input: ReaderBookmarkInput, display: Boolean = false): ReaderBookmark =
        http.post("api/v2/${if (display) "display/" else ""}books/$bookId/bookmarks") {
            mutation(); contentType(ContentType.Application.Json); setBody(input)
        }.ok()
    suspend fun deleteBookmark(id: String, display: Boolean = false) {
        http.delete("api/v2/${if (display) "display/" else ""}bookmarks/$id") { mutation() }.ok<Unit>()
    }
    fun coverUrl(id: String): String = "$baseUrl/api/v2/books/$id/cover"

    /** The signed-in reader's home; a paired display uses [displayHome]. */
    suspend fun home(query: String = ""): DisplayHome =
        http.get("api/v2/home") { if (query.isNotBlank()) parameter("query", query) }.ok()
    suspend fun bookDetail(id: String): DisplayBookDetail = http.get("api/v2/books/$id/detail").ok()

    suspend fun ask(bookId: String, question: String, previous: String? = null): AskAnswer = http.post("api/v2/books/$bookId/ask") {
        mutation(); contentType(ContentType.Application.Json); setBody(AskRequest(question, previous))
    }.ok()
    /** X-Ray for this page ([href] from [from] to [to]), this chapter ([href]) or the book so far; a TV reads it for its reader. */
    suspend fun xray(bookId: String, scope: String, href: String? = null, from: Int? = null, to: Int? = null, display: Boolean = false): XrayIndex =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/xray") {
            parameter("scope", scope); href?.let { parameter("href", it) }; from?.let { parameter("from", it) }; to?.let { parameter("to", it) }
        }.ok()
    /** One person or place in X-Ray; [describe] asks the server's AI who they are so far, which takes longer. */
    suspend fun xrayPerson(bookId: String, name: String, describe: Boolean = false, display: Boolean = false): XrayPerson =
        http.get("api/v2/${if (display) "display/" else ""}books/$bookId/xray/person") {
            parameter("name", name); if (describe) parameter("describe", "true")
        }.ok()
    /** Defines a word picked in a book, translates it when [translateTo] is set, and finds it in what's been read. */
    suspend fun lookUpWord(bookId: String, word: String, sentence: String?, translateTo: String? = null, define: Boolean = true): WordLookup =
        http.post("api/v2/books/$bookId/word") {
            mutation(); contentType(ContentType.Application.Json); setBody(WordRequest(word, sentence, translateTo, define))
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
            header("Idempotency-Key", operationId())
            header("WordPerch-Reader", readerId)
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
    suspend fun displayHome(query: String = ""): DisplayHome =
        http.get("api/v2/display/home") { if (query.isNotBlank()) parameter("query", query) }.ok()
    suspend fun displayDetail(bookId: String): DisplayBookDetail = http.get("api/v2/display/books/$bookId/detail").ok()
    /** One writer's or one series' books, as a paired TV sees them. */
    suspend fun displayShelf(
        cursor: String? = null, author: Int? = null, series: Int? = null, query: String = "", status: String = "all", sort: String = "added",
    ): Shelf = http.get("api/v2/display/books") { shelfParameters(cursor, author, series, query, status, sort) }.ok()
    suspend fun displayAuthors(): Authors = http.get("api/v2/display/authors").ok()
    suspend fun displaySeries(): SeriesGroups = http.get("api/v2/display/series").ok()
    suspend fun displaySeriesDetail(id: Int): SeriesDetail = http.get("api/v2/display/series/$id").ok()
    suspend fun displayAuthorDetail(id: Int): AuthorDetail = http.get("api/v2/display/authors/$id").ok()
    suspend fun displaySearch(query: String): SearchResults = http.get("api/v2/display/search") { parameter("query", query) }.ok()
    suspend fun displayCover(bookId: String): ByteArray? = http.get("api/v2/display/covers/$bookId").bytesOrNull()
    suspend fun displayAsk(bookId: String, question: String, previous: String? = null): AskAnswer = http.post("api/v2/display/books/$bookId/ask") {
        mutation(); contentType(ContentType.Application.Json); setBody(AskRequest(question, previous))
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
    suspend fun bookMarks(bookId: String, display: Boolean = false): BookMarks = http.get("${me(display)}/books/$bookId/marks").ok()
    suspend fun markBook(bookId: String, finished: Boolean? = null, hidden: Boolean? = null, next: Boolean? = null, display: Boolean = false, rating: String? = null): BookMarks =
        http.put("${me(display)}/books/$bookId/marks") { mutation(); contentType(ContentType.Application.Json); setBody(BookMarksChange(finished, hidden, next, rating)) }.ok()
    suspend fun startOver(bookId: String, display: Boolean = false) { http.post("${me(display)}/books/$bookId/start-over") { mutation() }.ok<Unit>() }
    /** The reader's Kavita reading lists; with [bookId], each says whether it holds that book. */
    suspend fun readingLists(bookId: String? = null, display: Boolean = false): List<ReadingListSummary> =
        http.get("${me(display)}/lists") { bookId?.let { parameter("book", it) } }.ok<ReadingLists>().lists
    suspend fun readingList(id: Int, display: Boolean = false): ReadingListDetail = http.get("${me(display)}/lists/$id").ok()
    /** Adds a book to a list, or to a new list called [title]. */
    suspend fun addToList(bookId: String, listId: Int? = null, title: String? = null): List<ReadingListSummary> =
        http.post("${me(false)}/books/$bookId/lists") { mutation(); contentType(ContentType.Application.Json); setBody(ReadingListAdd(listId, title)) }
            .ok<ReadingLists>().lists
    suspend fun removeFromList(bookId: String, listId: Int): List<ReadingListSummary> =
        http.delete("${me(false)}/books/$bookId/lists/$listId") { mutation() }.ok<ReadingLists>().lists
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
    suspend fun deleteProfile() { http.delete("api/v2/me") { mutation() }.ok<Unit>() }

    suspend fun pluginViews(slot: String, bookId: String? = null): List<PluginViewOut> =
        http.get("api/v2/plugin-views") {
            parameter("slot", slot)
            bookId?.let { parameter("book", it) }
        }.ok<PluginViews>().views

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
    cursor: String?, author: Int?, series: Int?, query: String, status: String, sort: String,
) {
    cursor?.let { parameter("cursor", it) }
    author?.let { parameter("author", it) }
    series?.let { parameter("series", it) }
    if (query.isNotBlank()) parameter("query", query)
    if (status != "all") parameter("status", status)
    if (sort != "added") parameter("sort", sort)
}
