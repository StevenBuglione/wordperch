package wordperch.ui.screens

import io.ktor.http.decodeURLPart
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.launch
import wordperch.client.ApiException
import wordperch.client.DisplayDevice
import wordperch.client.KeyValueStore
import wordperch.client.PairingCode
import wordperch.client.ReaderPermissions
import wordperch.client.ReaderProfile
import wordperch.client.StoredCookies
import wordperch.client.WordPerchClient
import wordperch.client.capabilities
import wordperch.client.identity
import wordperch.study.providers.AccountAction
import wordperch.study.providers.Notice
import wordperch.study.providers.PersonalAccounts
import wordperch.study.providers.Provider
import wordperch.ui.kit.WpAccess
import wordperch.ui.screens.library.CoverPositions
import wordperch.ui.screens.library.LibraryOrigin
import wordperch.ui.screens.library.TvStudyOrigin
import wordperch.ui.screens.notebook.NoteQueue
import wordperch.ui.screens.notebook.NotebookShortcut
import wordperch.ui.screens.notebook.noteOwner
import wordperch.ui.screens.notebook.noteSender
import wordperch.ui.screens.settings.Personalization
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.screens.setup.needsWelcome
import wordperch.ui.screens.study.CardQueue
import wordperch.ui.screens.study.StudyReturn
import wordperch.ui.screens.tv.TvNow
import wordperch.ui.tokens.Device
import wordperch.ui.tokens.Mode
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_explain_passage
import wordperch.ui.screens.resources.app_explain_passage_quote
import wordperch.ui.screens.resources.app_back
import wordperch.ui.screens.resources.app_card_changed_elsewhere
import wordperch.ui.screens.resources.app_connect_enter_address
import wordperch.ui.screens.resources.app_connect_not_wordperch
import wordperch.ui.screens.resources.app_connect_unreachable
import wordperch.ui.screens.resources.app_intelligence_off
import wordperch.ui.screens.resources.app_note_changed_elsewhere
import wordperch.ui.screens.resources.app_notes_refused
import wordperch.ui.screens.resources.app_reviews_waiting_storage
import wordperch.ui.screens.resources.app_row_also
import wordperch.ui.screens.resources.app_row_authors
import wordperch.ui.screens.resources.app_row_because
import wordperch.ui.screens.resources.app_row_borrowed
import wordperch.ui.screens.resources.app_row_catchup
import wordperch.ui.screens.resources.app_row_recent
import wordperch.ui.screens.resources.app_row_season
import wordperch.ui.screens.resources.app_row_series
import wordperch.ui.screens.resources.app_row_shelf
import wordperch.ui.screens.resources.app_row_short
import wordperch.ui.screens.resources.app_row_upnext
import wordperch.ui.screens.resources.app_save_needs_server
import wordperch.ui.screens.resources.app_settings
import wordperch.ui.screens.resources.app_start_over_failed
import wordperch.ui.screens.resources.app_tab_authors
import wordperch.ui.screens.resources.app_tab_home
import wordperch.ui.screens.resources.app_tab_inbox
import wordperch.ui.screens.resources.app_tab_library
import wordperch.ui.screens.resources.app_tab_notes
import wordperch.ui.screens.resources.app_tab_search
import wordperch.ui.screens.resources.app_tab_series
import wordperch.ui.screens.resources.app_tab_top
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.plural
import wordperch.ui.screens.resources.app_back_notebook

enum class Shared { SHARED, COPIED, NONE }

/** One of Home's rows below the book being read, and whether this device shows it. */
data class HomeRow(val id: String, val shown: Boolean = true) {
    val label: String get() = labels[id]?.let { tr(it) } ?: id
    companion object {
        const val KEY = "home.rows"
        /** Each row's id and its name, in the order Home shows them by default. */
        val labels = linkedMapOf(
            // Borrowed books (#100) come before Recently added: a loan has a due date.
            "catchup" to Res.string.app_row_catchup, "also" to Res.string.app_row_also, "upnext" to Res.string.app_row_upnext,
            "borrowed" to Res.string.app_row_borrowed, "recent" to Res.string.app_row_recent,
            // Curated from the reader's own library (#99); each shows only when the server has three books for it.
            "series" to Res.string.app_row_series, "authors" to Res.string.app_row_authors, "short" to Res.string.app_row_short,
            "shelf" to Res.string.app_row_shelf, "because" to Res.string.app_row_because,
            // The household edition's themed rows: holidays, seasons and the owner's dates, together.
            "season" to Res.string.app_row_season,
        )
        /** "upnext,-also,catchup": the saved order, hidden rows marked; rows added in later versions join at the end. */
        fun read(saved: String?): List<HomeRow> {
            val kept = saved.orEmpty().split(',').map { it.trim() }.filter { it.removePrefix("-") in labels }
                .map { HomeRow(it.removePrefix("-"), !it.startsWith("-")) }.distinctBy { it.id }
            return kept + labels.keys.filter { id -> kept.none { it.id == id } }.map { HomeRow(it) }
        }
        fun write(rows: List<HomeRow>) = rows.joinToString(",") { (if (it.shown) "" else "-") + it.id }
    }
}

