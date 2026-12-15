package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.graphics.Color

/** Design inventory. Each named stop also has a deterministic entry for the screenshot runner. */
internal enum class Shelf(val label: String) {
    LIVE("Live exploration"), BROWSE("Home & library"), READ("Read & listen"), LEARN("Look up & revisit"),
    WRITE("Notebook"), PRACTISE("More challenges"), AGENT("Agent tools"), MANAGE("Setup & accounts"),
}

internal enum class Place(val shelf: Shelf, val label: String) {
    IDEAS(Shelf.LIVE, "Live brainstorm"), KINSHIP(Shelf.LIVE, "Focus on a bond"), THREADLINE(Shelf.LIVE, "Evolving timeline"),
    FORK(Shelf.LIVE, "What if?"), CONTRAST(Shelf.LIVE, "Connect two books"), RESEARCH(Shelf.LIVE, "Research consent"),
    FINDINGS(Shelf.LIVE, "Outside perspective"), SIMULATE(Shelf.LIVE, "Interactive model"), CRITIQUE(Shelf.LIVE, "Challenge assumptions"),
    MANUSCRIPT(Shelf.LIVE, "Working draft"), SLIDES(Shelf.LIVE, "Presentation"), LESSON(Shelf.LIVE, "Teach it back"),
    DISCOVERIES(Shelf.LIVE, "Saved discoveries"), NUDGE(Shelf.LIVE, "Suggestion controls"), LIVEVOICE(Shelf.LIVE, "Voice interruption"),
    HANDSET(Shelf.LIVE, "TV and phone"), PROOF(Shelf.LIVE, "Source in context"), UNAVAILABLE(Shelf.LIVE, "Text fallback"),
    ANCHOR_IDEA(Shelf.LIVE, "From the current book"), HOME(Shelf.BROWSE, "Home"), MIX(Shelf.BROWSE, "Curated shelves"), AUDIO(Shelf.BROWSE, "Audiobook detail"),
    PODCAST(Shelf.BROWSE, "Podcast detail"), COLLECTION(Shelf.BROWSE, "Inside a collection"),
    PERSONALIZE(Shelf.BROWSE, "Edit Home"), LIBRARY(Shelf.BROWSE, "Library"), DETAIL(Shelf.BROWSE, "Book detail"),
    FIND(Shelf.BROWSE, "Search & sort"), SCAN(Shelf.BROWSE, "Scan a passage"), AUTHOR(Shelf.BROWSE, "Author"),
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
    CHATS(Shelf.AGENT, "All chats"), MANAGE_CHAT(Shelf.AGENT, "Chat options"), COMPOSE(Shelf.AGENT, "Context & commands"),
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
}

internal val titles = listOf(BOOK, "The Last Light", "Orchard", "A World of Tides", "The Orchid House", "After Rain", "The Watchmaker")
internal val authors = listOf("Mae Linden", "Mae Linden", "Ada Wren", "Cal West", "Inez Hart", "Jo Park", "R. L. Meyers")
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
    var homeDepth by mutableIntStateOf(0)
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
    var privateTask by mutableStateOf<Place?>(null)
    private val roots = setOf(Place.HOME, Place.LIBRARY, Place.BOOKS, Place.CHATS)
    private val tabPaths = mutableMapOf<Place, List<Place>>()
    fun tab(next: Place) {
        if (next == Place.HOME && current == Place.HOME) {
            homeDepth = 0
            choose("homeReset",pick("homeReset")+1)
        }
        val active = path.firstOrNull()
        if (active != null && active in roots && active != next) tabPaths[active] = path.toList()
        path.clear()
        away = false
        path.addAll(if (active == next) listOf(next) else tabPaths[next] ?: listOf(next))
    }
    private val flags = mutableStateMapOf<String, Boolean>()
    private val picks = mutableStateMapOf<String, Int>()
    fun enabled(key: String) = flags[key] == true
    fun toggle(key: String) { flags[key] = !enabled(key) }
    fun pick(key: String) = picks[key] ?: 0
    fun choose(key: String, value: Int) { picks[key] = value }
    fun cycle(key: String, count: Int) = choose(key, (pick(key) + 1) % count)

    var book by mutableIntStateOf(0)
    var chapter by mutableIntStateOf(7)
    var playing by mutableStateOf(false)
    var beat by mutableIntStateOf(0)
    val title get() = titles[book]
    val query = TextFieldState()
    val mentionQuery = TextFieldState()
    val contextQuery = TextFieldState()
    var selecting by mutableStateOf(false)
    var selectedPassage by mutableStateOf(false)
    var previousTitle by mutableStateOf<String?>(null)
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
    val note = TextFieldState(NOTE)
    val noteTitle = TextFieldState("A promise kept")
    val blocks = mutableStateListOf<NoteBlock>()
    var organizing by mutableStateOf(false)
    val attached = mutableStateListOf("Chapter 7 · Selection")
    val selected = mutableStateListOf<Int>()
    val matched = mutableStateListOf<Int>()
    var checked by mutableStateOf(false)
    var hint by mutableStateOf(false)
    var savedRecap by mutableStateOf(false)
    var provider by mutableIntStateOf(0)
    var previousNote by mutableStateOf<String?>(null)
    val linked = mutableStateListOf(0)
    val history = mutableStateListOf("Mara and the key", "The harbour map", "Before chapter seven", "The lesson by the river")
    var thread by mutableIntStateOf(0)

    fun show(next: Place) {
        if (next == Place.ADMIN && !isAdmin) return
        if (next == Place.PROFILE) {
            profileOpen = true
            return
        }
        if (profileOpen) closeMenu()
        listening = false
        away = false
        if (current == next) return
        if (next == Place.HOME) {
            playing = false
            path.clear()
        }
        if (next.shelf == Shelf.PRACTISE && next != Place.GOAL) resetChallenge()
        if (next in path) {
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
        if (away) { away = false; return }
        if (current in listOf(Place.FOCUS, Place.LISTEN, Place.PLAYER, Place.ALONG, Place.PAGE)) {
            playing = false
            show(Place.HOME)
            return
        }
        if (path.isNotEmpty()) path.removeLast()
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
    if (place == Place.MARK) visit(Place.PAGE)
    if (place == Place.PODCAST) journey.volume = 3
    if (place == Place.ADMIN) visit(Place.SETTINGS)
    if (place == Place.SERIES) journey.book = 1
    if (place == Place.AUTHOR) journey.book = 0
    if (place == Place.OUTLINE) {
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
