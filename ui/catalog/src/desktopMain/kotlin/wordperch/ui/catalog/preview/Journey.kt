package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.Color

/** Design inventory. Each named stop also has a deterministic entry for the screenshot runner. */
internal enum class Shelf(val label: String) {
    LIVE("Live exploration"), BROWSE("Home & library"), READ("Read & listen"), LEARN("Look up & revisit"),
    WRITE("Notebook"), PRACTISE("More challenges"), AGENT("Agent tools"), MANAGE("Setup & accounts"),
    PERSONAL("Preferences"),
    OPERATIONS("Administration"),
    ACCOUNT("Account & setup"),
    CATALOG("More library tools"),
}

internal enum class Place(val shelf: Shelf, val label: String) {
    IDEAS(Shelf.LIVE, "Live brainstorm"), KINSHIP(Shelf.LIVE, "Focus on a bond"), THREADLINE(Shelf.LIVE, "Evolving timeline"),
    FORK(Shelf.LIVE, "What if?"), CONTRAST(Shelf.LIVE, "Connect two books"), RESEARCH(Shelf.LIVE, "Research consent"),
    FINDINGS(Shelf.LIVE, "Outside perspective"), SIMULATE(Shelf.LIVE, "Interactive model"), CRITIQUE(Shelf.LIVE, "Challenge assumptions"),
    MANUSCRIPT(Shelf.LIVE, "Working draft"), SLIDES(Shelf.LIVE, "Presentation"), LESSON(Shelf.LIVE, "Teach it back"),
    DISCOVERIES(Shelf.LIVE, "Saved discoveries"), NUDGE(Shelf.LIVE, "Suggestion controls"), LIVEVOICE(Shelf.LIVE, "Voice interruption"),
    HANDSET(Shelf.LIVE, "TV and phone"), PROOF(Shelf.LIVE, "Source in context"), UNAVAILABLE(Shelf.LIVE, "Text fallback"),
    ANCHOR_IDEA(Shelf.LIVE, "From the current book"), HOME(Shelf.BROWSE, "Home"),
    FRESH(Shelf.BROWSE, "Home before first read"), MIX(Shelf.BROWSE, "Curated shelves"), AUDIO(Shelf.BROWSE, "Audiobook detail"),
    PODCAST(Shelf.BROWSE, "Podcast detail"), COLLECTION(Shelf.BROWSE, "Inside a collection"),
    PERSONALIZE(Shelf.BROWSE, "Edit Home"), LIBRARY(Shelf.BROWSE, "Library"), DETAIL(Shelf.BROWSE, "Book detail"),
    FIND(Shelf.BROWSE, "Search"), SCAN(Shelf.BROWSE, "Scan a passage"), AUTHOR(Shelf.BROWSE, "Author"),
    SERIES(Shelf.BROWSE, "Series"), COPIES(Shelf.BROWSE, "Editions"), MATCH(Shelf.BROWSE, "Match copies"),
    MOVE(Shelf.BROWSE, "Carry over notes"), LOAN(Shelf.BROWSE, "Borrow & return"), YEAR(Shelf.BROWSE, "Year in books"),
    PAGE(Shelf.READ, "Page"), FOCUS(Shelf.READ, "Focus"), LISTEN(Shelf.READ, "Listen"),
    ALONG(Shelf.READ, "Read along"), PLAYER(Shelf.READ, "Audiobook"), QUEUE(Shelf.READ, "Chapters"),
    DISPLAY(Shelf.READ, "Display"), SOUND(Shelf.READ, "Narration & music"),
    TIMER(Shelf.READ, "Sleep timer"), WRIST(Shelf.READ, "Watch"), DRIVE(Shelf.READ, "Car"),
    MARK(Shelf.LEARN, "Selected text"), WORD(Shelf.LEARN, "Dictionary"), TRANSLATE(Shelf.LEARN, "Translate"),
    FIGURE(Shelf.LEARN, "Illustration"), XRAY(Shelf.LEARN, "People & objects"),
    MENTIONS(Shelf.LEARN, "Mentions"), END(Shelf.LEARN, "Chapter end"),
    SCOPE(Shelf.LEARN, "Recap options"), EVIDENCE(Shelf.LEARN, "Evidence gap"),
    BOOKS(Shelf.WRITE, "Notebook"), HIGHLIGHTS(Shelf.WRITE, "Highlights"), EDITOR(Shelf.WRITE, "Document"),
    OUTLINE(Shelf.WRITE, "Structured document"), BLOCK(Shelf.WRITE, "Insert a block"), PROPOSE(Shelf.WRITE, "Review AI edits"), CONFLICT(Shelf.WRITE, "Compare drafts"),
    ANCHOR(Shelf.WRITE, "Moved passage"), WORDS(Shelf.WRITE, "Vocabulary"), DUE(Shelf.WRITE, "Due cards"),
    EXPORT(Shelf.WRITE, "Export selection"),
    TRAIN(Shelf.PRACTISE, "Practice"), PAIRS(Shelf.PRACTISE, "Match pairs"), ORDER(Shelf.PRACTISE, "Put in order"),
    BANK(Shelf.PRACTISE, "Word bank"), BOOLEAN(Shelf.PRACTISE, "True or false"),
    LOCATE(Shelf.PRACTISE, "Find the line"), VISUAL(Shelf.PRACTISE, "Image choice"),
    FACT(Shelf.PRACTISE, "Nonfiction"), SPOKEN(Shelf.PRACTISE, "Voice answer"), GOAL(Shelf.PRACTISE, "Practice goals"),
    CHATS(Shelf.AGENT, "Ask"), MANAGE_CHAT(Shelf.AGENT, "Chat options"), COMPOSE(Shelf.AGENT, "Context & commands"),
    TURNS(Shelf.AGENT, "Message versions"), REWRITE(Shelf.AGENT, "Edit question"), RECEIPT(Shelf.AGENT, "Turn usage"),
    COMPARE(Shelf.AGENT, "Compare answers"), ACTIVITY(Shelf.AGENT, "Activity"), TRACE(Shelf.AGENT, "Sources & steps"),
    RECOVER(Shelf.AGENT, "Interrupted answer"), COMMAND(Shelf.AGENT, "Voice action"), AFTER(Shelf.AGENT, "End a call"),
    MODELS(Shelf.AGENT, "Model defaults"), PREFERENCES(Shelf.AGENT, "Composer preferences"),
    WELCOME(Shelf.MANAGE, "Get started"), PROFILE(Shelf.MANAGE, "Profile menu"), ALERTS(Shelf.MANAGE, "Alerts"),
    SETTINGS(Shelf.MANAGE, "Settings"), ADMIN(Shelf.MANAGE, "Administration"), ACCOUNTS(Shelf.MANAGE, "AI accounts"),
    CONNECT(Shelf.MANAGE, "Provider sign-in"), REVOKE(Shelf.MANAGE, "Disconnect"), APPROVAL(Shelf.MANAGE, "Approve once"),
    FAMILY(Shelf.MANAGE, "Household"), SOURCES(Shelf.MANAGE, "Libraries"), INBOX(Shelf.MANAGE, "Import inbox"),
    CORRECT(Shelf.MANAGE, "Review metadata"), SYNC(Shelf.MANAGE, "Sync & offline"),
    SEND(Shelf.MANAGE, "Send to device"), PLUGINS(Shelf.MANAGE, "Extensions"), ACCESS(Shelf.MANAGE, "Language & access"),
    FIX(Shelf.MANAGE, "Setup recovery"),
    READING_PREFS(Shelf.PERSONAL, "Reading"),
    APPEARANCE(Shelf.PERSONAL, "Personalize"),
    TYPEFACE(Shelf.PERSONAL, "Fonts & layout"),
    INTELLIGENCE(Shelf.PERSONAL, "Intelligence"),
    VOICE_PREFS(Shelf.PERSONAL, "Voice & Ask"),
    NOTE_PREFS(Shelf.PERSONAL, "Notes & export"),
    SPOILERS(Shelf.PERSONAL, "X-Ray & spoilers"),
    DEVICES(Shelf.PERSONAL, "Devices"),
    NOTIFICATIONS(Shelf.PERSONAL, "Notifications"),
    SERVER(Shelf.PERSONAL, "Library & server"),
    PRIVACY(Shelf.PERSONAL, "Privacy"),
    LINKS(Shelf.PERSONAL, "Connected accounts"),
    IDENTITY(Shelf.PERSONAL, "Account"),
    ABOUT(Shelf.PERSONAL, "Help & about"),
    STATS(Shelf.PERSONAL, "Your reading"),
    LIBRARIES(Shelf.OPERATIONS, "Library sources"),
    READERS(Shelf.OPERATIONS, "Reader access"),
    AUTH(Shelf.OPERATIONS, "Sign-in methods"),
    AI_POLICY(Shelf.OPERATIONS, "Intelligence policy"),
    HOME_POLICY(Shelf.OPERATIONS, "Home curation"),
    REGISTRY(Shelf.OPERATIONS, "Extensions & registries"),
    FEEDBACK(Shelf.OPERATIONS, "Reader feedback"),
    JOBS(Shelf.OPERATIONS, "Background jobs"),
    KEYS(Shelf.OPERATIONS, "API keys"),
    HOST(Shelf.OPERATIONS, "Server settings"),
    JOIN(Shelf.ACCOUNT, "Connect to server"),
    CLAIM(Shelf.ACCOUNT, "Set up a server"),
    LOGIN(Shelf.ACCOUNT, "Sign in"),
    LINK_LIBRARY(Shelf.ACCOUNT, "Link a library"),
    INVITE(Shelf.ACCOUNT, "Invite a reader"),
    PAIR_DEVICE(Shelf.ACCOUNT, "Pair a display"),
    DEPART(Shelf.ACCOUNT, "Review account changes"),
    AUTH_CODE(Shelf.ACCOUNT, "Approve sign-in"),
    EXPIRED(Shelf.ACCOUNT, "Sign-in expired"),
    BUDGET(Shelf.ACCOUNT, "Plan & limits"),
    TRANSFER(Shelf.ACCOUNT, "Import & export"),
    AUTOMATION(Shelf.ACCOUNT, "Automations"),
    TOKEN(Shelf.ACCOUNT, "App permissions"),
    SYNC_SERVICE(Shelf.ACCOUNT, "Review sharing"),
    OFFLINE(Shelf.ACCOUNT, "Downloaded books"),
    HIDDEN(Shelf.ACCOUNT, "Loan unavailable"),
    UNLINK(Shelf.ACCOUNT, "Separate editions"),
    ENRICH(Shelf.ACCOUNT, "Author & source review"),
    GENRE(Shelf.CATALOG, "Genres & tags"),
    REQUEST(Shelf.CATALOG, "Request a book"),
    BOOK_MENU(Shelf.CATALOG, "Book options"),
    PAGES(Shelf.CATALOG, "Original pages"),
    COMIC(Shelf.CATALOG, "Illustrated reader"),
    SEARCH_BOOK(Shelf.CATALOG, "Search in book"),
    BOOKMARKS(Shelf.CATALOG, "Bookmarks & notes"),
    FINISHED(Shelf.CATALOG, "Book finished"),
    DEBRIEF(Shelf.CATALOG, "Reading reflection"),
    REVISIONS(Shelf.CATALOG, "Note history"),
    SUGGESTIONS(Shelf.CATALOG, "Note suggestions"),
    OUTBOX(Shelf.CATALOG, "Pending notes"),
    QUOTE_CARD(Shelf.CATALOG, "Share a quote"),
    SAVED_VIEW(Shelf.CATALOG, "Saved study"),
    LOADING(Shelf.CATALOG, "Loading library"),
    EMPTY(Shelf.CATALOG, "Empty library"),
}