/** What a platform gives the shared app. */
interface Platform {
    val device: Device
    /** The device's time zone as an IANA name, such as `Europe/Paris`, so reading days are the reader's own. */
    val timeZone: String get() = "UTC" // i18n-ignore: time zone id
    /** One of the reader's own font files (#144) as a face Compose can draw with, or null where that can't be done. */
    fun font(id: String, data: ByteArray, weight: Int, italic: Boolean): androidx.compose.ui.text.font.Font? = null
    /** Whether text here can break words with hyphens at line ends. */
    val hyphenation: Boolean get() = false
    val store: KeyValueStore
    val systemReduceMotion: Boolean get() = false
    fun watchMotion(changed: () -> Unit): () -> Unit = {}
    /** How this device names itself to the server, for example "Living room TV". */
    val deviceName: String
    /** Personal sign-in is supplied by the device. There is no server fallback. */
    fun accounts(server: String, reader: String): PersonalAccounts? = null
    /** Drafts suggestions for notes selected in Notes. Null uses WordPerch's own, on the device, with no model. */
    val noteProposer: wordperch.ui.screens.notebook.NoteProposer? get() = null
    val canExport: Boolean get() = true
    fun openUrl(url: String)
    /**
     * Opens an AI provider's own sign-in page, such as `claude.ai/oauth/authorize` (#155), in the platform's sign-in
     * browser: ASWebAuthenticationSession on an iPhone or iPad, a Custom Tab on Android and a new tab on the web. The
     * reader copies the provider's code there and comes back to paste it; nothing is read from the page.
     */
    fun openSignIn(url: String) = openUrl(url)
    /**
     * Whether this app can sign in with the owner's identity provider: the sign-in has to run in the same browser
     * that keeps the session, so only the web reader offers it for now.
     */
    val canBrowserSignIn: Boolean get() = false
    /** Leaves the app for [url] in this same window, for a sign-in that comes back to the reader app. */
    fun navigate(url: String) = openUrl(url)
    /** Hands words to the system's share sheet: SHARED, COPIED where only the clipboard is there, or NONE (a TV). */
    fun share(text: String): Shared = Shared.NONE
    /** Whether [shareImage] can hand a picture to the system's share sheet here. */
    val canShareImages: Boolean get() = false
    /** A drawn picture as PNG bytes, or null where this device can't encode one. */
    fun encodePng(image: androidx.compose.ui.graphics.ImageBitmap): ByteArray? = null
    /** Hands a PNG to the system's share sheet, with [text] for apps that take words; a browser may download it instead. */
    fun shareImage(png: ByteArray, text: String): Shared = Shared.NONE
    /** Whether [pickFile] can ask the reader for a file. */
    val canPickFiles: Boolean get() = false
    /** Asks the reader for a file of the kinds [accept] lists (".json,.zip"); null when they cancel. */
    suspend fun pickFile(accept: String): ByteArray? = null
    /** Whether a screen reader (TalkBack, VoiceOver) is speaking the screen now; Focus then reads a sentence at a time. */
    val screenReaderOn: Boolean get() = false
    /** Whether the reader can set this screen's brightness while a book is open (touch devices, F-07). */
    val canSetBrightness: Boolean get() = false
    /** The screen's brightness while reading, 0.05 to 1; null gives it back to the device. */
    fun screenBrightness(level: Float?) {}
    /** Keeps the screen from dimming or sleeping while [on], for reading that runs without a touch or key press. */
    fun keepScreenOn(on: Boolean) {}
    fun systemBarContrast(lightBackground: Boolean) {}
    /** Whether the reader can hold the screen upright while reading (phones, F-07). */
    val canLockPortrait: Boolean get() = false
    fun lockPortrait(on: Boolean) {}
    /**
     * Whether the app runs its own back swipe from the leading edge here ([BackSwipe]): an iPhone and iPad, whose
     * system gives a full-screen app none. Android's predictive back gesture and a browser's own swipe and history
     * go back instead, so they leave this off.
     */
    val swipesBack: Boolean get() = false
    /** Whether [listen] can hear the reader on this device. */
    val canListen: Boolean get() = false
    /** Asks the system to hear a few words, for a search; null when the reader says nothing or cancels. */
    suspend fun listen(): String? = null
    /** The device's own voice, for Listen; null where the device has none. */
    val speaker: Speaker? get() = null
    /**
     * A conversation service for the reader's Talk action, separate from Listen's [speaker]. Shipping
     * platforms return null; the catalog supplies a simulated transport. A live one stays opt-in.
     */
    fun voice(scope: kotlinx.coroutines.CoroutineScope): wordperch.ui.screens.voice.VoiceTransport? = null
    /**
     * The microphone and speaker for the server's live voice (#170), where this device has them. Talk through the
     * server appears only for a reader the server allows, and never on a TV.
     */
    fun voiceAudio(): wordperch.ui.screens.voice.VoiceAudio? = null
    /** Reports when the app is shown (true) or sent to the background (false); returns a way to stop. */
    fun watchVisibility(changed: (Boolean) -> Unit): () -> Unit = {}
    /** Whether this app offers first-run setup and the server's admin: only in a browser. */
    val canAdminister: Boolean get() = false
    /** Where this device keeps saved books. */
    val files: FileStore get() = StoreFiles(store)
    /** Whether this device can show its own alerts. A TV can't: nothing interrupts what's on the screen. */
    val canAlert: Boolean get() = false
    /** Asks the system to let WordPerch show alerts; true when it may. */
    suspend fun allowAlerts(): Boolean = false
    /** Shows one alert, raised by the app from news in the reader's Inbox. */
    fun alert(id: String, title: String, body: String) {}
    /** Minutes this device's clock is ahead of UTC, for quiet hours. */
    fun utcOffsetMinutes(): Int = 0
    /** The device's time zone by its IANA name, for work the server schedules in local time. */
    fun zoneId(): String = "UTC" // i18n-ignore: time zone id
    /** Whether this device can schedule its own alerts for later, for the reading reminder. */
    val remindsLocally: Boolean get() = false
    /** How late this system may deliver a scheduled reminder, in seconds. */
    val reminderSlackSeconds: Long get() = 0
    /** Replaces this device's scheduled reading reminders with one at each of [at] (epoch seconds); none clears them. */
    fun scheduleReminders(at: List<Long>, title: String, body: String) {}
    /** How news reaches this device while WordPerch is closed; null where nothing can push to it. */
    val push: PushChannel? get() = null
    /** Whether the system runs [DeviceAlerts.checkInBackground] now and then while WordPerch is closed. */
    val checksInBackground: Boolean get() = false
    /** Starts or stops those background checks; on while some kind of alert is on and nothing pushes to this device. */
    fun backgroundChecks(on: Boolean) {}
    /** Builds a client for a server; tests pass a mock engine here. */
    fun client(server: String, cookies: StoredCookies): WordPerchClient = WordPerchClient(server, cookies)
}

/** Who this app acts for on the server. A phone or tablet signs in; a TV pairs as a display. */
sealed interface Session {
    data class Reader(val profile: ReaderProfile) : Session
    data class Display(val device: DisplayDevice) : Session
}

sealed interface Route {
    data object Connect : Route
    data object SignIn : Route
    data object Pair : Route
    data class Home(val tab: String = "home") : Route
    data class Book(val id: String, val title: String) : Route
    /** [placing] identifies an unplaced note. A citation only marks an already placed passage. */
    data class Reader(
        val id: String, val title: String, val href: String? = null, val placing: String? = null,
        val citation: ReaderCitation? = null,
    ) : Route
    /** One writer's ([kind] "author") or one series' ([kind] "series") books, by Kavita's [id]. */
    data class Shelf(val kind: String, val id: String, val name: String) : Route
    /** A question about a book ([bookId] null: the one being read), already asked when [question] is set. */
    data class Ask(val bookId: String?, val title: String, val question: String? = null) : Route
    /**
     * A conversation (#211): [thread] to reopen one, or null for a new chat in [mode] about [book] up to [upTo],
     * asked at once when [question] is set.
     */
    data class Chat(val thread: String? = null, val book: String? = null, val bookTitle: String = "", val mode: String = "ask",
                    val upTo: Int? = null, val question: String? = null,
                    /** Opened full screen from the chat beside the page, so its header offers Done back to the page. */
                    val expanded: Boolean = false) : Route
    /** A book the reader just finished. */
    data class Finished(val id: String, val title: String, val mark: Boolean = true) : Route
    /** First-run setup (claim, connect Kavita), or the owner's sign-in. Browser only. */
    data object Setup : Route
    /** A device reached a server that isn't set up yet (#76): finish setup in a browser, at [address]. */
    data class FinishOnWeb(val address: String) : Route
    /** The server's admin at one of its pages ("" is the overview). Browser only. */
    data class Admin(val page: String = "") : Route
    /** The phone as one of the reader's TVs' remote. */
    data class Remote(val deviceId: String, val name: String = "") : Route
    /** A book's notes that lost their passage when its file was replaced, to place again. */
    data class PlaceNotes(val bookId: String, val title: String = "") : Route
    /** A note started on the TV, to finish here. */
    data class FinishNote(val draftId: String) : Route
    /** WordPerch's suggested merges, tags and filing for the notebook. */
    data object NoteSuggestions : Route
    /** The end of a chapter: moments from it, then Quiz me or Keep reading. */
    data class Debrief(val bookId: String, val title: String, val chapter: Int) : Route
    /** Choosing an export's format, folder and contents, for every book or one. */
    data class Export(val bookId: String? = null, val bookTitle: String = "") : Route
    /** A note's revisions, to look back on and restore. */
    data class NoteHistory(val noteId: String, val bookTitle: String = "") : Route
    /** Changes suggested for the notes selected in Notes, to review before any is applied. */
    data class NoteProposal(val noteIds: List<String>) : Route
}

/**
 * The app's state: which server, who is signed in, and the screen stack. Kept in plain Compose
 * state so each screen reads it directly and the same model runs on every platform.
 */
class AppModel(val platform: Platform, private val scope: CoroutineScope) {
    /** How many players are playing now; the screen stays on while any is (KeepAwake). */
    private var awakeHolds = 0
    internal fun holdAwake(hold: Boolean) {
        val before = awakeHolds > 0
        awakeHolds = (awakeHolds + if (hold) 1 else -1).coerceAtLeast(0)
        if (before != awakeHolds > 0) platform.keepScreenOn(awakeHolds > 0)
    }
    /** Runs [block] beyond the screen that asked, such as a book's last report as it closes. */
    fun later(block: suspend () -> Unit) { scope.launch { runCatching { block() } } }

    private val store = platform.store
    /** Ids for notes saved from study screens, so a retry or a second button never writes twice. */
    internal val noteSaves = wordperch.ui.screens.notebook.NoteSaves()
    internal val style = Personalization(store)
    internal var hideNavigation by mutableStateOf(false)
    private val cookies = StoredCookies(store)
    /** Books saved on this device for reading without the server. */
    val saved = SavedBooks(store, platform.files)
    /** Which news this device may alert for, and when it stays quiet. */
    val alerts = DeviceAlerts(platform)
    /** Notes made while the server couldn't be reached, sent when it can. */
    internal val unassignedNotes = NoteQueue(store)
    private var privateNotes: NoteQueue? = null
    internal val waitingNotes: NoteQueue get() {
        val owner = when {
            session is Session.Reader -> noteOwner()
            session == null && offline -> store.get("notes.lastReader")?.takeIf { it.startsWith("$server.reader.") }
            else -> null
        } ?: return unassignedNotes
        return privateNotes?.takeIf { it.owner == owner } ?: NoteQueue(store, owner).also { privateNotes = it }
    }
    private var reviews: CardQueue? = null
    internal val cardQueue: CardQueue get() {
        val owner = noteOwner()
        return reviews?.takeIf { it.owner == owner } ?: CardQueue(store, owner).also { reviews = it }
    }
    /** Storage events from another tab only invalidate the matching reader's local snapshot. */
    internal fun queueChanged(key: String) {
        if (key.isEmpty() || key == unassignedNotes.storage.key) unassignedNotes.refresh()
        val reader = session ?: return
        val owner = noteOwner()
        if (reader is Session.Reader && (key.isEmpty() || key == "notes.waiting.$owner")) {
            val queue = waitingNotes
            queue.refresh()
            if (queue.waiting.any { !it.conflict }) sendWaitingNotes()
        }
        if (key.isEmpty() || key == "cards.waiting.$owner") {
            cardQueue.refresh()
            syncReviews()
        }
    }
    private var reviewSync: kotlinx.coroutines.Job? = null
    internal fun syncReviews() {
        val api = client ?: return
        val actor = session ?: return
        val queue = cardQueue
        if (queue.waiting.isEmpty() || reviewSync?.isActive == true) return
        reviewSync = scope.launch {
            fun active() = session === actor && client === api && noteOwner() == queue.owner
            var wait = 2_000L
            while (active() && queue.waiting.isNotEmpty()) {
                val conflicts = queue.conflicts
                val expected = when (actor) {
                    is Session.Display -> actor.device.id
                    is Session.Reader -> actor.profile.id
                }
                try {
                    queue.send(::active) { api.gradeCard(actor is Session.Display, it, expected) }
                } catch (_: QueueUnavailable) {
                    if (active()) notice = tr(Res.string.app_reviews_waiting_storage)
                    break
                }
                if (active() && conflicts != queue.conflicts)
                    notice = tr(Res.string.app_card_changed_elsewhere)
                if (queue.waiting.isEmpty()) break
                kotlinx.coroutines.delay(wait)
                wait = (wait * 2).coerceAtMost(30_000L)
            }
        }
    }
    internal var notebookShortcut by mutableStateOf<NotebookShortcut?>(null)
    /** Which of the Notebook's views is showing: "notes", or "highlights" across every book (#143). */
    var notebookView by mutableStateOf("notes")
    /** The notes selected in Notes for a suggestion. Held in memory only, never in navigation state. */
    internal var noteSelection: wordperch.ui.screens.notebook.NoteSelection? = null
    /** What drafts a suggestion from selected notes; WordPerch's own, on the device, unless replaced. */
    internal val noteProposer: wordperch.ui.screens.notebook.NoteProposer get() = platform.noteProposer ?: wordperch.ui.screens.notebook.LocalProposer
    // Only carried back to the TV's Home screen. Never serialize this or retain a UI requester.
    internal var tvStudyOrigin: TvStudyOrigin? = null
    internal fun openNotebook(shortcut: NotebookShortcut) {
        if (currentTab == "notebook") { notebookShortcut = null; popToRoot() } else tab("notebook")
        notebookShortcut = shortcut
    }

    /** Sends the notes waiting on this device, and says if the server turned any down; then the places read here offline. */
    fun sendWaitingNotes() {
        val c = client ?: return
        if (isTv || (waitingNotes.waiting.isEmpty() && saved.unsentPlaces().isEmpty())) return
        scope.launch {
            // Opened without the server, the app has no reader yet: find out who this is now that it may answer.
            if (session == null && offline) runCatching { c.me() }.getOrNull()?.let { session = Session.Reader(it); offline = false }
            val reader = (session as? Session.Reader)?.profile?.id ?: return@launch
            val queue = waitingNotes
            fun active() = client === c && session is Session.Reader && noteOwner() == queue.owner
            if (!active()) return@launch
            if (queue.waiting.any { !it.conflict }) {
                val prior = queue.waiting.filter { it.conflict }.toSet()
                if (runCatching { c.me().id }.getOrNull() != reader || !active()) return@launch
                val refused = runCatching { queue.send(c.noteSender(reader), ::active) }.getOrDefault(0)
                if (!active()) return@launch
                val openBook = (route as? Route.Reader)?.id
                if (queue.waiting.any { it.conflict && it !in prior && it.bookId != openBook })
                    notice = tr(Res.string.app_note_changed_elsewhere)
                if (refused > 0) notice = plural(Res.plurals.app_notes_refused, refused, refused)
            }
            runCatching { saved.sendPlaces(c, reader, platform.deviceName) }
        }
    }

    var server: String? by mutableStateOf(store.get("server"))
        private set
    var client: WordPerchClient? by mutableStateOf(server?.let { clientFor(it) })
        private set
    private var currentSession: Session? by mutableStateOf(null)
    var session: Session?
        get() = currentSession
        private set(value) {
            if (currentSession == value) return
            reviewSync?.cancel()
            reviewSync = null
            notebookShortcut = null
            tvStudyOrigin = null
            studyReturn = null
            currentSession = value
            if (value is Session.Reader) store.put("notes.lastReader", noteOwner()) else store.remove("notes.lastReader")
            if (value != null) syncReviews()
            followAiTasks(value)
        }
    var mode: Mode by mutableStateOf(store.get("mode")?.let { runCatching { Mode.valueOf(it) }.getOrNull() } ?: Mode.DARK)
        private set
    var starting by mutableStateOf(true)
        private set
    var offline by mutableStateOf(false)
        private set
    /** The reader this app shows, once the server has said; a paired TV learns it from the home and keeps it for next time. */
    private var shownName: String? by mutableStateOf(store.get("readerName"))
    var readerName: String?
        get() = shownName
        set(value) { if (value != shownName) { shownName = value; if (value.isNullOrBlank()) store.remove("readerName") else store.put("readerName", value) } }

    /** What the owner named the server ("Home Library" until they do), kept for the next start. */
    var serverName: String by mutableStateOf(store.get("serverName") ?: "Home Library")
        private set

    /** Asks the server its name, which needs no sign-in, alongside whatever else is starting. */
    private fun learnServerName(c: WordPerchClient) {
        scope.launch { runCatching { c.showcase().name }.getOrNull()?.takeIf { it.isNotBlank() }?.let { nameServer(it) } }
    }

    /** Takes a new name for the server, as its admin page saved it. */
    fun nameServer(name: String) {
        serverName = name
        store.put("serverName", name)
    }

    /** Whether this device has shown first launch's Welcome; kept on the device. */
    var welcomed: Boolean by mutableStateOf(store.get("welcomed") != null)
        private set

    /**
     * A developer tour (a launch flag, `?tour=`) looks at the screen it names, so Welcome steps aside for
     * that run only. A web address is a link a reader followed, not a tour, and never sets this.
     */
    var tourHidesWelcome: Boolean by mutableStateOf(false)
    var tourIsLink = false

    fun welcomed(done: Boolean) {
        welcomed = done
        if (done) store.put("welcomed", "1") else store.remove("welcomed")
    }

    /** Reading speed (#181), in words a minute, behind every time estimate outside Focus and Listen; kept on the device. */
    val readingSpeed: Int get() = wordperch.ui.screens.reader.ReadingSpeed.wpm
    init {
        wordperch.ui.screens.reader.ReadingSpeed.wpm = wordperch.ui.screens.reader.ReadingSpeed.valid(store.get(wordperch.ui.screens.reader.ReadingSpeed.KEY)?.toIntOrNull())
            ?: wordperch.ui.screens.reader.ReadingSpeed.DEFAULT
    }
    fun readingSpeed(wpm: Int) {
        wordperch.ui.screens.reader.ReadingSpeed.wpm = wpm
        store.put(wordperch.ui.screens.reader.ReadingSpeed.KEY, wpm.toString())
    }