internal val titles = sampleBooks.map { it.title }
internal val authors = sampleBooks.map { it.author }
internal val hues = listOf(Color(0xffffca7c), Color(0xff8edacf), Color(0xffcbacff), Color(0xffffa7b2))

/** One in-memory workspace across preview frames. No device, storage, account or network capabilities. */
internal class Journey {
    private val path = mutableStateListOf<Place>()
    var profileOpen by mutableStateOf(false)
    var switching by mutableStateOf(false)
    var menuReturn by mutableIntStateOf(0)
    var unread by mutableIntStateOf(2)
    val isAdmin get() = pick("reader") == 0
    val profileName get() = if (isAdmin) "Alex" else "Robin"
    val settingsScroll = androidx.compose.foundation.ScrollState(0)
    val adminScroll = androidx.compose.foundation.ScrollState(0)
    val chatName = TextFieldState()
    var settingsPage by mutableStateOf(Place.READING_PREFS)
    var adminPage by mutableStateOf(Place.ADMIN)
    var confirmation by mutableStateOf<String?>(null)
    val feedback = TextFieldState()
    val searchBook = TextFieldState("river")
    val serverName = TextFieldState("Home library")
    val reflection = TextFieldState()
    var libraryTools by mutableStateOf(false)
    var returnCredit: String? = null
    var revealCast by mutableStateOf(false)
    var authorVisit: AuthorVisit? = null
    var seriesVisit: SeriesVisit? = null
    private val globalSearch = CatalogSearch()
    private val seriesSearch = CatalogSearch(seriesOnly = true)
    var catalogSearch = globalSearch
        private set
    var focusQuery by mutableStateOf(false)
    var returnToSearchButton = false
    fun search(seriesOnly: Boolean = false, focus: Boolean = false, quick: Boolean = false) {
        catalogSearch = if (seriesOnly) seriesSearch else globalSearch
        catalogSearch.origin = current ?: Place.HOME
        catalogSearch.quick = quick && !seriesOnly
        catalogSearch.editing = focus || quick
        catalogSearch.selected = null
        focusQuery = focus || quick
        show(Place.FIND)
    }
    var detailSection by mutableIntStateOf(0)
    val motion = CoverMotion()
    var homeDepth by mutableIntStateOf(0)
    private val shelfPositions = mutableMapOf<String, androidx.compose.foundation.ScrollState>()
    fun shelfScroll(title: String) = shelfPositions.getOrPut(title) { androidx.compose.foundation.ScrollState(0) }
    var volume by mutableIntStateOf(0)
    var episode by mutableIntStateOf(0)
    var collection by mutableIntStateOf(0)
    var listening by mutableStateOf(false)
    fun closeMenu() {
        profileOpen = false
        switching = false
        menuReturn++
    }
    var away by mutableStateOf(false)
    val current get() = if (away) null else path.lastOrNull()
    val visible get() = current != null
    val inAsk get() = path.lastOrNull() == Place.CHATS
    var privateTask by mutableStateOf<Place?>(null)
    private val roots = setOf(Place.HOME, Place.LIBRARY, Place.BOOKS, Place.CHATS)
    private val tabPaths = mutableMapOf<Place, List<Place>>()
    fun tab(next: Place) {
        journal.panel = null
        journal.tvMode = ""
        if (next != Place.BOOKS) journal.desk.stop()
        if (next == Place.BOOKS && current != next) journal.desk.navigator = null
        if (next == Place.BOOKS && current == next) { journal.clearTrail(); journal.reset(); journal.focus = false; journal.sources = false }
        motion.restore = null
        returnToSearchButton = false
        if (next == Place.HOME && current == Place.HOME) {
            homeDepth = 0
            choose("homeReset",pick("homeReset")+1)
        }
        val active = path.lastOrNull { it in roots }
        if (active != null && active != next) tabPaths[active] = path.dropWhile { it != active }
        path.clear()
        away = false
        path.addAll(if (active == next) listOf(next) else tabPaths[next] ?: listOf(next))
    }
    private val flags = mutableStateMapOf<String, Boolean>()
    private val picks = mutableStateMapOf<String, Int>()
    fun enabled(key: String) = flags[key] == true
    fun toggle(key: String) { flags[key] = !enabled(key) }
    fun pick(key: String) = picks[key] ?: 0
    fun choose(key: String, value: Int) {
        if (key == "reader" && value != pick(key)) {
            globalSearch.resetPrivate()
            seriesSearch.resetPrivate()
        }
        picks[key] = value
    }
    fun cycle(key: String, count: Int) = choose(key, (pick(key) + 1) % count)