    /** Home's rows on this device, in order, each shown or hidden; kept on the device, like the theme. */
    var homeRows: List<HomeRow> by mutableStateOf(HomeRow.read(store.get(HomeRow.KEY)))
        private set
    /** The reader's shelves shown on Home (#135), kept so Home draws them at once when it shows again. */
    internal var homeShelves: List<wordperch.ui.screens.library.HomeShelfRow> by mutableStateOf(emptyList())

    fun arrangeHome(rows: List<HomeRow>) {
        homeRows = rows
        store.put(HomeRow.KEY, HomeRow.write(rows))
    }

    /** A short message at the foot of the screen, such as a change the server couldn't save; it clears itself. */
    var notice: String? by mutableStateOf(null)

    /**
     * What the server's owner lets this reader do, or the reader this TV is paired to. Everything until the server
     * says otherwise; the server enforces it either way, so this only keeps what's turned off out of sight.
     */
    val permissions: ReaderPermissions get() = when (val current = session) {
        is Session.Reader -> current.profile.permissions
        is Session.Display -> current.device.permissions ?: ReaderPermissions()
        null -> ReaderPermissions()
    }
    /** Intelligence is on for this reader: Ask, Talk, X-Ray, catch-up, study and Intelligence settings. */
    val canAsk: Boolean get() = permissions.intelligence

    /**
     * Start over: the server forgets where the reader is in the book (what they have read stays read),
     * then the reader opens at [href], its start.
     */
    fun startOver(id: String, title: String, href: String?) {
        scope.launch {
            val done = runCatching { client?.startOver(id, display = isTv) ?: error("no server") }.isSuccess
            if (done) open(Route.Reader(id, title, href)) else notice = tr(Res.string.app_start_over_failed)
        }
    }
    /** Set by a tab that opens the library on its books in progress, read once by the library. */
    internal var libraryReading = false
    internal var libraryOrigin: LibraryOrigin? = null
    /** Words heard by the microphone, for the search screen to start with. */
    var heard: String? by mutableStateOf(null)

    /** The book last opened, for Ask from the navigation to be about. */
    var lastBook: Pair<String, String>? by mutableStateOf(null)
    internal var nowReading by mutableStateOf<wordperch.client.DisplayBook?>(null)
    internal var homeScrolled by mutableStateOf(false)
    internal var playbackKey: ((androidx.compose.ui.input.key.Key) -> Boolean)? = null
    internal var closeOverlay by mutableStateOf<(() -> Boolean)?>(null)
    /** The request whose receipt the "About this answer" sheet shows, by operation ID. */
    internal var aboutAnswer by mutableStateOf<String?>(null)

    /** Direct passage links always open on the page. Casual opens resume the chosen mode. */
    internal fun initialPanel(id: String, passage: Boolean): String? {
        val requested = tourPanel
        tourPanel = null
        tourNext = requested == "next"
        if (requested == "paused" || tourNext) return "focus"
        if (requested != null) return requested.takeUnless { it == "page" }
        if (passage || openXrayOn != null) return null
        return ReadingWay.forBook(this, id).takeUnless { it == "read" }
    }

    /**
     * The navigation's microphone: Ask about the book being read. Where the device can hear, it
     * listens first; elsewhere Ask opens with its field ready to type. With no book under way, what
     * was heard is searched for instead.
     */
    fun voice() {
        if (!canAsk) { notice = INTELLIGENCE_OFF; return }
        if (!platform.canListen) { ask(); return }
        scope.launch {
            val words = platform.listen()?.trim()?.take(300)?.ifBlank { null } ?: return@launch
            if (lastBook == null && route !is Route.Reader) {
                val reading = try {
                    (client?.let { if (isTv) it.displayHome() else it.home() })?.let { h -> h.featured?.takeIf { it.progressPercent > 0 } ?: h.reading.firstOrNull() }
                } catch (e: Throwable) { null }
                if (reading == null) { heard = words; tab("search"); return@launch }
                lastBook = reading.id to reading.title
            }
            ask(words)
        }
    }

    /** Opens Ask about [bookId], or the book being read. */
    fun ask(question: String? = null, bookId: String? = null, title: String? = null) {
        if (!canAsk) { notice = INTELLIGENCE_OFF; return }
        val (id, name) = if (bookId != null) bookId to title.orEmpty() else lastBook ?: (null to "")
        // From a book that's open, Ask opens beside it rather than over it (F-16).
        if (!isTv && route is Route.Reader && id != null) {
            askPane = AskPane(id, name, question)
            if (askPaneMode == "bar") askPaneMode = askPaneOpen
            return
        }
        // With chats, Ask is a conversation like every other AI feature, kept in Chats.
        if (aiChats != null) { open(Route.Chat(book = id, bookTitle = name, question = question)); return }
        open(Route.Ask(id, name, question))
    }

    /**
     * Ask about or explain a passage the reader selected (#211): a half sheet over the page that expands to a full
     * chat and is kept in Chats. [mode] is "ask" or "explain"; Explain asks at once, Ask waits for the question.
     */
    fun askAboutPassage(quote: String, bookId: String, title: String, chapter: Int?, mode: String) {
        if (!canAsk) { notice = INTELLIGENCE_OFF; return }
        val question = if (mode == "explain") tr(Res.string.app_explain_passage) else null
        val explained = tr(Res.string.app_explain_passage_quote, quote.take(400))
        if (aiChats == null) { ask(if (mode == "explain") explained else null, bookId, title); return }
        if (isTv || route !is Route.Reader) {
            open(Route.Chat(book = bookId, bookTitle = title, mode = mode, question = question?.let { explained }))
            return
        }
        askPane = AskPane(bookId, title, question, mode, quote, chapter)
        if (askPaneMode == "bar") askPaneMode = askPaneOpen
    }

    /**
     * Ask beside the open book: what it's about, and the question it opened with. With chats (#211) it can also start
     * from a passage the reader selected, to ask about or explain, and keeps the conversation in Chats.
     */
    class AskPane(val bookId: String, val title: String, val question: String?, val mode: String = "ask",
                  val quote: String? = null, val chapter: Int? = null)
    var askPane by mutableStateOf<AskPane?>(null)
    /** "docked" beside the page, "floating" over it, or "bar", minimised; a phone shows a sheet for either of the first two. */
    var askPaneMode by mutableStateOf(platform.store.get("ask.pane")?.takeIf { it == "docked" || it == "floating" } ?: "docked")
    private val askPaneOpen get() = platform.store.get("ask.pane")?.takeIf { it == "docked" || it == "floating" } ?: "docked"
    fun askPaneMode(mode: String) {
        askPaneMode = mode
        if (mode != "bar") platform.store.put("ask.pane", mode)
    }

    val isTv: Boolean get() = platform.device == Device.TV
    val covers = CoverCache()
    val stack = mutableStateListOf<Route>(Route.Connect)
    val route: Route get() = stack.last()

    /** The tab the stack belongs to: its root's. Null before sign-in and in setup or the admin. */
    val currentTab: String? get() = (stack.firstOrNull() as? Route.Home)?.tab

    /**
     * The other tabs' screens, by tab, as the reader left them: switching back returns there (#103).
     * Signing in, signing out and opening a link start every tab afresh.
     */
    internal val tabStacks = mutableStateMapOf<String, List<Route>>()

    /** The tab whose root the reader tapped again while on it: its screen scrolls back to the top. */
    internal val tabTops = MutableSharedFlow<String>(extraBufferCapacity = 4)

    /** What a screen reader says after the active tab was tapped, such as "Library, top". */
    var tabAnnouncement by mutableStateOf<String?>(null)
        internal set