    var book by mutableIntStateOf(0)
    // Looking up a book is independent of reading it. Every book keeps its own place.
    private val inProgress = mutableStateListOf(0, 1, 3, northLine[2])
    private val completed = mutableStateListOf(northLine[0], northLine[1])
    private val positions = mutableStateMapOf(0 to 7)
    private val beats = mutableStateMapOf(northLine[2] to 5)
    fun finished(id: Int) = id in completed
    fun markRead(id: Int): Int {
        val index = inProgress.indexOf(id)
        inProgress.remove(id)
        if (!finished(id)) completed.add(id)
        return index
    }
    fun undoRead(id: Int, index: Int) {
        completed.remove(id)
        if (index >= 0 && id !in inProgress) inProgress.add(index.coerceAtMost(inProgress.size), id)
    }
    fun progress(id: Int): Int = when {
        finished(id) -> 100
        !started(id) -> 0
        id == 0 -> crossingProgress(chapterOf(id))
        else -> ((beats[id] ?: 0) * 100 / excerpts[id].split(" ").lastIndex.coerceAtLeast(1)).coerceIn(0, 99)
    }
    val lastRead get() = inProgress.firstOrNull()
    val alsoReading get() = inProgress.drop(1)
    fun started(id: Int) = id in inProgress
    fun chapterOf(id: Int) = positions[id] ?: 1
    fun startFresh() {
        inProgress.clear()
        completed.clear()
        positions.clear()
        beats.clear()
    }
    var chapter: Int
        get() = chapterOf(book)
        set(value) { positions[book] = value }
    var playing by mutableStateOf(false)
    var beat: Int
        get() = beats[book] ?: 0
        set(value) { beats[book] = value }
    var wordsPerMinute by mutableIntStateOf(350)
    var choosingMode by mutableStateOf(false)
    var adjustingSpeed by mutableStateOf(false)
    var returnMode by mutableStateOf(Place.PAGE)
    fun pauseReader() {
        choosingMode = false
        adjustingSpeed = false
        playing = false
    }
    val title get() = titles[book]
    val query = TextFieldState()
    val mentionQuery = TextFieldState()
    val contextQuery = TextFieldState()
    var selecting by mutableStateOf(false)
    val journal = Journal()
    val fromOutsideNotebook get() = current == Place.EDITOR &&
        path.getOrNull(path.lastIndex - 1) in readingPlaces + listOf(Place.FIND, Place.MARK, Place.HIGHLIGHTS, Place.EXPORT)
    var pendingProvider by mutableIntStateOf(-1)
    var savedScope by mutableIntStateOf(0)
    var savedDepth by mutableIntStateOf(0)
    var savedAngle by mutableIntStateOf(0)
    fun rememberRecap() {
        savedScope = pick("scope")
        savedDepth = pick("depth")
        savedAngle = pick("angle")
    }
    val libraryQuery = TextFieldState()
    val chatQuery = TextFieldState()
    val excerpt = TextFieldState("Why did Mara trust Jory?")
    val blocks get() = journal.current.parts
    var organizing by mutableStateOf(false)
    val attached = mutableStateListOf("Chapter 7 · Selection")
    val selected = mutableStateListOf<Int>()
    val matched = mutableStateListOf<Int>()
    var checked by mutableStateOf(false)
    var hint by mutableStateOf(false)
    var savedRecap by mutableStateOf(false)
    var provider by mutableIntStateOf(0)
    val linked = mutableStateListOf(0)
    val history = mutableStateListOf("Mara and the key", "The harbour map", "Before chapter seven",
        "The lesson by the river", "Jory’s promise", "Time and the tide lines")
    val sessions = mutableStateMapOf(
        4 to ChatSnapshot(Topic.KEY, "What did Jory do to earn Mara’s trust?"),
        5 to ChatSnapshot(Topic.MAP, "How does Mara know how much time is left?")
    )
    fun session(index: Int) = sessions[index] ?: ChatSnapshot(Topic.entries.getOrElse(index) { Topic.KEY })
    var recentThread by mutableIntStateOf(-1)
    var thread by mutableIntStateOf(0)

    fun selectSection(page: Place) {
        if (page.adminOnly && !isAdmin) return
        confirmation = null
        if (page.adminOnly) adminPage = page else settingsPage = page
        if (current?.shelf in listOf(Shelf.OPERATIONS, Shelf.PERSONAL)) path.removeLast()
        if (page != Place.ADMIN && current != page) path.add(page)
    }

    fun show(next: Place) {
        libraryTools = false
        if (next in listOf(Place.DETAIL, Place.AUDIO, Place.PODCAST) && current != next) {
            detailSection = 0
            returnCredit = null
        }
        if (next.adminOnly && !isAdmin) return
        confirmation = null
        if (current in readingPlaces && next != current) {
            returnMode = checkNotNull(current)
            pauseReader()
        }
        if (next.shelf == Shelf.PERSONAL) settingsPage = next
        if (next.shelf == Shelf.OPERATIONS) adminPage = next
        if (next == Place.SETTINGS) settingsPage = Place.READING_PREFS
        if (next == Place.ADMIN) adminPage = Place.ADMIN
        if (next == Place.PROFILE) {
            profileOpen = true
            return
        }
        if (profileOpen) closeMenu()
        listening = false
        away = false
        if (current == next) return
        motion.restore = null
        returnToSearchButton = false
        if (next in readingPlaces && book != lastRead) {
            if (completed.remove(book)) {
                positions.remove(book)
                beats.remove(book)
            }
            inProgress.remove(book)
            inProgress.add(0, book)
        }
        if (next == Place.HOME) {
            if (current in readingPlaces) homeDepth = 0
            playing = false
            path.clear()
        }
        if (next.shelf == Shelf.PRACTISE && next != Place.GOAL) resetChallenge()
        if (next == Place.AUTHOR) {
            val previous = authorVisit
            if (next in path && previous != null && previous.name == authors[book]) {
                book = previous.origin
                returnCredit = previous.credit
            } else authorVisit = AuthorVisit(book, returnCredit)
        }
        if (next == Place.SERIES) {
            val name = checkNotNull(sampleBooks[book].series)
            val previous = seriesVisit?.takeIf { next in path }
            if (previous?.name != name) seriesVisit = SeriesVisit(name, previous?.origin ?: book)
            book = checkNotNull(seriesVisit).origin
        }
        if ((current == Place.AUTHOR || current == Place.SERIES) && next == Place.DETAIL) {
            // Preserve the open catalogue, including a search or a particular series.
            path.add(next)
        } else if (next in path) {
            while (path.last() != next) path.removeLast()
        } else path.add(next)
    }