    /** A key for [entry]'s saved screen state, unique to its place in its tab; null when it isn't in the stack. */
    internal fun entryKey(entry: Route): String? {
        val tab = currentTab ?: return null
        val index = stack.indexOfLast { it === entry }.takeIf { it >= 0 } ?: return null
        return entryKey(tab, index, entry)
    }

    /** The keys of every screen still kept, in this tab and the others. */
    internal fun liveEntryKeys(): Set<String> = buildSet {
        currentTab?.let { tab -> stack.forEachIndexed { i, r -> add(entryKey(tab, i, r)) } }
        for ((tab, kept) in tabStacks) kept.forEachIndexed { i, r -> add(entryKey(tab, i, r)) }
    }

    private fun entryKey(tab: String, index: Int, entry: Route) = "$tab/$index/$entry"


    /** On launch, picks up the saved server and session, or starts at the first step. */
    suspend fun resume() {
        starting = true
        val c = client
        if (c == null) {
            reset(Route.Connect)
            starting = false
            return
        }
        learnServerName(c)
        try {
            session = if (isTv) Session.Display(c.display()) else Session.Reader(c.me())
            offline = false
            if (isTv) watchPairing(c)
            val start = style.value.start.takeIf { !needsWelcome() && it in setOf("notebook", "library") }
            reset(Route.Home(start ?: "home"))
            showWantedInbox()
            syncAlerts()
            sendWaitingNotes()
        } catch (e: ApiException) {
            // Only "who are you?" means signed out; a server that's down or restarting (5xx) keeps the session.
            if (e.status == 401 || e.status == 403) reset(if (isTv) Route.Pair else firstStep(c))
            else { offline = true; reset(Route.Home()) }
        } catch (e: Throwable) {
            // A browser holding only the owner's session has no reader yet; otherwise the server could
            // not be reached, so keep the session and say so on the home screen.
            if (platform.canAdminister && runCatching { c.identity()?.isOwner }.getOrNull() == true) reset(firstStep(c))
            else { offline = true; reset(Route.Home()) }
        }
        starting = false
    }

    private var pairingWatch: kotlinx.coroutines.Job? = null
    /**
     * A TV asks once a minute whether it's still paired, so one unpaired from a phone stops showing the reader's
     * library and place within a minute, not only at its next action. A server that's away changes nothing.
     */
    private fun watchPairing(c: WordPerchClient) {
        pairingWatch?.cancel()
        pairingWatch = scope.launch {
            while (true) {
                kotlinx.coroutines.delay(60_000)
                if (client !== c || session !is Session.Display) return@launch
                val e = runCatching { c.display() }.exceptionOrNull()
                if (e is ApiException && (e.status == 401 || e.status == 403)) {
                    session = null
                    reset(Route.Pair)
                    return@launch
                }
            }
        }
    }

    fun retry() {
        scope.launch { resume() }
    }

    /** Where a device with no reader session starts: setup while the server needs it (in a browser), else sign-in. */
    private suspend fun firstStep(c: WordPerchClient): Route {
        if (!platform.canAdminister) return Route.SignIn
        val claimed = runCatching { c.setupStatus().state != "claim_required" }.getOrDefault(true)
        val library = claimed && runCatching { c.capabilities().libraryConfigured }.getOrDefault(true)
        return if (library) Route.SignIn else Route.Setup
    }

    /** Checks the address answers as a WordPerch server and remembers it. */
    suspend fun connect(address: String): String? {
        val normalized = normalize(address) ?: return tr(Res.string.app_connect_enter_address)
        val candidate = clientFor(normalized)
        val status = try {
            candidate.setupStatus()
        } catch (e: ApiException) {
            return tr(Res.string.app_connect_not_wordperch)
        } catch (e: Throwable) {
            return tr(Res.string.app_connect_unreachable, normalized)
        }
        // A server with no owner or no library is set up in a browser, never from a device (#76).
        val library = status.state != "claim_required" && runCatching { candidate.capabilities().libraryConfigured }.getOrDefault(true)
        if (!library) {
            reset(Route.FinishOnWeb(normalized))
            return null
        }
        cookies.clear()
        store.remove("notes.lastReader")
        store.put("server", normalized)
        server = normalized
        client = candidate
        learnServerName(candidate)
        reset(if (isTv) Route.Pair else Route.SignIn)
        return null
    }

    fun signedIn(profile: ReaderProfile) {
        session = Session.Reader(profile)
        offline = false
        reset(Route.Home())
        showWantedInbox()
        syncAlerts()
        sendWaitingNotes()
    }

    private var inboxWanted = false

    /** An alert was opened: show the Inbox now, or once the app has started and the reader is signed in. */
    fun openInboxWhenReady() {
        if (!starting && session is Session.Reader) tab("inbox") else inboxWanted = true
    }

    private fun showWantedInbox() {
        if (inboxWanted && session is Session.Reader) { inboxWanted = false; tab("inbox") }
    }

    /** Tells the server how this device wants news while WordPerch is closed. */
    fun syncAlerts() {
        val c = client ?: return
        if (isTv || session !is Session.Reader) return
        scope.launch { alerts.sync(c) }
    }

    /** Drops a TV code nobody will use, on the app's own scope so it outlives the pairing screen. */
    fun dropPairing(client: WordPerchClient, code: PairingCode) {
        scope.launch { try { client.cancelPairing(code) } catch (e: CancellationException) { throw e } catch (_: Exception) {} }
    }

    fun paired(device: DisplayDevice) {
        session = Session.Display(device)
        offline = false
        client?.let(::watchPairing)
        // The pairing answer doesn't say what the reader may do; the TV's own view of itself does.
        client?.let { c ->
            scope.launch {
                val self = try { c.display() } catch (e: Throwable) { null }
                if (self != null && (session as? Session.Display)?.device?.id == self.id) session = Session.Display(self)
            }
        }
        reset(Route.Home())
    }

    /** A requested stop must outlive the account page, including a simultaneous Back. */
    internal fun cancelSignIn(accounts: PersonalAccounts, provider: Provider, slot: Int) = scope.async {
        try {
            accounts.perform(provider, AccountAction.CANCEL, slot).notice == Notice.CANCELLED
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            false
        }
    }

    fun signOut() {
        val c = client
        scope.launch {
            if (!isTv && c != null) alerts.forget(c)
            runCatching { if (isTv) c?.unpair() else c?.signOut() }
            store.remove("notes.lastReader")
            cookies.clear()
            session = null
            nowReading = null; lastBook = null
            readerName = null
            reset(if (isTv) Route.Pair else Route.SignIn)
        }
    }

    fun forgetServer() {
        scope.launch {
            cookies.clear()
            store.remove("notes.lastReader")
            store.remove("server")
            server = null
            nowReading = null; lastBook = null
            client = null
            session = null
            reset(Route.Connect)
        }
    }

    /** A person or place Search asked the reader to open in X-Ray, taken once by the reader. */
    var openXrayOn: String? = null
    /** A tour asked for Listen's sleep timer to open. */
    var tourSleep = false

    /** The book whose menu is open, if any. */
    var bookMenu by mutableStateOf<String?>(null)

    /** How much news waits in the Inbox, for the dot on its bell. */
    var inboxUnread by mutableStateOf(0)