    fun resetChallenge() {
        selected.clear()
        matched.clear()
        checked = false
        hint = false
    }

    fun back() {
        if (detailSection != 0 && current in listOf(Place.DETAIL, Place.AUDIO, Place.PODCAST)) {
            detailSection = 0
            return
        }
        if (current == Place.FIND && catalogSearch.back()) return
        if (current == Place.AUTHOR && authorVisit?.back() == true) return
        if (libraryTools) { libraryTools = false; return }
        if (choosingMode) { choosingMode = false; return }
        if (adjustingSpeed) { adjustingSpeed = false; return }
        if (confirmation != null) { confirmation = null; return }
        if (away) { away = false; return }
        if (current in listOf(Place.FOCUS, Place.LISTEN, Place.PLAYER, Place.ALONG, Place.PAGE)) {
            playing = false
            show(Place.HOME)
            return
        }
        if (path.isNotEmpty()) {
            val left = path.removeLast()
            motion.returnFrom(left, current, book, volume)
            returnToSearchButton = left == Place.FIND && !catalogSearch.seriesOnly
            if (current == Place.SERIES || left == Place.SERIES && current == Place.DETAIL) {
                seriesVisit?.let { book = it.origin }
            } else if (current == Place.AUTHOR || left == Place.AUTHOR) authorVisit?.let {
                book = it.origin
                returnCredit = it.credit
            }
            if (left.shelf == Shelf.PERSONAL && current == Place.SETTINGS) settingsPage = Place.READING_PREFS
            if (left.shelf == Shelf.OPERATIONS && current == Place.ADMIN) adminPage = Place.ADMIN
        }
    }
}