    /** Accessibility settings kept on this device, as the system's own are. */
    var boldText by mutableStateOf(store.get("a11y.bold") == "on")
        private set
    private var localReduceMotion by mutableStateOf(store.get("a11y.motion") == "on")
    var systemReduceMotion by mutableStateOf(platform.systemReduceMotion)
        private set
    /** The reader's conversation service, if this device offers one (see [Platform.voice]). */
    internal val voice: wordperch.ui.screens.voice.VoiceTransport? by lazy {
        platform.voice(scope) ?: platform.takeUnless { isTv }?.voiceAudio()?.let { wordperch.ui.screens.voice.ServerVoice({ client }, it, scope) }
    }
    val reduceMotion: Boolean get() = systemReduceMotion || localReduceMotion
    internal fun watchMotion(): () -> Unit {
        val stop = platform.watchMotion { systemReduceMotion = platform.systemReduceMotion }
        systemReduceMotion = platform.systemReduceMotion
        return stop
    }
    fun boldText(on: Boolean) { boldText = on; store.put("a11y.bold", if (on) "on" else "off") }
    fun reduceMotion(on: Boolean) { localReduceMotion = on; store.put("a11y.motion", if (on) "on" else "off") }
    /** Accessibility: Reduce transparency, a bold focus ring, and how much a screen reader is told. */
    var access by mutableStateOf(WpAccess(store.get("a11y.solid") == "on", store.get("a11y.ring") == "bold", store.get("a11y.detail") == "full"))
        private set
    fun access(next: WpAccess) {
        access = next
        store.put("a11y.solid", if (next.solid) "on" else "off")
        store.put("a11y.ring", if (next.boldRing) "bold" else "standard")
        store.put("a11y.detail", if (next.fullDetail) "full" else "brief")
    }
    /** Accessibility: Listen marks each word as the voice says it; off, the page stays still. */
    var followVoice by mutableStateOf(store.get("a11y.follow") != "off")
        private set
    fun followVoice(on: Boolean) { followVoice = on; store.put("a11y.follow", if (on) "on" else "off") }

    fun setTheme(value: Mode) {
        mode = value
        store.put("mode", value.name)
    }

    /**
     * Readers opened at a passage (a note's, a debrief moment's) that the reader has since read on from: coming
     * back to one opens at their saved place, not the passage again.
     */
    val jumpsDone = HashSet<Route.Reader>()

    internal val coverPositions = CoverPositions()

    // A warm local session can finish synchronously and reset the route immediately.
    init { scope.launch { resume() } }

    internal var studyReturn: StudyReturn? = null

    // Give browser and system Back the same one-hop return path as a chapter citation.
    // A tab change, sign-out or any unrelated navigation already clears studyReturn.
    internal fun openExplanationSettings(previous: StudyReturn) {
        if (route != Route.Home("notebook") || previous.request.mode != "explain" ||
            previous.request.noteId == null || isTv) return
        open(Route.Home("settings"))
        studyReturn = previous
    }

    /**
     * Opens Settings at Intelligence, where a reader adds an AI account (#207). Back returns to where they asked.
     * A TV can't add one, so it doesn't go anywhere.
     */
    internal fun connectAiAccount(provider: String? = null) {
        if (isTv) return
        pendingAiConnect = provider
        requestedSettingsSection = "Intelligence" // i18n-ignore: a settings section id
        open(Route.Home("settings"))
    }

    /** A provider chosen in the chat's Connect an account (#211), opened at its sign-in or key in Settings → Intelligence. */
    var pendingAiConnect by mutableStateOf<String?>(null)

    /** A key whose approval a refused request needed (#211), opened at its page with the approval sheet up. */
    var pendingAiApproval by mutableStateOf<String?>(null)

    /** Opens the one setting that lets a refused AI task run (#211): the setting its Activity row names. */
    internal fun openAiFix(fix: wordperch.ui.screens.ai.AiFix) {
        if (isTv) return
        when (fix) {
            wordperch.ui.screens.ai.AiFix.FreeTerms -> { pendingFreeTerms = true; openAiSettings() }
            is wordperch.ui.screens.ai.AiFix.Approval -> { pendingAiApproval = fix.provider; openAiSettings() }
            is wordperch.ui.screens.ai.AiFix.Account -> connectAiAccount(fix.provider)
            is wordperch.ui.screens.ai.AiFix.Book -> { open(Route.Book(fix.book, "")); bookMenu = fix.book }
            wordperch.ui.screens.ai.AiFix.Intelligence -> openAiSettings()
        }
    }

    /**
     * Every AI task the reader has running, waiting or recently finished (#211), from the server's task stream.
     * Null until it is connected; the indicator and Activity show nothing until then.
     */
    var aiActivity: wordperch.ui.screens.ai.AiActivityFeed? by mutableStateOf(null)
    /** The reader's conversations (#211). Null where there is no reader, as on a fresh install. */
    var aiChats: wordperch.ui.screens.ai.AiChats? by mutableStateOf(null)
    /** Activity is open over the screen. */
    var aiActivityOpen by mutableStateOf(false)
    /** When the reader last looked at Activity, in epoch milliseconds: the indicator's "Done" is for what finished since. */
    internal var aiSeenAt by mutableStateOf(0L)
    /** Opens a task's conversation from Activity. Null until conversations exist (#211 slice d), so Open isn't offered. */
    var openAiThread: ((wordperch.study.AiTask) -> Unit)? by mutableStateOf(null)

    private var aiTasks: wordperch.client.AiActivity? = null

    /** Follows the server's task stream for this session (#212): a reader's, or on a TV its reader's; nothing signed out. */
    private fun followAiTasks(session: Session?) {
        aiTasks?.stop()
        serverChats?.stop()
        aiTasks = null
        serverChats = null
        aiActivity = null
        aiChats = null
        openAiThread = null
        val c = client ?: return
        if (session == null) return
        val display = session is Session.Display
        val tasks = wordperch.client.AiActivity(c, scope, display = display)
        aiTasks = tasks
        aiActivity = wordperch.ui.screens.ai.StreamedAiActivity(tasks)
        // Every AI feature is a conversation kept on the reader's server (#211), answered on the same stream.
        val chats = wordperch.ui.screens.ai.ServerAiChats(wordperch.client.AiConversations(c, tasks, scope, display), scope)
        serverChats = chats
        aiChats = chats
        openAiThread = { task -> task.thread?.let { open(Route.Chat(thread = it, book = task.book, mode = task.mode ?: "ask")) } }
        tasks.start()
        chats.load()
    }

    private var serverChats: wordperch.ui.screens.ai.ServerAiChats? = null

    internal fun openAiActivity() {
        aiSeenAt = wordperch.ui.screens.ai.epochMillis()
        aiActivityOpen = true
    }

    internal fun closeAiActivity() {
        aiSeenAt = wordperch.ui.screens.ai.epochMillis()
        aiActivityOpen = false
    }

    /**
     * Settings at Intelligence, for usage and limits. A refused request's Review opens its own setting with [openAiFix],
     * such as the OpenRouter key's spending limits (#157, #211).
     */
    internal fun openAiSettings() {
        if (isTv) return
        requestedSettingsSection = "Intelligence" // i18n-ignore: a settings section id
        open(Route.Home("settings"))
    }

    internal val fromExplanation: Boolean get() = route == Route.Home("settings") &&
        stack.getOrNull(stack.lastIndex - 1) == Route.Home("notebook") && studyReturn?.request?.noteId != null

    internal fun openPassage(id: String, title: String, href: String, quote: String?, end: Int? = null) {
        val citation = if (isTv && !quote.isNullOrBlank()) ReaderCitation(id, href, quote, end) else null
        open(Route.Reader(id, title, href, citation = citation))
    }

    fun open(next: Route) {
        // A repeated tap opens a book or its reader once, however fast the taps come (#75).
        if (next.repeats(route)) return
        studyReturn = null
        coverPositions.navigate(route, next)
        bookMenu = null
        if (next is Route.Reader) {
            lastBook = next.id to next.title.ifEmpty { lastBook?.takeIf { it.first == next.id }?.second.orEmpty() }
            if (!isTv && session is Session.Reader) alerts.reading(lastBook?.second.orEmpty())
        }
        stack.add(next)
    }

    /**
     * Development builds only, for screenshot tours: the screen to show once signed in, such as
     * "library", "book:12", "reader:12", "reader:12:contents" or "shelf:series:3".
     */
    var tour: String? = null
        set(value) {
            field = value
            // The admin and setup open without a reader, once the app has started.
            if (value != null && (session != null || (!starting && ownerTour(value)))) applyTour()
        }

    private val pairCode = Regex("[A-Za-z0-9-]{4,16}")

    /** A tour to the admin or setup, which needs no reader session. */
    private fun ownerTour(spec: String) = spec == "setup" || spec == "admin" || spec.startsWith("admin:")

    /** The reader panel a tour asked for ("controls", "contents" or "type"), taken once by the reader. */
    internal var tourNext = false
    var tourPanel: String? = null
    /** The Settings section open now, by name, so a browser's address can name it ("#/settings/accessibility"). */
    var settingsSection: String? by mutableStateOf(null)
    /** A second web link can arrive while the Settings tab is already open. */
    internal var requestedSettingsSection: String? by mutableStateOf(null)

    private fun applyTour() {
        val parts = tour?.split(":") ?: return
        tour = null
        // "welcome" shows first launch's Welcome; any other developer tour hides it for this run, unrecorded.
        if (parts[0] == "welcome") { welcomed(false); tourHidesWelcome = false }
        else if (!tourIsLink) tourHidesWelcome = true
        val link = tourIsLink
        tourIsLink = false
        when (parts[0]) {
            "welcome" -> reset(Route.Home())
            // "book:<id>:menu" opens a book with its menu up.
            "book" -> { reset(Route.Home()); open(Route.Book(parts[1], "")); if (parts.getOrNull(2) == "menu") bookMenu = parts[1] }
            "reader" -> {
                reset(Route.Home())
                // "reader:<id>:sleep" opens Listen with its sleep timer up.
                // A browser address without a panel (a reload, a saved link) resumes the mode chosen for the book.
                tourPanel = parts.getOrNull(2)?.let { if (it == "sleep") { tourSleep = true; "listen" } else it } ?: "page".takeUnless { link }
                // "reader:<id>:at:<href>#<offset>" opens the book at that place.
                if (parts.getOrNull(2) == "at") { tourPanel = null; open(Route.Reader(parts[1], "", parts.getOrNull(3))) }
                else open(Route.Reader(parts[1], ""))
            }
            "shelf" -> {
                reset(Route.Home(when (parts[1]) { "author" -> "authors"; "series" -> "series"; "upnext" -> "home"; else -> "library" }))
                // The ID is percent-encoded, since a library's own IDs may hold ":" or "/".
                val id = if (parts[1] == "upnext") "" else runCatching { parts[2].decodeURLPart() }.getOrDefault(parts[2])
                open(Route.Shelf(parts[1], id, parts.getOrElse(3) { "" }.ifEmpty { if (parts[1] == "upnext") tr(Res.string.app_row_upnext) else "" }))
            }
            // "search:dune" opens Search already asking.
            "search" -> { heard = parts.getOrNull(1); tab("search") }
            // "chat:<thread>" reopens a conversation over Chats.
            "chat" -> { reset(Route.Home("chats")); open(Route.Chat(parts.drop(1).joinToString(":"))) }
            // "ask:<book>:<question>" opens Ask about a book, already asking.
            "ask" -> { reset(Route.Home()); open(Route.Ask(parts[1].ifBlank { null }, "", parts.drop(2).joinToString(":").ifBlank { null })) }
            // "settings:Privacy" opens Settings at one of its sections.
            "settings" -> { requestedSettingsSection = parts.getOrNull(1).orEmpty(); tab("settings") }
            // A tour only looks: it leaves the reader's marks alone.
            "finished" -> { reset(Route.Home()); open(Route.Finished(parts[1], "", mark = false)) }
            // "remote:<tv>" opens the phone's remote for one of the reader's TVs.
            "remote" -> { reset(Route.Home()); open(Route.Remote(parts[1])) }
            "finish-note" -> { reset(Route.Home()); open(Route.FinishNote(parts[1])) }
            "note-suggestions" -> { reset(Route.Home()); open(Route.NoteSuggestions) }
            "highlights" -> { notebookView = "highlights"; tab("notebook") }
            "export" -> { reset(Route.Home()); open(Route.Export()) }
            "debrief" -> { reset(Route.Home()); open(Route.Debrief(parts[1], "", parts[2].toInt())) }
            "note-history" -> { reset(Route.Home()); open(Route.NoteHistory(parts[1])) }
            "place-notes" -> { reset(Route.Home()); open(Route.PlaceNotes(parts[1])) }
            // "admin:readers" opens the server's admin at a page; "setup" its first-run setup.
            "admin" -> reset(Route.Admin(parts.getOrElse(1) { "" }))
            "setup" -> reset(Route.Setup)
            else -> tab(parts[0])
        }
    }

    /** A client for [server] that reads saved books from this device before asking the server. */
    private fun clientFor(server: String): WordPerchClient = platform.client(server, cookies).also { it.savedText = saved::text; it.savedMarkup = saved::markup }

    /**
     * Saves a book on this device in the background; [done] gets null when it's saved, or the reason it isn't.
     * A comic's pages are kept drawn for a screen [screenPixels] wide.
     */
    fun saveBook(bookId: String, title: String, screenPixels: Float = 1080f, done: (String?) -> Unit = {}) {
        val c = client ?: return done(tr(Res.string.app_save_needs_server))
        scope.launch { done(saved.save(c, bookId, title, null, kotlin.time.Clock.System.now().epochSeconds, screenPixels)) }
    }

    /**
     * Shows a tab, where the reader left it. Tapping the tab already showing goes back to its root
     * screen, and on the root scrolls it to the top.
     */
    fun tab(id: String) {
        notebookShortcut = null
        // A phone's tab bar has no Series or Authors: they are pages under the library.
        if (platform.device == Device.PHONE && (id == "series" || id == "authors")) {
            val shelf = Route.Shelf(if (id == "series") "series-list" else "author-list", "", "")
            if (currentTab == "library" && stack.size == 2 && stack[1] == shelf) return reselect()
            return switchTab("library", listOf(Route.Home("library"), shelf))
        }
        if (currentTab == id) return reselect()
        switchTab(id, tabStacks[id] ?: listOf(Route.Home(id)))
    }

    private fun reselect() {
        val tab = currentTab ?: return
        if (stack.size > 1) {
            popToRoot()
            tabAnnouncement = tabName(tab)
        } else {
            tabTops.tryEmit(tab)
            tabAnnouncement = tr(Res.string.app_tab_top, tabName(tab))
        }
    }

    /** Deeper in a tab: back to its root, as Back would get there. */
    private fun popToRoot() {
        if (stack.size <= 1) return
        if (stack.any { it is Route.Reader }) nowReading = null
        coverPositions.navigate(route, stack.first())
        studyReturn = null
        androidx.compose.runtime.snapshots.Snapshot.withMutableSnapshot {
            while (stack.size > 1) stack.removeAt(stack.lastIndex)
        }
    }

    private fun tabName(tab: String) = tabLabel(tab) ?: tab.replaceFirstChar { it.uppercase() }

    /** Keeps the tab showing as it is, then shows [id] as [screens]. */
    private fun switchTab(id: String, screens: List<Route>) {
        // A tab keeps its own screens: a detour to another tab's page (Settings from an explanation) ends here.
        currentTab?.let { tabStacks[it] = stack.toList().let { s -> s.take(1) + s.drop(1).takeWhile { r -> r !is Route.Home } } }
        tabStacks.remove(id)
        // Home and Library rebuild the resume row from the latest checkpoint once the book is out of sight.
        if (route is Route.Reader) nowReading = null
        studyReturn = null
        tvStudyOrigin = null
        coverPositions.cancel()
        tabAnnouncement = null
        androidx.compose.runtime.snapshots.Snapshot.withMutableSnapshot {
            stack.clear()
            stack.addAll(screens)
        }
        val pending = tour
        if (pending != null && session != null) applyTour()
    }

    /** Open sheets and the pages and prompts inside them, closed one per Back before anything else. */
    val layers = wordperch.ui.kit.BackLayers()

    /** A screen's own first Back step, such as closing an open panel; returns true when it took the press. */
    var backStep: (() -> Boolean)? = null

    /**
     * Says, without acting, whether [backStep] would take a press now. A screen that sets [backStep] sets this
     * too, so a back swipe can show the screen beneath when Back is going to leave. Unset, Back is taken to act
     * inside the screen.
     */
    var backStepWants: (() -> Boolean)? = null

    /** Going back with a swipe from the leading edge, or Android's predictive back gesture (#102). */
    val swipe = BackSwipe(this)