internal fun Conversation.visit(next: Place) {
    panel = null
    typing = false
    journey.selecting = false
    journey.show(next)
}

internal fun Conversation.discuss(next: Topic? = null) {
    journey.away = journey.visible && next != Topic.QUIZ && next != Topic.RECAP
    open(next)
}

internal fun sampleAt(place: Place) = Conversation(Scene.ASK).apply {
    visit(Place.HOME)
    if (place == Place.FRESH) {
        journey.startFresh()
        return@apply
    }
    if (place == Place.MARK) visit(Place.PAGE)
    if (place == Place.PODCAST) journey.volume = 3
    if (place.shelf == Shelf.PERSONAL) visit(Place.SETTINGS)
    if (place.adminOnly) visit(Place.SETTINGS)
    if (place.shelf == Shelf.OPERATIONS) visit(Place.ADMIN)
    if (place == Place.AUTH_CODE || place == Place.EXPIRED) journey.provider = 4
    if (place == Place.UNLINK) journey.toggle("Group these copies")
    if (place == Place.SERIES) journey.book = northLine[2]
    if (place == Place.AUTHOR) journey.book = 0
    if (place == Place.OUTLINE) {
        journey.blocks.clear()
        journey.blocks.addAll(listOf("Heading","Checklist","Link to character","Table").map(::NoteBlock))
        journey.organizing = true
    }
    if (place == Place.COMPOSE) journey.attached.add("Note · Trust")
    if (place == Place.CHATS) journey.toggle("Pin 0")
    if (place == Place.REVOKE) { journey.pendingProvider = 0; journey.linked.clear() }
    if (place == Place.SYNC) journey.toggle("Keep offline")
    if (place == Place.APPROVAL) link = PhoneLink.CONNECTED
    if (place.shelf == Shelf.LIVE) {
        visit(Place.PAGE)
        brainstorm(place)
        if (place == Place.HANDSET) lab.paired = true
        if (place == Place.DISCOVERIES) lab.seed()
    } else visit(place)
}


internal fun Conversation.goToTab(tab: Panel) {
    panel = null
    journey.tab(when (tab) {
        Panel.HOME -> Place.HOME
        Panel.LIBRARY -> Place.LIBRARY
        Panel.NOTE -> Place.BOOKS
        else -> Place.CHATS
    })
}

internal fun Conversation.endPersonalView() {
    link = PhoneLink.OFF
    journey.privateTask = null
    study.close()
    visit(Place.HOME)
}

internal fun Conversation.previewRecap(saved: Boolean = false) {
    val j = journey
    val scope = if (saved) j.savedScope else j.pick("scope")
    val depth = if (saved) j.savedDepth else j.pick("depth")
    val angle = if (saved) j.savedAngle else j.pick("angle")
    when {
        scope == 2 -> study.show(StudyPage.MOMENTS, 2)
        angle != 0 -> study.show(StudyPage.LIFE, angle - 1)
        depth == 1 -> study.show(StudyPage.RECAP)
        else -> study.show(StudyPage.MOMENTS, if (scope == 0) 1 else 0)
    }
}