    /** The screen [back] would show now, when it would leave this one; null when it would act inside it or do nothing. */
    internal fun backPreview(): Route? {
        if (backActsInside()) return null
        if (stack.size > 1) return stack[stack.lastIndex - 1]
        val current = route
        return if (current is Route.Home && current.tab != "home") tabStacks["home"]?.lastOrNull() ?: Route.Home() else null
    }

    /** Whether [back] would close or step back inside the screen (a sheet, a panel, a filter) rather than leave it. */
    internal fun backActsInside(): Boolean =
        layers.wantsBack() || bookMenu != null || askPane != null || tvInbox || closeOverlay != null ||
            backStep != null && backStepWants?.invoke() != false

    /** An invitation code the owner's link carried (`?invite=`), filled into sign-in. */
    var pendingInvite by mutableStateOf<String?>(null)

    /** A scanned AI sign-in QR code (`?connect=<provider>&handoff=<reference>`), started in Settings → Intelligence (#101). */
    var pendingAiHandoff by mutableStateOf<Pair<String, String>?>(null)

    /** A TV's free-models QR code (`?terms=openrouter`), opened in Settings → Intelligence → OpenCode (#207). */
    var pendingFreeTerms by mutableStateOf(false)

    /** The result code the server sent the browser back with after an identity-provider sign-in (`?signin=`). */
    var signInResult by mutableStateOf<String?>(null)

    /** The interface language the reader chose, such as "es", or null to follow the device (#139). */
    var language: String? by mutableStateOf(platform.store.get("ui.language")?.takeIf { it != "device" })
        private set

    /** The interface's language now, for text made outside composition. */
    val locale: wordperch.ui.screens.i18n.UiLocale get() = wordperch.ui.screens.i18n.UiLocale.of(language)

    /** Shows the interface in [tag], or the device's language for null, here at once and on the reader's other devices. */
    fun chooseLanguage(tag: String?) {
        languageFromServer(tag ?: "device")
        val client = client ?: return
        val display = session is Session.Display
        scope.launch { runCatching { client.changePreferences(mapOf("ui.language" to (tag ?: "device")), display) } }
    }

    /** The reader's language as their server keeps it ("device", "es"), at start and after signing in. */
    fun languageFromServer(value: String) {
        val tag = value.takeIf { it != "device" && it.isNotBlank() }
        language = tag
        if (tag == null) platform.store.remove("ui.language") else platform.store.put("ui.language", tag)
    }

    /**
     * A TV's pairing code from its scanned QR code (`?pair=`), found in Settings → Devices once the reader is signed in
     * (#138). Kept for ten minutes so it survives the identity provider's sign-in, which reloads the page.
     */
    var pendingPair by mutableStateOf<String?>(null)
    /** Takes [code] from a scanned QR code, or the one kept before a provider sign-in when there's none. */
    fun pairFromLink(code: String?, now: Long) {
        val store = platform.store
        val valid = code?.trim()?.takeIf { pairCode.matches(it) }
        val kept = store.get("pair.pending")?.split(' ')?.takeIf { it.size == 2 && now - (it[1].toLongOrNull() ?: 0L) in 0L..600L }?.get(0)
        val chosen = valid ?: kept
        if (chosen == null) { store.remove("pair.pending"); return }
        if (valid != null) store.put("pair.pending", "$valid $now")
        pendingPair = chosen
        tour = "settings:Devices"
    }
    /** The scanned code was looked up; it isn't offered again. */
    fun pairTaken() {
        pendingPair = null
        platform.store.remove("pair.pending")
    }
    /** What Ctrl+F (Cmd+F) does on the screen showing: in a book, search in it. Null where it does nothing. */
    var onFind: (() -> Unit)? = null

    /** Goes back one screen. Returns false at the root, so the platform can leave the app. */
    /** Where Back goes, in words, for a Back button's label: "Library", "Search", or a book's title. */
    val backLabel: String get() = when (val before = stack.getOrNull(stack.size - 2)) {
        is Route.Home -> if (before.tab == "notebook") tr(Res.string.app_back_notebook)
            else tabLabel(before.tab) ?: before.tab.replaceFirstChar { it.uppercase() }
        null -> tr(Res.string.app_tab_home)
        else -> tr(Res.string.app_back)
    }

    /** On a TV: what it shows now, for the reader's phone, and what the phone asks of it. */
    internal val tvNow = TvNow()

    /** On a TV, the Inbox opens over the screen rather than as a page (F-06). */
    var tvInbox by mutableStateOf(false)

    fun back(): Boolean {
        if (layers.back()) return true
        // Back (or Menu on a remote) closes an open book menu or the TV's Inbox first.
        if (bookMenu != null) { bookMenu = null; return true }
        if (askPane != null) { askPane = null; return true }
        if (tvInbox) { tvInbox = false; return true }
        if (closeOverlay?.invoke() == true) return true
        if (backStep?.invoke() == true) return true
        if (stack.size <= 1) {
            val current = route
            // Back from another tab's root goes to Home, as the reader left it. It never steps into a third tab.
            if (current is Route.Home && current.tab != "home") {
                val origin = tvStudyOrigin.takeIf { current.tab == "notebook" }
                switchTab("home", tabStacks["home"] ?: listOf(Route.Home()))
                tvStudyOrigin = origin
                return true
            }
            return false
        }
        // Library and Home rebuild the resume row from the latest checkpoint on return.
        if (route is Route.Reader) nowReading = null
        coverPositions.navigate(route, stack[stack.lastIndex - 1])
        if (route !is Route.Reader && !fromExplanation) studyReturn = null
        stack.removeAt(stack.lastIndex)
        val previous = studyReturn
        val reader = route as? Route.Reader
        if (reader != null && previous?.book == reader.id && previous.origin.mode in setOf("recap", "quiz"))
            askPane = AskPane(reader.id, reader.title, null)
        return true
    }

    fun reset(to: Route) {
        studyReturn = null
        tvStudyOrigin = null
        coverPositions.cancel()
        libraryOrigin = null
        tabAnnouncement = null
        // Startup can finish between composition frames. Never publish an empty back stack.
        androidx.compose.runtime.snapshots.Snapshot.withMutableSnapshot {
            tabStacks.clear()
            stack.clear()
            stack.add(to)
        }
        val pending = tour
        if (pending != null && ((to is Route.Home && session != null) || ownerTour(pending))) applyTour()
    }

    companion object {
        /** Accepts "books.example.com" or a full URL; plain HTTP only for local addresses. */
        fun normalize(input: String): String? {
            val text = input.trim().trimEnd('/')
            if (text.isEmpty() || text.any { it.isWhitespace() }) return null
            val withScheme = if ("://" in text) text else "https://$text"
            val scheme = withScheme.substringBefore("://").lowercase()
            if (scheme != "https" && scheme != "http") return null
            val host = withScheme.substringAfter("://").substringBefore('/').substringBefore(':').lowercase()
            if (host.isEmpty()) return null
            return withScheme
        }
    }
}

/** Said when something reaches Ask or Talk anyway, such as a shortcut, while the owner has Intelligence off. */
internal val INTELLIGENCE_OFF: String get() = tr(Res.string.app_intelligence_off)

/** A tab's name by its id, in the interface's language, or null for a tab without one here. */
internal fun tabLabel(tab: String): String? = when (tab) {
    "home" -> tr(Res.string.app_tab_home)
    "library" -> tr(Res.string.app_tab_library)
    "series" -> tr(Res.string.app_tab_series)
    "authors" -> tr(Res.string.app_tab_authors)
    "notebook" -> tr(Res.string.app_tab_notes)
    "search" -> tr(Res.string.app_tab_search)
    "settings" -> tr(Res.string.app_settings)
    "inbox" -> tr(Res.string.app_tab_inbox)
    else -> null
}

/** The same book page, or the same book's reader with no particular place to go to: a repeated open. */
private fun Route.repeats(current: Route): Boolean = when (this) {
    is Route.Book -> current is Route.Book && current.id == id
    is Route.Reader -> current is Route.Reader && current.id == id && href == null && placing == null && citation == null
    else -> false
}
