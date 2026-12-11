package wordperch.ui.screens

import androidx.compose.ui.layout.positionInRoot
import androidx.compose.foundation.border
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.customActions
import androidx.compose.foundation.focusable
import androidx.compose.ui.layout.onGloballyPositioned
import kotlinx.coroutines.flow.takeWhile
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import kotlinx.coroutines.withTimeoutOrNull
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import wordperch.client.BlockDescriptor
import kotlinx.coroutines.delay
import wordperch.client.Checkpoint
import wordperch.client.DisplayBookDetail
import wordperch.client.ReadingManifest
import wordperch.client.ReaderNote
import wordperch.client.ReaderBookmark
import wordperch.client.ReaderBookmarkInput
import wordperch.client.ReaderNoteInput
import wordperch.client.SaveResult
import wordperch.client.SectionInfo
import wordperch.client.WordPerchClient
import wordperch.client.KeyValueStore
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpBanner
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpIconButton
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpPage
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.kit.wpGlassSource

private class TouchBook(
    val edition: String,
    val manifest: ReadingManifest,
    val checkpoint: Checkpoint?,
    /** Chapter numbers and reading times; the reader still works without them. */
    val detail: DisplayBookDetail?,
    /** Read from this device's saved copy, without the server. */
    val offline: Boolean = false,
)

/** Where a block sits in the book: its chapter, the share read, and time left in the chapter and in the book. */
private class Place(val section: SectionInfo?, val fraction: Float, val minutesLeft: Int?, val bookMinutesLeft: Int? = null)

/** Book geometry from the section list: each section's start in the whole text. */
private class BookMap(detail: DisplayBookDetail?) {
    val sections = detail?.sections.orEmpty().sortedBy { it.index }
    private val starts = HashMap<String, Long>()
    val total: Long
    init {
        var at = 0L
        for (s in sections) { starts[s.href] = at; at += s.length }
        total = at
    }
    val chapters = sections.filter { it.chapter != null }
    fun section(href: String) = sections.firstOrNull { it.href == href }
    fun place(block: BlockDescriptor?, index: Int, count: Int): Place {
        if (block == null) return Place(null, 0f, null)
        val section = section(block.href)
        val start = starts[block.href]
        if (section == null || start == null || total <= 0) return Place(section, index.toFloat() / count.coerceAtLeast(1), null)
        val inSection = (block.start.toFloat() / section.length.coerceAtLeast(1)).coerceIn(0f, 1f)
        val left = if (section.minutes > 0) kotlin.math.ceil(section.minutes * (1 - inSection)).toInt().coerceAtLeast(1) else null
        val after = sections.filter { it.index > section.index }.sumOf { it.minutes }
        val bookLeft = if (left != null || after > 0) (left ?: 0) + after else null
        return Place(section, ((start + block.start).toFloat() / total).coerceIn(0f, 1f), left, bookLeft)
    }
    fun startOf(href: String): Float = ((starts[href] ?: 0L).toFloat() / total.coerceAtLeast(1)).coerceIn(0f, 1f)
}

/** The reader's text size, kept on this device. */
private const val SCALE_KEY = "reader.textScale"
private val scales = listOf(0.85f, 0.92f, 1f, 1.1f, 1.2f, 1.35f, 1.5f)

/** A page colour the reader can choose: the page, its ink, and whether controls over it are dark. */
internal val focusSpeeds = listOf(250, 300, 350, 400, 500, 600)

internal class PageTheme(val id: String, val label: String, val page: Color?, val ink: Color?, val dark: Boolean)

internal val pageThemes = listOf(
    PageTheme("night", "Night", null, null, true),
    PageTheme("graphite", "Graphite", Color(0xFF1F1F21), Color(0xFFD9D6D0), true),
    PageTheme("sepia", "Sepia", Color(0xFFF2E8D5), Color(0xFF4B3A2A), false),
    PageTheme("paper", "Paper", Color(0xFFFAF8F4), Color(0xFF1E1D1B), false),
)

/** The page's display settings, which a book can keep its own of. Focus pace and words stay one per device. */
private val bookLookKeys = listOf("reader.theme", "reader.font", SCALE_KEY, "reader.spacing", "reader.margins", "reader.justify",
    "reader.dropCaps", "reader.layout", "reader.columns")

/**
 * Display settings for one book on this device, falling back to the device's own, which Settings sets.
 * Changes made in a book are that book's; Settings and Welcome (no book) change the device default.
 */
private class BookStore(private val store: KeyValueStore, private val book: String?) : KeyValueStore {
    private fun own(key: String) = if (book != null && key in bookLookKeys) "$key@$book" else null
    override fun get(key: String) = own(key)?.let(store::get) ?: store.get(key)
    override fun put(key: String, value: String) = store.put(own(key) ?: key, value)
    override fun remove(key: String) = store.remove(own(key) ?: key)
    fun hasOwn() = book != null && bookLookKeys.any { store.get("$it@$book") != null }
    /** Makes this book's look every book's: it becomes the default, and the book no longer keeps a copy. */
    fun makeDefault() { if (book != null) for (k in bookLookKeys) store.get("$k@$book")?.let { store.put(k, it); store.remove("$k@$book") } }
    fun forget() { if (book != null) for (k in bookLookKeys) store.remove("$k@$book") }
}

/** How the page is set, kept on this device per book: theme, typeface, size, line spacing, margins and justification. */
internal class ReaderLook(private val device: KeyValueStore, book: String? = null) {
    private val keep = BookStore(device, book)
    private val store: KeyValueStore = keep
    /** Whether this book has a look of its own, apart from the device's default. */
    var ownLook by mutableStateOf(keep.hasOwn()); private set
    var theme by mutableStateOf(pageThemes.firstOrNull { it.id == store.get("reader.theme") } ?: pageThemes[0]); private set
    var serif by mutableStateOf(store.get("reader.font") != "inter"); private set
    var scale by mutableFloatStateOf(store.get(SCALE_KEY)?.toFloatOrNull()?.takeIf { it in 0.5f..2f } ?: 1f); private set
    var spacing by mutableStateOf(store.get("reader.spacing") ?: "normal"); private set
    var margins by mutableStateOf(store.get("reader.margins") ?: "normal"); private set
    var justify by mutableStateOf(store.get("reader.justify") == "on"); private set
    /** Focus reading's pace, in words a minute. */
    var pace by mutableIntStateOf(store.get("reader.focusWpm")?.toIntOrNull()?.takeIf { it in 150..900 } ?: 350); private set

    fun theme(t: PageTheme) { theme = t; keep.put("reader.theme", t.id) ; ownLook = keep.hasOwn() }
    fun serif(on: Boolean) { serif = on; keep.put("reader.font", if (on) "newsreader" else "inter") ; ownLook = keep.hasOwn() }
    fun scale(v: Float) { scale = v; keep.put(SCALE_KEY, v.toString()) ; ownLook = keep.hasOwn() }
    fun spacing(v: String) { spacing = v; keep.put("reader.spacing", v) ; ownLook = keep.hasOwn() }
    fun margins(v: String) { margins = v; keep.put("reader.margins", v) ; ownLook = keep.hasOwn() }
    fun justify(on: Boolean) { justify = on; keep.put("reader.justify", if (on) "on" else "off") ; ownLook = keep.hasOwn() }
    /** A large first letter at each chapter's opening. */
    var dropCaps by mutableStateOf(store.get("reader.dropCaps") != "off"); private set
    fun dropCaps(on: Boolean) { dropCaps = on; keep.put("reader.dropCaps", if (on) "on" else "off") ; ownLook = keep.hasOwn() }
    /** "scroll", or "pages": turned a page (or two side by side) at a time. */
    var layout by mutableStateOf(store.get("reader.layout") ?: "scroll"); private set
    fun layout(v: String) { layout = v; keep.put("reader.layout", v) ; ownLook = keep.hasOwn() }
    /** In pages, one page at a time or two side by side on a wide screen. */
    var columns by mutableIntStateOf(store.get("reader.columns")?.toIntOrNull()?.takeIf { it in 1..2 } ?: 2); private set
    // Brightness and holding the screen upright belong to the device and the room, not the book: one per device.
    /** The screen's brightness while reading, or null to match the device. */
    var brightness by mutableStateOf(device.get("reader.brightness")?.toFloatOrNull()?.takeIf { it in 0.05f..1f }); private set
    fun brightness(v: Float?) { brightness = v; if (v == null) device.remove("reader.brightness") else device.put("reader.brightness", v.toString()) }
    var portrait by mutableStateOf(device.get("reader.portrait") == "on"); private set
    fun portrait(on: Boolean) { portrait = on; device.put("reader.portrait", if (on) "on" else "off") }
    fun columns(v: Int) { columns = v; keep.put("reader.columns", v.toString()) ; ownLook = keep.hasOwn() }
    fun pace(v: Int) { pace = v.coerceAtMost(top); keep.put("reader.focusWpm", pace.toString()) }
    /** Accessibility: the fastest Focus may go, so a pace control never runs past it. */
    var top by mutableIntStateOf(store.get("reader.focusTop")?.toIntOrNull()?.takeIf { it in focusSpeeds } ?: focusSpeeds.last()); private set
    fun top(v: Int) { top = v; keep.put("reader.focusTop", v.toString()); if (pace > v) pace(v) }
    /** The Focus paces up to the top speed. */
    val speeds: List<Int> get() = focusSpeeds.filter { it <= top }
    /** How many words Focus shows at once, and whether it lingers at commas and full stops. */
    var focusWords by mutableIntStateOf(store.get("reader.focusWords")?.toIntOrNull()?.takeIf { it in 1..3 } ?: 1); private set
    var focusPause by mutableStateOf(store.get("reader.focusPause") != "off"); private set
    fun focusWords(v: Int) { focusWords = v; keep.put("reader.focusWords", v.toString()) }
    fun focusPause(on: Boolean) { focusPause = on; keep.put("reader.focusPause", if (on) "on" else "off") }

    /** Every book on this device now looks like this one. */
    fun useForEveryBook() { keep.makeDefault(); ownLook = false }
    /** This book goes back to the device's default look. */
    fun useDefault() { keep.forget(); ownLook = false; reload() }
    private fun reload() {
        theme = pageThemes.firstOrNull { it.id == store.get("reader.theme") } ?: pageThemes[0]
        serif = store.get("reader.font") != "inter"
        scale = store.get(SCALE_KEY)?.toFloatOrNull()?.takeIf { it in 0.5f..2f } ?: 1f
        spacing = store.get("reader.spacing") ?: "normal"
        margins = store.get("reader.margins") ?: "normal"
        justify = store.get("reader.justify") == "on"
        dropCaps = store.get("reader.dropCaps") != "off"
        layout = store.get("reader.layout") ?: "scroll"
        columns = store.get("reader.columns")?.toIntOrNull()?.takeIf { it in 1..2 } ?: 2
    }

    fun lineHeight(base: Float) = base * when (spacing) { "compact" -> 0.88f; "relaxed" -> 1.14f; else -> 1f }
}

/** Reads the server's verified text blocks and keeps the position in step with other devices. */
@Composable
internal fun TouchReader(model: AppModel, route: Route.Reader) {
    val client = model.client ?: return
    val opened = rememberLoad(route.id, client) {
        try {
            val copy = client.prepare(route.id)
            val detail = runCatching { client.bookDetail(route.id) }.getOrNull()
            TouchBook(copy.editionId, client.manifest(copy.editionId), client.progress(copy.editionId), detail)
        } catch (e: kotlinx.coroutines.CancellationException) {
            throw e
        } catch (e: Throwable) {
            // Without the server, a book saved on this device opens from its own copy, at the place last read here.
            val saved = model.saved.book(route.id) ?: throw e
            TouchBook(saved.editionId, saved.manifest, saved.place, saved.detail, offline = true)
        }
    }
    val look = remember(route.id) { ReaderLook(model.platform.store, route.id) }
    // While the book is open the screen takes the reader's brightness and, on a phone, stays upright if asked.
    DisposableEffect(look.brightness) {
        if (model.platform.canSetBrightness) model.platform.screenBrightness(look.brightness)
        onDispose { if (model.platform.canSetBrightness) model.platform.screenBrightness(null) }
    }
    DisposableEffect(look.portrait) {
        if (model.platform.canLockPortrait) model.platform.lockPortrait(look.portrait)
        onDispose { if (model.platform.canLockPortrait) model.platform.lockPortrait(false) }
    }
    val theme = look.theme
    WpPage(if (theme.dark) wordperch.ui.tokens.Mode.DARK else wordperch.ui.tokens.Mode.PAPER, theme.page, theme.ink) {
    // Night keeps the book's artwork faintly behind the page; the other themes are a plain sheet.
    if (theme.page == null) Backdrop(model, route.id, quiet = true) else Box(Modifier.fillMaxSize().background(theme.page))
    when (val st = opened.state) {
        Load.Loading -> Column(Modifier.fillMaxSize()) {
            TopBar(model, route.title, null, panel = false, onType = null)
            Box(Modifier.padding(horizontal = wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
        }
        is Load.Failed -> Column(Modifier.fillMaxSize()) {
            TopBar(model, route.title, null, panel = false, onType = null)
            Failed(model, st, opened.retry, Modifier.fillMaxWidth())
        }
        is Load.Ready -> TouchPages(model, client, route.id, route.title.ifBlank { st.value.detail?.book?.title.orEmpty() }, st.value, look,
            route.href.takeIf { route !in model.jumpsDone }, route.placing, onReadOn = { model.jumpsDone += route })
    }
    }
}

@Composable
private fun Tool(icon: WpIcon, label: String, onClick: () -> Unit, on: Boolean = false) {
    val i = rememberInteraction()
    val size = if (wp.isPhone) 36.dp else 44.dp
    Box(
        Modifier.semantics { contentDescription = label }.wpTap(i, onClick).size(size).clip(CircleShape)
            .background(if (on) wp.colors.control else Color.Transparent),
        contentAlignment = Alignment.Center,
    ) { WpIconView(icon, 20f, wp.colors.text1) }
}

/** Back, the book and chapter, and the reading tools; a solid panel while the controls are up. */
@Composable
private fun TopBar(model: AppModel, title: String, chapter: String?, panel: Boolean, onType: (() -> Unit)?, onTitle: (() -> Unit)? = null, extra: @Composable () -> Unit = {}) {
    val c = wp.colors
    val tablet = !wp.isPhone
    Row(
        // While reading, the page fades out under the bar so scrolled text never runs into the back button.
        Modifier.fillMaxWidth()
            .background(if (panel) SolidColor(c.canvas.copy(alpha = 0.95f)) else Brush.verticalGradient(0.7f to c.canvas, 1f to c.canvas.copy(alpha = 0f)))
            .padding(start = if (tablet) 32.dp else 14.dp, end = if (tablet) 32.dp else 14.dp, top = 4.dp, bottom = 14.dp).height(52.dp),
        horizontalArrangement = Arrangement.spacedBy(if (tablet) 14.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Tool(WpIcons.chevronLeft, "Back", { model.back() })
        // The title opens the book's page.
        val about = rememberInteraction()
        Column(Modifier.weight(1f).then(if (onTitle != null) Modifier.semantics { contentDescription = "About $title" }.wpTap(about, onTitle) else Modifier)) {
            WpText(title, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            chapter?.let { WpText(it, if (tablet) 13f else 12f, c.text3, maxLines = 1) }
        }
        extra()
        onType?.let { Tool(WpIcons.type, "Display", it) }
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun TouchPages(model: AppModel, client: WordPerchClient, bookId: String, title: String, book: TouchBook, look: ReaderLook, jump: String? = null,
    placingNote: String? = null, onReadOn: () -> Unit = {}) {
    val c = wp.colors
    // A book's note, opened from its number in the text.
    var footnote by remember { mutableStateOf<OpenNote?>(null) }
    // Closing a note gives focus back to the paragraph that holds its number.
    fun closeNote() { val back = footnote?.back; footnote = null; back?.let { r -> runCatching { r.requestFocus() } } }
    val blocks = book.manifest.blocks
    val map = remember(book) { BookMap(book.detail) }
    val start = remember(book) {
        // A jump is a section, or "section#offset" for a passage such as a note's.
        jump?.let { j ->
            val h = j.substringBefore('#'); val at = j.substringAfter('#', "").toIntOrNull()
            blocks.indexOfFirst { it.href == h && (at == null || (at >= it.start && at < it.end)) }.takeIf { it >= 0 }
        }
            ?: book.checkpoint?.let { cp ->
                // A place saved by another device can fall between two blocks here; it opens at the block before it.
                val here = blocks.indices.filter { blocks[it].href == cp.href }
                here.firstOrNull { cp.offset >= blocks[it].start && cp.offset < blocks[it].end }
                    ?: here.lastOrNull { blocks[it].start <= cp.offset } ?: here.firstOrNull()
            }
            ?: 0
    }
    // The character it opens at, inside that block: a note's passage or the saved place.
    val startOffset = remember(book) {
        val b = blocks.getOrNull(start)
        val wanted = jump?.substringAfter('#', "")?.toIntOrNull() ?: book.checkpoint?.takeIf { jump == null && it.href == b?.href }?.offset
        if (b == null || wanted == null) -1 else wanted.coerceIn(b.start, maxOf(b.start, b.end - 1))
    }
    val list = rememberLazyListState(start)
    val texts = remember(book) { mutableStateMapOf<String, String>() }
    // Where each paragraph of a laid-out block sits: its first character and its top, in pixels down the block.
    val tops = remember(book) { mutableStateMapOf<String, List<Pair<Int, Int>>>() }
    // The first character on the page in Pages, as the page reports it.
    var pageTop by remember(book) { mutableIntStateOf(startOffset) }
    var pageEnd by remember(book) { mutableIntStateOf(-1) }
    // A place to bring onto the screen once its block is laid out: a block and a character in it.
    var aim by remember(book) { mutableStateOf<Pair<Int, Int>?>(if (startOffset >= 0) start to startOffset else null) }
    var revision by remember(book) { mutableIntStateOf(book.checkpoint?.revision ?: 0) }
    var moved by remember(book) { mutableStateOf<Checkpoint?>(null) }
    val scope = rememberCoroutineScope()
    val reader = (model.session as? Session.Reader)?.profile?.id
    // The place (block and paragraph) this device last saved or jumped to; only the reader's own reading saves anew.
    var settled by remember(book) { mutableStateOf(start to startOffset) }
    val tourPanel = remember { model.tourPanel.also { model.tourPanel = null } }
    // A person picked in Search opens in X-Ray, counted up to the reader's place as always.
    val xrayStart = remember { model.openXrayOn.also { model.openXrayOn = null } }
    // Listen and Focus open on their own; other panels open over the controls.
    var controls by remember { mutableStateOf(xrayStart != null || tourPanel != null && tourPanel !in setOf("listen", "focus", "note", "word")) }
    var sheet by remember { mutableStateOf(tourPanel?.takeIf { it != "controls" } ?: xrayStart?.let { "xray" }) }
    // The quote being shared, once the reader has been found to have read up to it.
    var sharing by remember { mutableStateOf<SharedQuote?>(null) }
    // Where the reader was before jumping with the contents or the scrubber, to go back to.
    var returnTo by remember(book) { mutableStateOf<Int?>(null) }

    // The reader's highlights and notes in this book, and the paragraph a long press picked.
    val notes = remember(book) { androidx.compose.runtime.mutableStateListOf<ReaderNote>() }
    LaunchedEffect(book) {
        val mine = runCatching { client.notes(bookId).notes }.getOrNull()
        notes.clear(); notes.addAll(model.waitingNotes.over(bookId, mine.orEmpty()))
        // Notes kept on this device go to the server while the book is open, once it answers.
        while (true) { delay(30_000); model.sendWaitingNotes() }
    }
    /** Shows [note] in place of any earlier copy of it. */
    fun put(note: ReaderNote) { notes.removeAll { it.id == note.id }; notes.add(note) }
    // A note to put on the passage the reader long-presses next, and how many notes a new file of the book lost the passage of.
    // A note another device changed while this one edited it: theirs, and the words this device kept.
    var clash by remember(book) { mutableStateOf<Pair<ReaderNote, String>?>(null) }
    var placing by remember(book) { mutableStateOf(placingNote) }
    // The chapter just finished, while its debrief is on offer.
    var ended by remember(book) { mutableStateOf<Int?>(null) }
    LaunchedEffect(ended) { if (ended != null) { delay(15_000); ended = null } }
    var toPlace by remember(book) { mutableIntStateOf(0) }
    var laterPlace by remember(book) { mutableStateOf(false) }
    LaunchedEffect(book) { if (placing == null) toPlace = runCatching { client.noteReviews(bookId).size }.getOrDefault(0) }
    /**
     * Saves a new note. When the server can't be reached it's kept on this device and sent later;
     * when the server turns it down, the reader is told and nothing closes.
     */
    fun addNote(input: ReaderNoteInput, saved: String?, done: () -> Unit) {
        val note = input.copy(id = input.id ?: operationUuid())
        scope.launch {
            runCatching { client.addNote(bookId, note) }
                .onSuccess { put(it); done(); saved?.let { m -> model.notice = m } }
                .onFailure { e ->
                    if (!worthRetrying(e)) { model.notice = "Couldn't save your note. ${failure(e).message}"; return@onFailure }
                    model.waitingNotes.add(bookId, note)
                    put(model.waitingNotes.over(bookId, emptyList()).first { it.id == note.id })
                    done()
                    model.notice = "Saved on this device. It goes to your server once it's back."
                }
        }
    }
    fun changeNote(old: ReaderNote, body: String, done: () -> Unit) {
        scope.launch {
            val waiting = model.waitingNotes.waiting.any { it.id == old.id }
            val result = if (waiting) null else runCatching { client.changeNote(old.id, body, old.revision) }
            val e = result?.exceptionOrNull()
            when {
                result?.isSuccess == true -> { put(result.getOrThrow()); done() }
                // Another device changed it since: show theirs beside these words, and keep these until the reader chooses.
                e is wordperch.client.ApiException && e.code == "note_changed" -> {
                    val theirs = runCatching { client.notes(bookId).notes.firstOrNull { it.id == old.id } }.getOrNull()
                    if (theirs != null) { put(theirs); clash = theirs to body; done() }
                    else model.notice = "Couldn't save your note. It changed on another device; open it again."
                }
                result == null || worthRetrying(result.exceptionOrNull()!!) -> {
                    model.waitingNotes.change(bookId, old.id, body); put(old.copy(body = body)); done()
                    if (result != null) model.notice = "Saved on this device. It goes to your server once it's back."
                }
                else -> model.notice = "Couldn't save your note. ${failure(result.exceptionOrNull()!!).message}"
            }
        }
    }
    fun removeNote(old: ReaderNote, done: () -> Unit) {
        scope.launch {
            val waiting = model.waitingNotes.waiting.any { it.id == old.id }
            val result = if (waiting) null else runCatching { client.deleteNote(old.id) }
            when {
                result?.isSuccess == true -> { notes.removeAll { it.id == old.id }; done() }
                result == null || worthRetrying(result.exceptionOrNull()!!) -> {
                    model.waitingNotes.delete(bookId, old.id); notes.removeAll { it.id == old.id }; done()
                    if (result != null) model.notice = "Removed on this device. Your server catches up once it's back."
                }
                else -> model.notice = "Couldn't remove it. ${failure(result.exceptionOrNull()!!).message}"
            }
        }
    }
    var picked by remember { mutableStateOf<Passage?>(null) }
    // The word a long press landed on, for Define, Translate and In this book so far.
    var word by remember { mutableStateOf<PickedWord?>(null) }
    // Words for Search in book to start with, as X-Ray's All mentions gives it.
    var findWords by remember { mutableStateOf("") }
    // The reader's bookmarks in this book, kept on their server.
    val marks = remember(book) { androidx.compose.runtime.mutableStateListOf<ReaderBookmark>() }
    LaunchedEffect(book) { runCatching { client.bookmarks(bookId) }.onSuccess { marks.clear(); marks.addAll(it) } }
    // A tour that asks for the note sheet opens it on the second paragraph where the reader is.
    if (tourPanel == "note") LaunchedEffect(texts[blocks.getOrNull(start)?.id]) {
        val block = blocks.getOrNull(start) ?: return@LaunchedEffect
        val text = texts[block.id] ?: return@LaunchedEffect
        if (picked == null) picked = paragraphs(block, text).let { it.getOrNull(1) ?: it.firstOrNull() }
    }
    // A tour that asks for the word sheet picks the first long word of that paragraph.
    if (tourPanel == "word") LaunchedEffect(texts[blocks.getOrNull(start)?.id]) {
        val block = blocks.getOrNull(start) ?: return@LaunchedEffect
        val text = texts[block.id] ?: return@LaunchedEffect
        val p = paragraphs(block, text).let { it.getOrNull(1) ?: it.firstOrNull() } ?: return@LaunchedEffect
        val at = Regex("\\p{L}{7,}").find(p.text)?.range?.first ?: return@LaunchedEffect
        if (word == null) { picked = p; word = pickWord(p, at) }
    }

    // Back (or Escape) closes an open sheet, then the controls, before leaving the book.
    DisposableEffect(book) {
        model.backStep = {
            when {
                footnote != null -> { closeNote(); true }
                word != null && sheet == "word" -> { word = null; picked = null; sheet = null; true }
                picked != null -> { picked = null; word = null; sheet = null; true }
                sheet != null -> { sheet = null; true }
                controls -> { controls = false; true }
                else -> false
            }
        }
        onDispose { model.backStep = null }
    }

    // Each chapter's headings, notes and pictures, fetched as the chapter comes into view.
    val markup = remember(book) { mutableStateMapOf<String, List<wordperch.client.ReadingMark>>() }
    val asked = remember(book) { HashSet<String>() }
    suspend fun loadMarkup(href: String) {
        if (!asked.add(href)) return
        runCatching { client.markup(book.edition, href).marks }.onSuccess { markup[href] = it }.onFailure { asked.remove(href) }
    }

    // Pages mode keeps its own place; scrolling keeps it in the list.
    val paged = look.layout == "pages" && !wp.isTv
    var pageAt by remember(book) { mutableIntStateOf(start) }
    fun at() = if (paged) pageAt else list.firstVisibleItemIndex
    /** The first character of the paragraph at the top of the screen (Pages: the page's first line). */
    fun offsetAt(): Int {
        val b = blocks.getOrNull(at()) ?: return 0
        if (paged) return pageTop.takeIf { it in b.start until b.end } ?: b.start
        val down = list.firstVisibleItemScrollOffset
        return tops[b.id]?.lastOrNull { it.second <= down + 8 }?.first ?: b.start
    }
    val current by remember(book) { derivedStateOf { at() } }
    val place = map.place(blocks.getOrNull(current), current, blocks.size)
    val chapterLabel = place.section?.chapter?.let { "Chapter $it" }

    fun go(index: Int, remember: Boolean, offset: Int = -1) {
        if (index !in blocks.indices) return
        if (remember) returnTo = current
        settled = index to (if (offset >= 0) offset else blocks[index].start)
        if (offset >= 0) aim = index to offset
        if (paged) pageAt = index else if (offset < 0) scope.launch { list.scrollToItem(index) }
    }

    // Unloaded blocks are shorter than their text, so the list may settle above the saved block.
    // Once that block's text is in, go to it.
    LaunchedEffect(book) {
        if (startOffset >= 0) return@LaunchedEffect // The aim below brings the exact paragraph in.
        val id = blocks.getOrNull(start)?.id ?: return@LaunchedEffect
        snapshotFlow { texts.containsKey(id) }.first { it }
        list.scrollToItem(start)
    }
    // A place inside a block: once the block's paragraphs are laid out, scroll down to the one holding it.
    LaunchedEffect(aim, paged) {
        val (index, offset) = aim ?: return@LaunchedEffect
        if (paged) return@LaunchedEffect
        val id = blocks.getOrNull(index)?.id ?: return@LaunchedEffect
        // Bring the block in first, so its paragraphs are laid out where they are now.
        if (list.firstVisibleItemIndex != index) list.scrollToItem(index)
        val laid = withTimeoutOrNull(8_000) { snapshotFlow { tops[id] }.first { !it.isNullOrEmpty() } }
        var y = laid?.lastOrNull { it.first <= offset }?.second ?: 0
        list.scrollToItem(index, y)
        // Paragraphs settle as fonts, notes and figures arrive; follow them for a moment unless the reader scrolls.
        withTimeoutOrNull(1_500) {
            snapshotFlow { tops[id] }
                .takeWhile { list.firstVisibleItemIndex == index && list.firstVisibleItemScrollOffset == y }
                .collect { now ->
                    val again = now?.lastOrNull { it.first <= offset }?.second ?: return@collect
                    if (again != y) { y = again; list.scrollToItem(index, y) }
                }
        }
        aim = null
    }

    /** The block a saved place falls in, or -1. */
    fun blockOf(href: String, offset: Int) = blocks.indexOfFirst { it.href == href && offset >= it.start && offset < it.end }
    /**
     * The block a place saved elsewhere falls in. Another device counts places its own way (the TV by
     * paragraph), so one between two blocks here belongs to the block before it.
     */
    fun nearestBlock(href: String, offset: Int): Int {
        blockOf(href, offset).takeIf { it >= 0 }?.let { return it }
        val here = blocks.indices.filter { blocks[it].href == href }
        return here.lastOrNull { blocks[it].start <= offset } ?: here.firstOrNull() ?: -1
    }
    /** Where what this screen shows ends: the page's last line in Pages, the last paragraph mostly in view when scrolling. */
    fun endAt(): Int {
        val b = blocks.getOrNull(at()) ?: return 0
        if (paged) return pageEnd.takeIf { it > pageTop } ?: b.end
        val info = list.layoutInfo
        val bottom = list.firstVisibleItemScrollOffset + (info.viewportEndOffset - info.viewportStartOffset) * 4 / 5
        return tops[b.id]?.firstOrNull { it.second >= bottom }?.first ?: b.end
    }
    /** Whether a place saved elsewhere is past what this screen shows, so going there would move the reader on. */
    fun isAhead(cp: Checkpoint): Boolean {
        val here = blocks.getOrNull(at()) ?: return false
        if (cp.href == here.href) return cp.offset >= endAt()
        return nearestBlock(cp.href, cp.offset) > at()
    }

    // What the reader reads, as it is read, so answers and search reach only as far as that.
    val tracker = remember(book, reader) {
        if (reader == null) null else ReadingTracker(readingReports(client, book.edition, display = false) { revision })
    }
    LaunchedEffect(tracker) {
        val t = tracker ?: return@LaunchedEffect
        while (true) { delay(2_500); t.step() }
    }
    DisposableEffect(tracker) { onDispose { tracker?.let { t -> model.later { t.close() } } } }

    /**
     * Saves the place at block [index]. When another device saved first, the reader is asked only if that
     * device is further on; if it is behind, this place wins and is saved over it.
     */
    suspend fun save(index: Int, again: Boolean = true, offset: Int = blocks.getOrNull(index)?.start ?: 0) {
        val block = blocks.getOrNull(index) ?: return
        val at = offset.coerceIn(block.start, maxOf(block.start, block.end - 1))
        // A saved copy keeps the place here too, so it opens there without the server.
        // A saved copy keeps the place too, marked unsent until the server takes it, so a place read without the
        // server is sent once it's back (AppModel.sendWaitingNotes).
        val keep = model.saved.has(bookId)
        val here = Checkpoint(block.href, at, revision)
        if (reader == null) { if (keep) model.saved.place(bookId, here, unsent = true); return }
        tracker?.beforeSave()
        val result = runCatching { client.saveProgress(book.edition, reader, block.href, at, revision, model.platform.deviceName) }.getOrNull()
        if (keep) model.saved.place(bookId, (result as? SaveResult.Saved)?.checkpoint ?: here, unsent = result == null)
        when (result) {
            is SaveResult.Saved -> { revision = result.checkpoint.revision; tracker?.afterSave() }
            is SaveResult.Moved -> {
                revision = result.current?.revision ?: revision
                val other = result.current
                if (other != null && isAhead(other)) moved = other
                else if (again) save(index, again = false, offset = at)
            }
            null -> Unit
        }
    }
    val saving = rememberCoroutineScope()

    // Another device reading on (the TV, a tablet) is noticed while this one sits open, not only when it saves.
    LaunchedEffect(book, reader) {
        if (reader == null) return@LaunchedEffect
        while (true) {
            delay(20_000)
            if (moved != null) continue
            val there = runCatching { client.progress(book.edition) }.getOrNull() ?: continue
            if (there.revision > revision && aim == null && isAhead(there)) moved = there
        }
    }

    LaunchedEffect(tracker, paged) {
        val t = tracker ?: return@LaunchedEffect
        if (paged) return@LaunchedEffect
        snapshotFlow { list.layoutInfo.let { info -> info.visibleItemsInfo.map { Triple(it.index, it.offset, it.size) } to info.viewportEndOffset } }
            .collect { (items, viewEnd) -> seenInList(blocks, items, viewEnd)?.let { (h, a, b) -> t.seen(h, a, b) } }
    }

    LaunchedEffect(book) {
        // Reading on from one chapter into the next offers that chapter's debrief.
        var lastChapter: Int? = null
        snapshotFlow { at() to offsetAt() }.distinctUntilChanged().debounce(1200).collect { here ->
            if (here == settled || aim != null) return@collect
            val chapter = blocks.getOrNull(here.first)?.let { map.section(it.href)?.chapter }
            val was = lastChapter
            if (chapter != null) lastChapter = chapter
            // Only when there is something in it: a chapter not yet counted as read has nothing to look back on.
            if (was != null && chapter == was + 1 && returnTo == null && placing == null &&
                runCatching { client.chapterDebrief(bookId, was).moments.isNotEmpty() }.getOrDefault(false)) ended = was
            // Reading on from where it opened: from now on this reader is at the saved place.
            if (settled != null && jump != null) onReadOn()
            settled = here
            save(here.first, offset = here.second)
        }
    }

    val phone = wp.isPhone
    val size = wp.sizes.typeReadingSize * look.scale
    val side = when (look.margins) { "narrow" -> if (phone) 16.dp else 24.dp; "wide" -> if (phone) 40.dp else 72.dp; else -> if (phone) 26.dp else 40.dp }
    val measure = when (look.margins) { "narrow" -> 760.dp; "wide" -> 520.dp; else -> if (phone) 680.dp else 600.dp }
    // Ctrl+F (Cmd+F) searches the book, since a browser's own find can't see text drawn on a canvas.
    DisposableEffect(book) {
        model.onFind = { sheet = "find"; controls = false }
        onDispose { model.onFind = null }
    }
    /** A long press: puts a note that lost its place here, or opens the word or note sheet. */
    fun hold(passage: Passage, at: Int?) {
        val id = placing
        if (id != null) {
            saving.launch {
                runCatching { client.placeNote(id, wordperch.client.NotePlace(passage.href, passage.start, passage.end)) }
                    .onSuccess { put(it); placing = null; model.notice = "Your note is on this passage now."; model.back() }
                    .onFailure { model.notice = "Couldn't move the note. ${failure(it).message}" }
            }
            return
        }
        picked = passage; controls = false
        word = at?.let { pickWord(passage, it) }
        sheet = if (word != null) "word" else "note"
    }
    val glass = wordperch.ui.kit.rememberWpGlass()
    androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass) {
    Box(Modifier.fillMaxSize()) {
        // The page is recorded, with its own background and Night's faint artwork, for the glass controls over it.
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(look.theme.page ?: c.canvas)) {
            if (look.theme.page == null) Backdrop(model, bookId, quiet = true)
        if (paged) PagedView(client, book.edition, blocks, texts, markup, ::loadMarkup, look, size, side, measure, pageAt, { pageAt = it },
            marked = { h, a, b -> notes.filter { it.placement == null && it.href == h && it.start < b && it.end > a }.map { maxOf(it.start, a) until minOf(it.end, b) } },
            onTap = { controls = !controls; sheet = null },
            onHold = { passage, at -> hold(passage, at) },
            onNote = { footnote = it; controls = false }, onSeen = { h, a, b -> pageTop = a; pageEnd = b; tracker?.seen(h, a, b) },
            aim = aim?.takeIf { paged }, onAimed = { aim = null }) {
            Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
                WpText("The end of $title", 15f, c.text3, align = TextAlign.Center)
                WpButton("I finished it", { model.open(Route.Finished(bookId, title)) }, icon = WpIcons.check, lifted = true)
            }
        } else LazyColumn(
            state = list,
            modifier = Modifier.fillMaxSize().pointerInput(Unit) { detectTapGestures { controls = !controls; sheet = null } },
            contentPadding = PaddingValues(start = side, end = side, top = 58.dp, bottom = 96.dp),
            verticalArrangement = Arrangement.spacedBy((size * if (phone) 0.9f else 0.82f).dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            itemsIndexed(blocks, key = { _, b -> b.id }) { _, block ->
                Box(Modifier.widthIn(max = measure)) {
                    val text = @Composable {
                        LaunchedEffect(block.href) { loadMarkup(block.href) }
                        BlockText(client, book.edition, block, texts, size, look, (size * if (phone) 0.9f else 0.82f).dp,
                            onTops = { tops[block.id] = it }, marks = markup[block.href], onNote = { footnote = it; controls = false },
                            marked = { a, b -> notes.filter { it.placement == null && it.href == block.href && it.start < b && it.end > a }.map { maxOf(it.start, a) until minOf(it.end, b) } },
                            onTap = { controls = !controls; sheet = null },
                            onHold = { passage, at -> hold(passage, at) })
                    }
                    // In a browser, words can be selected with the mouse and copied, as on any web page.
                    if (wp.device == wordperch.ui.tokens.Device.WEB) androidx.compose.foundation.text.selection.SelectionContainer { text() } else text()
                }
            }
            // The end of the book: a way to say it's finished.
            if (blocks.isNotEmpty()) item(key = "the-end") {
                Column(Modifier.widthIn(max = measure).fillMaxWidth().padding(top = 40.dp, bottom = 40.dp),
                    horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(14.dp)) {
                    WpText("The end of $title", 15f, c.text3, align = TextAlign.Center)
                    WpButton("I finished it", { model.open(Route.Finished(bookId, title)) }, icon = WpIcons.check, lifted = true)
                }
            }
        }
        }

        // A bookmark marks the paragraph at the top of the screen; on a marked page it takes the mark away.
        val top = blocks.getOrNull(current)
        val here = top?.let { b -> marks.firstOrNull { it.href == b.href && it.offset >= b.start && it.offset < b.end } }
        fun toggleMark() {
            if (top == null) return
            scope.launch {
                if (here != null) runCatching { client.deleteBookmark(here.id) }
                    .onSuccess { marks.removeAll { it.id == here.id }; model.notice = "Bookmark removed." }
                    .onFailure { model.notice = "Couldn't remove the bookmark. ${failure(it).message}" }
                else {
                    val words = texts[top.id]?.replace(Regex("\\s+"), " ")?.trim()?.take(140)?.ifBlank { null } ?: chapterLabel ?: title
                    runCatching { client.addBookmark(bookId, ReaderBookmarkInput(top.href, top.start, words)) }
                        .onSuccess { saved -> marks.removeAll { it.id == saved.id }; marks.add(saved); model.notice = "Bookmarked. It's in Contents, under Bookmarks." }
                        .onFailure { model.notice = "Couldn't add the bookmark. ${failure(it).message}" }
                }
            }
        }
        // The top bar while reading; with the controls up, the control layer has its own.
        if (!controls) Box(Modifier.align(Alignment.TopCenter)) {
            TopBar(model, title, chapterLabel, panel = controls, onType = { sheet = if (sheet == "type") null else "type" },
                onTitle = { model.open(Route.Book(bookId, title)) }) {
                if (!phone || controls) Tool(WpIcons.search, "Search in book", { findWords = ""; sheet = if (sheet == "find") null else "find" }, on = sheet == "find")
                if (!phone || controls) Tool(WpIcons.list, "Contents", { sheet = if (sheet == "contents") null else "contents" }, on = sheet == "contents")
                if (top != null && (!phone || controls)) Tool(WpIcons.bookmark, if (here != null) "Remove bookmark" else "Bookmark this page", ::toggleMark, on = here != null)
            }
        }

        if (controls) {
            ReaderControlLayer(ReadMode.PAGE, title, chapterLabel, onBack = { model.back() },
                onMode = { m -> controls = false; sheet = when (m) { ReadMode.FOCUS -> "focus"; ReadMode.LISTEN -> "listen"; ReadMode.PAGE -> null } },
                fraction = place.fraction, ticks = map.chapters.drop(1).map { map.startOf(it.href) },
                leftLabel = "${(place.fraction * 100).toInt()}% of the book", rightLabel = timeLeft(place),
                onScrub = { fraction ->
                    // Land on the chapter under the finger, at its start.
                    val target = map.chapters.lastOrNull { map.startOf(it.href) <= fraction } ?: map.chapters.firstOrNull()
                    target?.let { s -> blocks.indexOfFirst { it.href == s.href }.takeIf { it >= 0 }?.let { go(it, remember = true) } }
                },
                settings = pageMenu(look) { sheet = "type"; controls = false },
                actions = listOf(
                    PageAction(WpIcons.list, "Contents") { sheet = "contents" },
                    PageAction(WpIcons.mic, "Ask") { model.ask(bookId = model.currentBookId(blocks), title = title) },
                ),
                more = listOfNotNull(
                    MenuRow("Search in book", icon = WpIcons.search) { findWords = ""; sheet = "find"; controls = false },
                    top?.let { MenuRow(if (here != null) "Remove bookmark" else "Bookmark this page", icon = WpIcons.bookmark, onClick = ::toggleMark) },
                    MenuRow("X-Ray", icon = WpIcons.sparkles) { sheet = "xray" },
                    MenuRow("Notebook", icon = WpIcons.notebookPen) { model.tab("notebook") },
                    model.currentBookId(blocks)?.let { id -> MenuRow("About the book", icon = WpIcons.book) { model.open(Route.Book(id, title)) } },
                ))
        } else {
            QuietFooter(place, Modifier.align(Alignment.BottomCenter))
        }

        returnTo?.let { back ->
            val where = map.place(blocks.getOrNull(back), back, blocks.size).section?.chapter?.let { "Back to Chapter $it" } ?: "Back to where you were"
            Box(Modifier.align(Alignment.Center).offset(y = 180.dp)) {
                WpButton(where, { returnTo = null; go(back, remember = false) }, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, compact = true)
            }
        }

        footnote?.let { note -> NotePopover(note, ::closeNote) }
        when (sheet) {
            "share" -> sharing?.let { q ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.Center)) {
                    ShareQuoteSheet(model, bookId, q) { sheet = null; sharing = null; picked = null }
                }
            }
            "type" -> Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                DisplaySheet(look, model.platform)
            }
            "note" -> picked?.let { passage ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.Center)) {
                    val existing = notes.firstOrNull { it.href == passage.href && it.start < passage.end && it.end > passage.start }
                    val people by produceState(emptyList<String>(), bookId) {
                        value = runCatching { client.xray(bookId, "book", null, null, null).entries.filter { it.kind == "person" }.map { it.name } }.getOrDefault(emptyList())
                    }
                    NoteSheet(existing?.quote ?: passage.text, existing, map.section(passage.href)?.chapter, people = people,
                        tags = notes.flatMap { wordperch.client.noteTags(it.body) }.distinct(),
                        onSave = { body ->
                            val close = { sheet = null; picked = null }
                            if (existing != null) changeNote(existing, body, close)
                            else addNote(ReaderNoteInput(passage.href, passage.start, passage.end, passage.text.take(4000), body, map.section(passage.href)?.chapter), null, close)
                        },
                        onDelete = existing?.let { n -> { removeNote(n) { sheet = null; picked = null } } },
                        onClose = { sheet = null; picked = null; word = null },
                        onShare = {
                            val words = (existing?.quote ?: passage.text).trim()
                            // Only a passage the reader has read can be shared (F-18), so a quote never spoils it for anyone.
                            scope.launch {
                                val read = runCatching { client.reach(book.edition) }.getOrNull()
                                if (!reachedTo(blocks, read, current, passage.href, passage.end)) {
                                    model.notice = "You can share this once you've read up to it."
                                    return@launch
                                }
                                sharing = SharedQuote(words, title, book.detail?.book?.author, map.section(passage.href)?.chapter)
                                sheet = "share"
                            }
                        })
                }
            }
            "word" -> word?.let { w ->
                Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.Center)) {
                    val existing = picked?.let { p -> notes.firstOrNull { it.href == p.href && it.start < p.end && it.end > p.start } }
                    WordSheet(model, client, bookId, title, w,
                        highlightLabel = when { existing == null -> "Highlight"; existing.body.isBlank() -> "Your highlight"; else -> "Your note" },
                        onHighlight = { sheet = "note" },
                        onSave = { found ->
                            val chapter = map.section(w.href)?.chapter
                            val body = listOfNotNull(found?.definition?.let { d -> found.partOfSpeech?.let { "($it) $d" } ?: d }, "#word").joinToString(" ")
                            addNote(ReaderNoteInput(w.href, w.start, w.end, w.word, body, chapter), "Saved \u201C${w.word}\u201D to your notebook.") {
                                word = null; picked = null; sheet = null
                            }
                        },
                        onJump = { href, offset ->
                            word = null; picked = null; sheet = null
                            blockOf(href, offset).takeIf { it >= 0 }?.let { go(it, remember = true) }
                        })
                }
            }
            "xray" -> Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                // This page is the blocks on screen now.
                val shown = if (paged) listOfNotNull(blocks.getOrNull(current)) else list.layoutInfo.visibleItemsInfo.mapNotNull { blocks.getOrNull(it.index) }
                val top = blocks.getOrNull(current)
                val page = XrayPlace(top?.href, shown.filter { it.href == top?.href }.minOfOrNull { it.start }, shown.filter { it.href == top?.href }.maxOfOrNull { it.end })
                XraySheet(model, client, bookId, title, page, book.detail?.enrichments.orEmpty(), start = xrayStart,
                    onJump = { href, offset ->
                        sheet = null; controls = false
                        (blockOf(href, offset).takeIf { it >= 0 } ?: blocks.indexOfFirst { it.href == href }.takeIf { it >= 0 })?.let { go(it, remember = true) }
                    },
                    onMentions = { name -> findWords = name; sheet = "find" },
                    onSave = { person ->
                        val m = person.moments.firstOrNull() ?: return@XraySheet
                        val about = person.about?.because ?: person.about?.subtitle
                        val body = listOfNotNull(person.name + (about?.let { ": $it" } ?: ""), "#xray").joinToString(" ")
                        addNote(ReaderNoteInput(m.href, m.start, m.end, m.quote.removeSuffix("\u2026"), body, m.chapter), "Saved ${person.name} to your notebook.") {}
                    })
            }
            "listen" -> ReaderListen(model, client, book.edition, bookId, title, blocks, at(), texts,
                chapterOf = { href -> map.section(href)?.chapter?.let { "Chapter $it" } },
                onFocus = { sheet = "focus" }) { reached ->
                sheet = null
                if (reached != at()) go(reached, remember = true)
            }
            "focus" -> FocusReader(client, book.edition, blocks, at(), texts, look, model.platform.screenReaderOn, title.ifBlank { "Focus" }, chapterLabel,
                onMode = { m, reached ->
                    sheet = null
                    if (reached != at()) go(reached, remember = true)
                    sheet = if (m == ReadMode.LISTEN) "listen" else null
                    controls = m == ReadMode.PAGE
                }) { reached ->
                sheet = null
                if (reached != at()) go(reached, remember = true)
            }
            "find" -> Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                ReaderSearchSheet(client, book.edition, blocks, texts, { href -> map.section(href)?.chapter?.let { "Chapter $it" } }, initial = findWords, place = current) { at ->
                    sheet = null; controls = false
                    go(at, remember = true)
                }
            }
            "contents" -> Box(Modifier.align(if (phone) Alignment.BottomCenter else Alignment.TopEnd).padding(top = if (phone) 0.dp else 56.dp, end = if (phone) 0.dp else 24.dp)) {
                ContentsSheet(map, place.section, marks.sortedWith(compareBy({ map.section(it.href)?.index ?: 0 }, { it.offset })),
                    onBookmark = { b ->
                        sheet = null; controls = false
                        blockOf(b.href, b.offset).takeIf { it >= 0 }?.let { go(it, remember = true) }
                    },
                    onRemove = { b -> scope.launch { runCatching { client.deleteBookmark(b.id) }.onSuccess { marks.removeAll { it.id == b.id } } } },
                ) { s ->
                    sheet = null; controls = false
                    blocks.indexOfFirst { it.href == s.href }.takeIf { it >= 0 }?.let { go(it, remember = true) }
                }
            }
        }

        clash?.let { (theirs, mine) ->
            val c = wp.colors
            Column(Modifier.align(Alignment.BottomCenter).padding(start = 16.dp, end = 16.dp, bottom = 96.dp).widthIn(max = 640.dp)
                .clip(RoundedCornerShape(20.dp)).background(c.raised).padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                WpText("This note changed on another device", 17f, c.text1, weight = FontWeight.SemiBold)
                WpText("Now", 13f, c.text3, weight = FontWeight.Medium)
                WpText(theirs.body.ifBlank { "No words, just the highlight." }, 16f, c.text2, maxLines = 5, lineHeight = 1.4f)
                WpText("Your words on this device", 13f, c.text3, weight = FontWeight.Medium)
                WpText(mine.ifBlank { "No words, just the highlight." }, 16f, c.text1, maxLines = 5, lineHeight = 1.4f)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Use mine", { clash = null; changeNote(theirs, mine) {} }, compact = true)
                    WpButton("Keep theirs", { clash = null }, kind = ButtonKind.SECONDARY, compact = true)
                }
            }
        }
        placing?.let { id ->
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 110.dp), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpBanner("Press and hold the paragraph your note belongs to.", icon = WpIcons.notebookPen)
                WpButton("Cancel", { placing = null; model.back() }, kind = ButtonKind.SECONDARY)
            }
        }
        ended?.let { n ->
            if (placing == null && moved == null && clash == null) Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 110.dp),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpBanner("That was Chapter $n.", icon = WpIcons.bookOpen)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Look back", { ended = null; model.open(Route.Debrief(bookId, title, n)) })
                    WpButton("Keep reading", { ended = null }, kind = ButtonKind.SECONDARY)
                }
            }
        }
        if (placing == null && moved == null && ended == null && toPlace > 0 && !laterPlace) {
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 110.dp), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                WpBanner(if (toPlace == 1) "This book's file changed, and 1 note lost its place." else "This book's file changed, and $toPlace notes lost their place.",
                    icon = WpIcons.notebookPen)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Review", { laterPlace = true; model.open(Route.PlaceNotes(bookId, title)) })
                    WpButton("Later", { laterPlace = true }, kind = ButtonKind.SECONDARY)
                }
            }
        }
        moved?.let { cp ->
            Column(Modifier.align(Alignment.BottomCenter).padding(bottom = 110.dp), horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp)) {
                val where = map.section(cp.href)?.chapter?.let { ", in Chapter $it" }.orEmpty()
                WpBanner(cp.savedBy?.let { "$it is further on$where." } ?: "You read further on another device$where.",
                    icon = if (cp.savedBy?.contains("TV", ignoreCase = true) == true) WpIcons.tv else WpIcons.bookOpen)
                Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton("Go there", {
                        val target = nearestBlock(cp.href, cp.offset)
                        moved = null
                        if (target >= 0) go(target, remember = false, offset = cp.offset)
                    })
                    // Staying keeps this device's place as the book's place.
                    WpButton("Stay here", { moved = null; saving.launch { save(at(), again = false, offset = offsetAt()) } }, kind = ButtonKind.SECONDARY)
                }
            }
        }
    }
    }
}

/** The book this reader shows, for the controls' link back to its page. */
private fun AppModel.currentBookId(@Suppress("UNUSED_PARAMETER") blocks: List<BlockDescriptor>): String? =
    (stack.lastOrNull() as? Route.Reader)?.id

private fun timeLeft(place: Place) = place.minutesLeft?.let { if (it == 1) "1 min left in chapter" else "$it min left in chapter" }

/** "8 h 40 m left in the book", from the reading times of the chapters still ahead. */
private fun bookLeft(place: Place) = place.bookMinutesLeft?.takeIf { it > 0 }?.let { m ->
    (if (m < 60) "$m min" else if (m % 60 == 0) "${m / 60} h" else "${m / 60} h ${m % 60} m") + " left in the book"
}

@Composable
private fun Track(fraction: Float, modifier: Modifier = Modifier) {
    Box(modifier.fillMaxWidth().height(3.dp).clip(RoundedCornerShape(2.dp)).background(wp.colors.trackOnArt)) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).height(3.dp).clip(RoundedCornerShape(2.dp)).background(wp.colors.position))
    }
}

/** While reading: a thin line for the place in the book, the time left in the chapter and the share read. */
@Composable
private fun QuietFooter(place: Place, modifier: Modifier) {
    val c = wp.colors
    val phone = wp.isPhone
    Column(
        modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Brush.verticalGradient(0f to c.canvas.copy(alpha = 0f), 0.5f to c.canvas))
            .padding(start = if (phone) 26.dp else 32.dp, end = if (phone) 26.dp else 32.dp, top = 24.dp, bottom = if (phone) 20.dp else 16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Track(place.fraction)
        Row(Modifier.fillMaxWidth()) {
            WpText(timeLeft(place) ?: "", 13f, c.text4, maxLines = 1)
            Spacer(Modifier.weight(1f))
            WpText("${(place.fraction * 100).toInt()}%", 13f, c.text4, maxLines = 1)
        }
    }
}

/** The controls a tap brings up: a scrubber marked at each chapter, and the ways out of the page. */
@Composable
private fun ControlsPanel(
    map: BookMap,
    place: Place,
    chapter: String?,
    blocks: List<BlockDescriptor>,
    modifier: Modifier,
    onContents: () -> Unit,
    onBook: () -> Unit,
    onNotebook: () -> Unit,
    onAsk: () -> Unit,
    onScrub: (Float) -> Unit,
    onXray: () -> Unit,
    onFocus: () -> Unit,
    onListen: () -> Unit,
) {
    val c = wp.colors
    var drag by remember { mutableStateOf<Float?>(null) }
    val shown = drag ?: place.fraction
    Column(
        modifier.fillMaxWidth().background(c.canvas).padding(start = 20.dp, end = 20.dp, top = 16.dp, bottom = 20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            BoxWithConstraints(
                Modifier.fillMaxWidth().height(18.dp).semantics { contentDescription = "Place in book"; stateDescription = "${(shown * 100).toInt()} percent" }
                    .pointerInput(map) {
                        detectHorizontalDragGestures(
                            onDragStart = { drag = (it.x / size.width).coerceIn(0f, 1f) },
                            onDragEnd = { drag?.let(onScrub); drag = null },
                            onDragCancel = { drag = null },
                        ) { change, _ -> drag = (change.position.x / size.width).coerceIn(0f, 1f) }
                    }
                    .pointerInput(map) { detectTapGestures { onScrub((it.x / size.width).coerceIn(0f, 1f)) } },
            ) {
                val w = maxWidth
                Track(shown, Modifier.align(Alignment.Center))
                for (s in map.chapters.drop(1)) {
                    Box(Modifier.offset(x = w * map.startOf(s.href), y = 4.dp).width(1.dp).height(10.dp).background(c.text1.copy(alpha = 0.2f)))
                }
                Box(Modifier.offset(x = w * shown - 8.dp, y = 1.dp).size(16.dp).clip(CircleShape).background(c.text1))
            }
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                val total = map.chapters.size
                val label = if (drag != null) {
                    map.chapters.lastOrNull { map.startOf(it.href) <= shown }?.chapter?.let { "Chapter $it" }
                } else chapter
                WpText(listOfNotNull(label, total.takeIf { it > 0 }?.let { "of $it" }).joinToString(" "), 13f, c.textOnArt, weight = FontWeight.SemiBold, maxLines = 1)
                Spacer(Modifier.weight(1f))
                val times = if (wp.isPhone) listOfNotNull(timeLeft(place)) else listOfNotNull(timeLeft(place), bookLeft(place))
                WpText(times.joinToString(", ").ifEmpty { "${(shown * 100).toInt()}%" }, 13f, c.text4, maxLines = 1)
            }
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ControlButton(WpIcons.list, "Contents", onContents, Modifier.weight(1f))
            ControlButton(WpIcons.headphones, "Listen", onListen, Modifier.weight(1f))
            ControlButton(WpIcons.mic, "Ask", onAsk, Modifier.weight(1f))
            ControlButton(WpIcons.sparkles, "X-Ray", onXray, Modifier.weight(1f))
            ControlButton(WpIcons.scanText, "Focus", onFocus, Modifier.weight(1f))
            ControlButton(WpIcons.notebookPen, if (wp.isPhone) "Notes" else "Notebook", onNotebook, Modifier.weight(1f))
            if (!wp.isPhone) ControlButton(WpIcons.book, "About the book", onBook, Modifier.weight(1f))
        }
    }
}

@Composable
private fun ControlButton(icon: WpIcon, label: String, onClick: () -> Unit, modifier: Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Column(
        modifier.wpTap(i, onClick, role = Role.Button).height(62.dp).clip(RoundedCornerShape(16.dp)).background(c.fill1),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
    ) {
        WpIconView(icon, 20f, c.text2)
        WpText(label, 12f, c.text2, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** Focus's compact settings: its pace, how many words at once, lingering at punctuation, and the page's theme. */
@Composable
private fun focusMenu(look: ReaderLook): List<MenuRow> = listOf(
    MenuRow("Speed", "${look.pace} wpm", choices = { look.speeds.map { v -> MenuChoice("$v words a minute", v == look.pace) { look.pace(v) } } }),
    MenuRow("Words at once", look.focusWords.toString(), choices = { (1..3).map { v -> MenuChoice(if (v == 1) "One" else if (v == 2) "Two" else "Three", v == look.focusWords) { look.focusWords(v) } } }),
    MenuRow("Pause at punctuation", if (look.focusPause) "On" else "Off", choices = {
        listOf(MenuChoice("On", look.focusPause) { look.focusPause(true) }, MenuChoice("Off", !look.focusPause) { look.focusPause(false) })
    }),
    MenuRow("Theme", look.theme.label, choices = { pageThemes.map { t -> MenuChoice(t.label, t.id == look.theme.id) { look.theme(t) } } }),
)

/** Page mode's compact settings: the look of the page, each row showing its value; rarer ones are in the full Display sheet. */
@Composable
private fun pageMenu(look: ReaderLook, onMore: () -> Unit): List<MenuRow> {
    fun pct(v: Float) = "${kotlin.math.round(v * 100).toInt()}%"
    return listOf(
        MenuRow("Theme", look.theme.label, choices = { pageThemes.map { t -> MenuChoice(t.label, t.id == look.theme.id) { look.theme(t) } } }),
        MenuRow("Text size", pct(look.scale), choices = { scales.map { v -> MenuChoice(pct(v), kotlin.math.abs(v - look.scale) < 0.001f) { look.scale(v) } } }),
        MenuRow("Typeface", if (look.serif) "Newsreader" else "Inter", choices = {
            listOf(MenuChoice("Newsreader", look.serif) { look.serif(true) }, MenuChoice("Inter", !look.serif) { look.serif(false) })
        }),
        MenuRow("Layout", look.spacing.replaceFirstChar { it.uppercase() }, choices = {
            listOf(MenuChoice("Line spacing", header = true)) +
                listOf("compact" to "Compact", "normal" to "Normal", "relaxed" to "Relaxed").map { (k, l) -> MenuChoice(l, look.spacing == k) { look.spacing(k) } } +
                MenuChoice("Margins", header = true) +
                listOf("narrow" to "Narrow", "normal" to "Normal", "wide" to "Wide").map { (k, l) -> MenuChoice(l, look.margins == k) { look.margins(k) } } +
                MenuChoice("Alignment", header = true) +
                listOf(MenuChoice("Left", !look.justify) { look.justify(false) }, MenuChoice("Justified", look.justify) { look.justify(true) }) +
                MenuChoice("First letter", header = true) +
                listOf(MenuChoice("Large", look.dropCaps) { look.dropCaps(true) }, MenuChoice("Plain", !look.dropCaps) { look.dropCaps(false) })
        }),
        MenuRow("Pages or scroll", if (look.layout == "pages") "Pages" else "Scroll", choices = {
            listOf(MenuChoice("Scroll", look.layout == "scroll") { look.layout("scroll") }, MenuChoice("Pages", look.layout == "pages") { look.layout("pages") })
        }),
        MenuRow("More display settings", onClick = onMore),
    )
}

/** Display: the page's theme, typeface, size, spacing, margins and justification, as the prototype's sheet. */
@Composable
private fun DisplaySheet(look: ReaderLook, platform: Platform) {
    val c = wp.colors
    val at = scales.indexOfFirst { it >= look.scale - 0.001f }.takeIf { it >= 0 } ?: scales.lastIndex
    // The rows scroll inside a sheet that leaves the page in view, and the last one clears the system's bar.
    WpSheet("Display", Modifier.then(if (wp.isPhone) Modifier.fillMaxWidth().heightIn(max = 640.dp) else Modifier.width(400.dp).heightIn(max = 680.dp))) {
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())
            .windowInsetsPadding(androidx.compose.foundation.layout.WindowInsets.navigationBars.only(androidx.compose.foundation.layout.WindowInsetsSides.Bottom)),
            verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                for (t in pageThemes) ThemeSwatch(t, t.id == look.theme.id, Modifier.weight(1f)) { look.theme(t) }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                WpButton("Smaller", { scales.getOrNull(at - 1)?.let(look::scale) }, kind = ButtonKind.SECONDARY, icon = WpIcons.minus, enabled = at > 0, compact = true)
                WpText("${(scales[at] * 100).toInt()}%", 15f, c.text2, Modifier.weight(1f), maxLines = 1, align = androidx.compose.ui.text.style.TextAlign.Center)
                WpButton("Larger", { scales.getOrNull(at + 1)?.let(look::scale) }, kind = ButtonKind.SECONDARY, icon = WpIcons.plus, enabled = at < scales.lastIndex, compact = true)
            }
            Choice("Typeface", listOf("serif" to "Newsreader", "sans" to "Inter"), if (look.serif) "serif" else "sans") { look.serif(it == "serif") }
            Choice("Line spacing", listOf("compact" to "Compact", "normal" to "Normal", "relaxed" to "Relaxed"), look.spacing, look::spacing)
            Choice("Margins", listOf("narrow" to "Narrow", "normal" to "Normal", "wide" to "Wide"), look.margins, look::margins)
            Choice("Alignment", listOf("left" to "Left", "justify" to "Justified"), if (look.justify) "justify" else "left") { look.justify(it == "justify") }
            Choice("First letter", listOf("large" to "Large", "plain" to "Plain"), if (look.dropCaps) "large" else "plain") { look.dropCaps(it == "large") }
            Choice("Layout", listOf("scroll" to "Scroll", "pages" to "Pages"), look.layout, look::layout)
            if (look.layout == "pages" && !wp.isPhone) Choice("Pages", listOf("1" to "One", "2" to "Two side by side"), look.columns.toString()) { look.columns(it.toInt()) }
            BookLookNote(look)
            // Brightness and turning belong to the device and the room, so they apply in every book.
            if (platform.canSetBrightness || platform.canLockPortrait) {
                androidx.compose.foundation.layout.Spacer(Modifier.fillMaxWidth().height(1.dp).background(wp.colors.hairline))
                if (platform.canSetBrightness) Brightness(look)
                if (platform.canLockPortrait) Choice("When you turn the phone", listOf("turn" to "The page turns too", "upright" to "It stays upright"),
                    if (look.portrait) "upright" else "turn") { look.portrait(it == "upright") }
                WpText("These apply in every book on this ${if (platform.canLockPortrait) "phone" else "device"}.", 13f, wp.colors.text3, lineHeight = 1.4f)
            }
        }
    }
}

private val brightnessSteps = listOf(0.05f, 0.1f, 0.2f, 0.3f, 0.4f, 0.5f, 0.6f, 0.7f, 0.8f, 0.9f, 1f)

/** The screen's brightness while reading, in steps, or the device's own. */
@Composable
private fun Brightness(look: ReaderLook) {
    val c = wp.colors
    val level = look.brightness
    val at = level?.let { l -> brightnessSteps.indexOfFirst { it >= l - 0.001f }.takeIf { it >= 0 } ?: brightnessSteps.lastIndex }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText("Brightness", 13f, c.text3, weight = FontWeight.SemiBold, maxLines = 1)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpButton("Dimmer", { look.brightness(brightnessSteps[((at ?: 6) - 1).coerceAtLeast(0)]) }, kind = ButtonKind.SECONDARY,
                icon = WpIcons.minus, enabled = at != 0, compact = true)
            WpText(if (at == null) "Device" else "${(brightnessSteps[at] * 100).toInt()}%", 15f, c.text2, Modifier.weight(1f), maxLines = 1,
                align = androidx.compose.ui.text.style.TextAlign.Center)
            WpButton("Brighter", { look.brightness(brightnessSteps[((at ?: 4) + 1).coerceAtMost(brightnessSteps.lastIndex)]) }, kind = ButtonKind.SECONDARY,
                icon = WpIcons.plus, enabled = at != brightnessSteps.lastIndex, compact = true)
        }
        if (level != null) WpButton("Match the device", { look.brightness(null) }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED, compact = true)
    }
}

@Composable
private fun Choice(label: String, options: List<Pair<String, String>>, value: String, onPick: (String) -> Unit) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(label, 13f, wp.colors.text3, weight = FontWeight.SemiBold, maxLines = 1)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for ((id, name) in options) wordperch.ui.kit.WpChip(name, id == value, { onPick(id) })
        }
    }
}

/** A page colour as a small page with "Aa" on it, outlined when chosen. */
@Composable
private fun ThemeSwatch(t: PageTheme, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val page = t.page ?: Color(0xFF0B0B0C)
    val ink = t.ink ?: Color(0xFFE8E6E3)
    Column(modifier.semantics { contentDescription = "${t.label} theme"; if (on) stateDescription = "Chosen" }.wpTap(i, onClick, role = Role.Button),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Box(Modifier.fillMaxWidth().height(52.dp).clip(RoundedCornerShape(12.dp)).background(if (on) c.text1 else c.hairline).padding(if (on) 2.dp else 1.dp)
            .clip(RoundedCornerShape(11.dp)).background(page), contentAlignment = Alignment.Center) {
            WpText("Aa", 20f, ink, book = true, maxLines = 1)
        }
        WpText(t.label, 12f, if (on) c.text1 else c.text3, weight = if (on) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1)
    }
}

/** Highlight a paragraph, or write about it; an existing note can be changed or removed. */
@Composable
private fun NoteSheet(
    quote: String, existing: ReaderNote?, chapter: Int?, onSave: (String) -> Unit, onDelete: (() -> Unit)?, onClose: () -> Unit,
    onShare: (() -> Unit)? = null, people: List<String> = emptyList(), tags: List<String> = emptyList(),
) {
    val c = wp.colors
    val words = androidx.compose.foundation.text.input.rememberTextFieldState(existing?.body.orEmpty())
    WpSheet(if (existing == null) "Highlight" else if (existing.body.isBlank()) "Your highlight" else "Your note",
        Modifier.then(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.width(480.dp))) {
        Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(Modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
                Box(Modifier.width(2.dp).fillMaxHeight().background(c.text4))
                WpText(quote.ifEmpty { "This passage" }, 16f, c.text2, Modifier.padding(start = 12.dp), book = true, italic = true, maxLines = 5, lineHeight = 24f / 16f)
            }
            chapter?.let { WpText("Chapter $it", 13f, c.text3, maxLines = 1) }
            val typing = remember { FocusRequester() }
            wordperch.ui.kit.WpField(words, "Add your thoughts (optional)", Modifier.fillMaxWidth().focusRequester(typing), icon = null, lines = 6, autoFocus = wp.device == wordperch.ui.tokens.Device.WEB)
            // @ offers the people met so far, and # the tags already used.
            val hint = noteSuggestion(words.text.toString(), words.selection.end, people, tags)
            if (hint != null) Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                hint.choices.forEach { choice ->
                    WpChip(choice, false, {
                        words.edit {
                            replace(hint.from, hint.to, "$choice ")
                            selection = androidx.compose.ui.text.TextRange(hint.from + choice.length + 1)
                        }
                        // Back to the words, so the reader carries on typing after the name or tag.
                        runCatching { typing.requestFocus() }
                    })
                }
            } else if (people.isNotEmpty() || tags.isNotEmpty())
                WpText("Type @ for someone you've met, # to tag.", 13f, c.text3, maxLines = 1)
            // Remove and Share sit on their own row, so Cancel and Save always have room, even on a phone.
            if (onDelete != null || onShare != null) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                onDelete?.let { WpButton("Remove", it, kind = ButtonKind.DIMMED, icon = WpIcons.trash2, compact = true) }
                onShare?.let { WpButton("Share", it, kind = ButtonKind.DIMMED, icon = WpIcons.share, compact = true) }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End), verticalAlignment = Alignment.CenterVertically) {
                WpButton("Cancel", onClose, kind = ButtonKind.SECONDARY, compact = true)
                val body = words.text.toString().trim()
                WpButton(if (existing == null && body.isEmpty()) "Highlight" else "Save note", { onSave(body) }, icon = WpIcons.highlighter, compact = true)
            }
        }
    }
}

/** Focus: one word at a time at the reader's pace, from where they are; closing returns to where it stopped. */
@Composable
private fun FocusReader(
    client: WordPerchClient, edition: String, blocks: List<BlockDescriptor>, from: Int, texts: MutableMap<String, String>, look: ReaderLook,
    sentences: Boolean, book: String, chapter: String?, onMode: (ReadMode, Int) -> Unit, onClose: (Int) -> Unit,
) {
    val c = wp.colors
    var at by remember { mutableIntStateOf(from) }
    var word by remember { mutableIntStateOf(0) }
    var playing by remember { mutableStateOf(true) }
    val speeds = look.speeds
    val wpm = look.pace
    val words = produceState<List<String>?>(null, at) {
        value = null
        val block = blocks.getOrNull(at) ?: return@produceState
        val text = texts[block.id] ?: runCatching { client.block(edition, block.id).text }.getOrNull()?.also { texts[block.id] = it }
        value = text?.split(Regex("\\s+"))?.filter { it.isNotBlank() }.orEmpty()
    }.value
    LaunchedEffect(playing, words, wpm) {
        val list = words ?: return@LaunchedEffect
        while (playing) {
            if (word >= list.size) {
                if (at + 1 >= blocks.size) { playing = false; break }
                at += 1; word = 0; break
            }
            // With a screen reader on, a sentence at a time, so it is read whole rather than word by word.
            val step = if (sentences) sentenceSpan(list, word) else look.focusWords
            val w = list.subList(word, (word + step).coerceAtMost(list.size)).last()
            // Linger on long words and at the ends of sentences, as a reader does, unless the reader turned it off.
            val bare = w.trimEnd('\'', '"', '’', '”', ')')
            val pause = if (!look.focusPause) 1.0 else when { bare.endsWith('.') || bare.endsWith('?') || bare.endsWith('!') -> 2.0; bare.endsWith(',') || bare.endsWith(';') -> 1.5; w.length > 8 -> 1.3; else -> 1.0 }
            kotlinx.coroutines.delay((60_000.0 / wpm * step * pause).toLong())
            word += step
        }
    }
    val list = words.orEmpty()
    val n = word.coerceIn(0, (list.size - 1).coerceAtLeast(0))
    val shownWords = if (sentences) sentenceSpan(list, n) else look.focusWords
    val current = if (shownWords == 1) list.getOrNull(n).orEmpty() else list.subList(n, (n + shownWords).coerceAtMost(list.size)).joinToString(" ")
    // Sentence edges, for the paused context line and for swiping a sentence back or ahead.
    val ends = { w: String -> w.trimEnd('\'', '"', '’', '”', ')').let { it.endsWith('.') || it.endsWith('?') || it.endsWith('!') } }
    fun sentenceStart(i: Int): Int { var a = i.coerceIn(0, (list.size - 1).coerceAtLeast(0)); while (a > 0 && !ends(list[a - 1])) a--; return a }
    fun sentenceEnd(i: Int): Int { var b = i.coerceIn(0, (list.size - 1).coerceAtLeast(0)); while (b < list.size - 1 && !ends(list[b])) b++; return b }
    fun back() { val a = sentenceStart(n); word = if (n - a < 3 && a > 0) sentenceStart(a - 1) else a }
    fun ahead() { word = (sentenceEnd(n) + 1).coerceAtMost(list.size) }
    val sentence = remember(list, n) { if (list.isEmpty()) "" else list.subList(sentenceStart(n), sentenceEnd(n) + 1).joinToString(" ").take(220) }
    val shown = if (blocks.isEmpty()) 0f else ((at + (if (list.isEmpty()) 0f else n.toFloat() / list.size)) / blocks.size).coerceIn(0f, 1f)
    val glass = wordperch.ui.kit.rememberWpGlass()
    BoxWithConstraints(Modifier.fillMaxSize().background(c.canvas)
        .pointerInput(list) {
            var dx = 0f
            detectHorizontalDragGestures(onDragStart = { dx = 0f }, onDragEnd = { if (dx < -60f) ahead() else if (dx > 60f) back() }) { _, d -> dx += d }
        }
        .pointerInput(Unit) { detectTapGestures { playing = !playing } }) {
        // A short screen: a phone on its side, where the paused sentence would crowd the word.
        val landscape = maxWidth > maxHeight && maxHeight < 560.dp
        // The anchor: one fixed point the word's focus letter always sits on, a little above the middle in portrait.
        val anchor = androidx.compose.ui.BiasAlignment(0f, if (landscape) -0.08f else -0.14f)
        val base = when { wp.isPhone && !landscape -> 48f; wp.isPhone -> 52f; else -> 64f }
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(c.canvas)) {
        if (sentences) {
            Column(Modifier.align(Alignment.Center).fillMaxWidth().padding(horizontal = 24.dp)) {
                WpText(current, 26f, c.text1, Modifier.fillMaxWidth().semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite },
                    book = true, align = androidx.compose.ui.text.style.TextAlign.Center, lineHeight = 1.45f)
            }
        } else {
            // Ticks, word slot and ticks are all fixed heights, so nothing that changes can move the word.
            Column(Modifier.align(anchor).fillMaxWidth().padding(horizontal = 24.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                Box(Modifier.width(2.dp).height(18.dp).background(c.text4))
                Box(Modifier.fillMaxWidth().height((base * 1.5f).dp), contentAlignment = Alignment.Center) {
                    if (look.focusWords > 1) WpText(current, base * 0.75f, c.text1, Modifier.fillMaxWidth(), weight = FontWeight.Medium, maxLines = 1,
                        align = androidx.compose.ui.text.style.TextAlign.Center)
                    else PinnedWord(current, base)
                }
                Box(Modifier.width(2.dp).height(18.dp).background(c.text4))
            }
        }
        }
        // Paused: the shared control layer fades in around the word, which stays put, with the sentence for context.
        androidx.compose.animation.AnimatedVisibility(!playing, Modifier.fillMaxSize(),
            enter = androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(220)),
            exit = androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(160))) {
            androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass) {
                ReaderControlLayer(ReadMode.FOCUS, book, chapter, onBack = { onClose(at) }, onMode = { m -> if (m != ReadMode.FOCUS) onMode(m, at) },
                    fraction = shown, ticks = emptyList(), leftLabel = "${(shown * 100).toInt()}% of the book", rightLabel = null,
                    onScrub = { f -> at = (f * blocks.size).toInt().coerceIn(0, (blocks.size - 1).coerceAtLeast(0)); word = 0 },
                    settings = focusMenu(look),
                    transport = Transport(playing, { playing = !playing }, ::back, ::ahead),
                    speed = "$wpm wpm", onSpeed = { look.pace(speeds.getOrElse(speeds.indexOf(wpm) + 1) { speeds[0] }) },
                    context = sentence.takeIf { !sentences }, dim = false)
            }
        }
        // How far through: one gold hairline at the bottom edge, the only thing besides the word while it plays.
        Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(2.dp).background(c.fill2)) {
            Box(Modifier.fillMaxWidth(shown).height(2.dp).background(c.position))
        }
    }
}

/**
 * One word with its focus letter on the centre line: the letters before it end there and the letters after start
 * there, so the eye never moves. A word too long for its half shrinks to fit rather than overflowing.
 */
@Composable
internal fun PinnedWord(word: String, base: Float) {
    val c = wp.colors
    val pivot = when (word.length) { 0, 1 -> 0; in 2..5 -> 1; in 6..9 -> 2; in 10..13 -> 3; else -> 4 }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        // Inter's average letter is about 0.6 of its size; size each half so its longer side fits.
        val side = maxOf(pivot, word.length - pivot - 1) + 0.5f
        val size = minOf(base, maxWidth.value / 2f / (side * 0.6f))
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterEnd) { WpText(word.take(pivot), size, c.text1, weight = FontWeight.Medium, maxLines = 1) }
            WpText(word.drop(pivot).take(1), size, c.position, weight = FontWeight.Medium, maxLines = 1)
            Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) { WpText(word.drop(pivot + 1), size, c.text1, weight = FontWeight.Medium, maxLines = 1) }
        }
    }
}

@Composable
private fun FocusRound(icon: WpIcon, label: String, size: Int, primary: Boolean = false, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).clip(CircleShape).background(if (primary) c.text1 else c.fill2)
        .semantics { contentDescription = label }.wpTap(i, onClick), contentAlignment = Alignment.Center) {
        WpIconView(icon, if (primary) 30f else 22f, if (primary) c.canvas else c.text1)
    }
}

@Composable
private fun ContentsSheet(
    map: BookMap, current: SectionInfo?, bookmarks: List<ReaderBookmark>, onBookmark: (ReaderBookmark) -> Unit, onRemove: (ReaderBookmark) -> Unit,
    onPick: (SectionInfo) -> Unit,
) {
    val c = wp.colors
    var tab by remember { mutableStateOf("contents") }
    WpSheet("Contents", Modifier.then(if (wp.isPhone) Modifier.fillMaxWidth().fillMaxHeight(0.7f) else Modifier.width(380.dp).heightIn(max = 560.dp))) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            WpChip("Chapters", tab == "contents", { tab = "contents" })
            WpChip("Bookmarks", tab == "bookmarks", { tab = "bookmarks" }, count = bookmarks.size.takeIf { it > 0 })
        }
        if (tab == "bookmarks") {
            if (bookmarks.isEmpty()) {
                WpText("No bookmarks yet. Tap the bookmark at the top of a page to keep your place there.", 15f, c.text3, lineHeight = 1.4f)
                return@WpSheet
            }
            LazyColumn(Modifier.fillMaxWidth()) {
                items(bookmarks, key = { it.id }) { b ->
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().wpTap(i, { onBookmark(b) }, role = Role.Button).clip(RoundedCornerShape(12.dp)).padding(horizontal = 12.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                            WpText(b.chapter?.let { "Chapter $it" } ?: "Bookmark", 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                            WpText(b.excerpt, 14f, c.text3, book = true, maxLines = 2)
                        }
                        WpIconButton(WpIcons.x, "Remove bookmark", { onRemove(b) })
                    }
                }
            }
            return@WpSheet
        }
        if (map.chapters.isEmpty()) {
            WpText("This book has no chapter list.", 15f, c.text3)
            return@WpSheet
        }
        LazyColumn(Modifier.fillMaxWidth()) {
            items(map.chapters, key = { it.href }) { s ->
                val i = rememberInteraction()
                val on = s.href == current?.href
                Row(
                    Modifier.fillMaxWidth().height(52.dp).wpTap(i, { onPick(s) }, role = Role.Button).clip(RoundedCornerShape(12.dp))
                        .background(if (on) c.glassControl else Color.Transparent).padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    WpText("Chapter ${s.chapter}", 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    Spacer(Modifier.weight(1f))
                    // Gold marks the reader's place, here as everywhere.
                    if (on) {
                        Box(Modifier.padding(end = 8.dp).width(14.dp).height(2.dp).clip(RoundedCornerShape(1.dp)).background(c.position))
                        WpText("You're here", 13f, c.text2, Modifier.padding(end = 10.dp), maxLines = 1)
                    }
                    if (s.minutes > 0) WpText("${s.minutes} min", 13f, c.text4, maxLines = 1)
                }
            }
        }
    }
}

/** A paragraph of the book: where it sits in its section and its text. */
internal class Passage(val href: String, val start: Int, val end: Int, val text: String)

/**
 * The text a scrolled list has on screen, for [ReadingTracker]: from the top block's start to the end
 * of the last block whose end is in view in the same section, or of the block just scrolled past.
 * [items] are each visible item's index, offset and size.
 */
internal fun seenInList(blocks: List<BlockDescriptor>, items: List<Triple<Int, Int, Int>>, viewEnd: Int): Triple<String, Int, Int>? {
    val first = items.firstOrNull { it.first in blocks.indices } ?: return null
    val top = blocks[first.first]
    var end = items.filter { (i, offset, size) -> i in blocks.indices && blocks[i].href == top.href && offset + size <= viewEnd }
        .maxOfOrNull { blocks[it.first].end } ?: top.start
    blocks.getOrNull(first.first - 1)?.takeIf { it.href == top.href }?.let { end = maxOf(end, it.end) }
    return if (end > top.start) Triple(top.href, top.start, end) else null
}

/** The word at [at] in a paragraph, as a long press picks it. */
private fun pickWord(p: Passage, at: Int): PickedWord? = wordAt(p.text, at)?.let { (w, s) ->
    PickedWord(p.text.substring(w.first, w.last + 1), p.text.substring(s.first, s.last + 1).trim(), p.href, p.start + w.first, p.start + w.last + 1)
}

/** A block's paragraphs, each placed exactly in its section, since a block is the section's own characters. */
internal fun paragraphs(block: BlockDescriptor, text: String): List<Passage> {
    val out = ArrayList<Passage>()
    var at = 0
    for (m in Regex("\\n\\s*\\n").findAll(text) + sequenceOf(null)) {
        val stop = m?.range?.first ?: text.length
        val raw = text.substring(at, stop)
        val lead = raw.length - raw.trimStart().length
        val body = raw.trim()
        if (body.isNotEmpty()) out.add(Passage(block.href, block.start + at + lead, block.start + at + lead + body.length, body))
        at = m?.range?.last?.plus(1) ?: text.length
    }
    return out
}

@Composable
private fun BlockText(
    client: WordPerchClient, edition: String, block: BlockDescriptor, cache: MutableMap<String, String>, size: Float, look: ReaderLook,
    gap: androidx.compose.ui.unit.Dp, marked: (Int, Int) -> List<IntRange>, onTap: () -> Unit, onHold: (Passage, Int?) -> Unit,
    marks: List<wordperch.client.ReadingMark>? = null, onNote: (OpenNote) -> Unit = {},
    /** Each paragraph's first character and its top in pixels down the block, once laid out. */
    onTops: (List<Pair<Int, Int>>) -> Unit = {},
) {
    val detail = wp.a11y.fullDetail
    val text by produceState(cache[block.id], block.id) {
        if (value == null) value = runCatching { client.block(edition, block.id).text }.getOrNull()?.also { cache[block.id] = it }
    }
    val shown = text
    val lineHeight = look.lineHeight(if (wp.isPhone) 31f / 19f else wp.sizes.typeReadingLineHeight)
    // Until the text arrives, hold roughly the space it will take, so positions below stay put.
    val lines = ((block.end - block.start) / 45).coerceIn(1, 400)
    if (shown == null) {
        Box(Modifier.fillMaxWidth().height((lines * size * lineHeight).dp)) { Skeletons(1) }
        return
    }
    val parts = remember(block.id, shown) { paragraphs(block, shown) }
    val closing = marks?.filter { it.kind == "figure" && it.start == block.end && parts.lastOrNull()?.let { p -> p.end <= block.end } == true }.orEmpty()
    val c = wp.colors
    val placed = remember(block.id, shown) { HashMap<Int, Int>() }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap)) {
        for (p in parts) {
            // The highlighted words, as ranges of this paragraph's text.
            val ranges = marked(p.start, p.end).map { (it.first - p.start)..(it.last - p.start) }
            // Where the words landed, so a long press knows which word it is on.
            val laid = remember(p.start) { arrayOfNulls<androidx.compose.ui.text.TextLayoutResult>(1) }
            val set = remember(p.start, shown, marks, size, look.dropCaps) { setting(p.start, p.end, p.text, marks, size, c.reading.copy(alpha = 0.72f), look.dropCaps) }
            // A paragraph with note numbers takes focus back when its note closes, and offers each note to a screen reader.
            val placedAt = remember(p.start) { arrayOfNulls<androidx.compose.ui.layout.LayoutCoordinates>(1) }
            val back = remember(p.start) { androidx.compose.ui.focus.FocusRequester() }
            for (figure in set.figures) BookPicture(client, edition, figure)
            Box(Modifier.fillMaxWidth()
                .onPlaced { at ->
                    val y = at.positionInParent().y.toInt()
                    if (placed[p.start] != y) {
                        placed[p.start] = y
                        if (placed.size == parts.size) onTops(placed.entries.sortedBy { it.key }.map { it.key to it.value })
                    }
                }
                .onGloballyPositioned { placedAt[0] = it }
                .then(if (set.notes.isEmpty()) Modifier else Modifier.focusRequester(back).focusable())
                .semantics {
                    if (set.notes.isNotEmpty()) customActions = set.notes.map { (r, n) ->
                        androidx.compose.ui.semantics.CustomAccessibilityAction("Open note ${p.text.substring(r.first.coerceIn(0, p.text.length), (r.last + 1).coerceIn(0, p.text.length))}") {
                            onNote(OpenNote(n, placedAt[0]?.localToRoot(androidx.compose.ui.geometry.Offset.Zero)?.y ?: 0f, back)); true
                        }
                    }
                    if (ranges.isNotEmpty()) stateDescription = if (!detail) "Highlighted" else
                        "Highlighted: " + ranges.joinToString(" … ") { r -> p.text.substring(r.first.coerceIn(0, p.text.length), (r.last + 1).coerceIn(0, p.text.length)) }
                }
                .then(if (set.heading != null) Modifier.padding(top = (size * 0.8f).dp) else Modifier)
                .pointerInput(p.start, set) {
                    detectTapGestures(onTap = { at ->
                        // A note number opens its note; anywhere else shows or hides the controls.
                        val i = laid[0]?.getOffsetForPosition(at)
                        set.notes.firstOrNull { i != null && i in (it.first.first - 1)..(it.first.last + 1) }
                            ?.let { onNote(OpenNote(it.second, placedAt[0]?.localToRoot(at)?.y ?: at.y, back)) } ?: onTap()
                    }, onLongPress = { at -> onHold(p, laid[0]?.getOffsetForPosition(at)) })
                }) {
                // A highlight is a quiet wash behind its words: gold stays the reading position's alone.
                WpText(p.text, set.heading?.let { headingSize(it, size) } ?: if (set.epigraph) epigraphSize(size) else size,
                    if (set.epigraph) c.reading.copy(alpha = 0.82f) else c.reading, Modifier.fillMaxWidth().then(if (set.heading != null) Modifier.semantics { heading() } else Modifier),
                    book = look.serif, lineHeight = if (set.heading != null) 1.25f else lineHeight,
                    weight = if (set.heading != null) FontWeight.SemiBold else FontWeight.Normal,
                    align = when {
                        set.epigraph -> androidx.compose.ui.text.style.TextAlign.Center
                        look.justify && set.heading == null -> androidx.compose.ui.text.style.TextAlign.Justify
                        else -> androidx.compose.ui.text.style.TextAlign.Start
                    },
                    marks = ranges, mark = c.reading.copy(alpha = 0.16f), onLayout = { laid[0] = it }, spans = set.spans)
            }
        }
        for (figure in closing) BookPicture(client, edition, figure)
    }
}

/** Listen inside the reader: the chapter the reader is in, from their paragraph; closing returns to where it stopped. */
@Composable
private fun ReaderListen(
    model: AppModel, client: WordPerchClient, edition: String, bookId: String, title: String, blocks: List<BlockDescriptor>, from: Int,
    texts: MutableMap<String, String>, chapterOf: (String) -> String?, onFocus: () -> Unit, onClose: (Int) -> Unit,
) {
    var href by remember { mutableStateOf(blocks.getOrNull(from)?.href) }
    var startBlock by remember { mutableIntStateOf(from) }
    // Each paragraph of the chapter, with the block it is in.
    val loaded by produceState<Pair<ListenChapter, List<Int>>?>(null, href) {
        val h = href ?: return@produceState
        val mine = blocks.withIndex().filter { it.value.href == h }
        val paras = ArrayList<String>(); val owners = ArrayList<Int>()
        var start = 0
        for ((i, b) in mine) {
            val text = texts[b.id] ?: runCatching { client.block(edition, b.id).text }.getOrNull()?.also { texts[b.id] = it } ?: continue
            if (i == startBlock) start = paras.size
            for (p in paragraphs(b, text)) { paras.add(p.text); owners.add(i) }
        }
        value = ListenChapter(h, chapterOf(h), paras, start.coerceAtMost((paras.size - 1).coerceAtLeast(0))) to owners
    }
    var reached by remember { mutableIntStateOf(from) }
    ListenPlayer(model, bookId, title, loaded?.first,
        onAt = { p -> loaded?.second?.getOrNull(p)?.let { reached = it } },
        onNext = {
            val next = blocks.indexOfFirst { b -> b.href != href && blocks.indexOf(b) > reached }
            if (next < 0) false else { startBlock = next; reached = next; href = blocks[next].href; true }
        },
        onFocus = { onClose(reached); onFocus() },
        onClose = { onClose(reached) })
}

/** Whether a word ends a sentence. */
internal fun endsSentence(w: String): Boolean = w.trimEnd('\'', '"', '’', '”', ')').let { it.endsWith('.') || it.endsWith('?') || it.endsWith('!') }

/** How many words from [from] to the end of its sentence, at most 60: Focus's step when a screen reader reads it. */
internal fun sentenceSpan(list: List<String>, from: Int): Int {
    if (from >= list.size) return 1
    var b = from
    while (b < list.size - 1 && b - from < 59 && !endsSentence(list[b])) b++
    return b - from + 1
}

/** Under Display: whose look this is, with a way to share it with every book or go back to the default. */
@Composable
private fun BookLookNote(look: ReaderLook) {
    val c = wp.colors
    WpText(if (look.ownLook) "This book has its own look on this device." else "Changes here apply to this book. Reading in Settings sets every other book.",
        13f, c.text3, lineHeight = 1.4f)
    if (look.ownLook) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpButton("Use for every book", look::useForEveryBook, kind = ButtonKind.SECONDARY, compact = true)
        WpButton("Use default", look::useDefault, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/**
 * A book's note, open in place beside its number (F-11): the page stays in view, a tap anywhere else or Back
 * closes it, and focus goes back to the paragraph that holds the number.
 */
@Composable
private fun NotePopover(note: OpenNote, close: () -> Unit) {
    val c = wp.colors
    val density = androidx.compose.ui.platform.LocalDensity.current
    val focus = remember { androidx.compose.ui.focus.FocusRequester() }
    LaunchedEffect(note) { runCatching { focus.requestFocus() } }
    // The number's place is measured from the window's top; this layer may start lower, under the status bar.
    var top by remember { androidx.compose.runtime.mutableFloatStateOf(0f) }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize()
        .onGloballyPositioned { top = it.positionInRoot().y }
        .pointerInput(note) { detectTapGestures { close() } }) {
        val height = with(density) { maxHeight.toPx() }
        val y = note.y - top
        val gap = with(density) { 28.dp.toPx() }
        // Below the number when there's room, otherwise above it.
        val below = y < height * 0.6f
        val card = Modifier.padding(horizontal = 20.dp).widthIn(max = 460.dp).fillMaxWidth()
            .clip(RoundedCornerShape(18.dp)).background(c.raised).border(1.dp, c.hairline, RoundedCornerShape(18.dp))
            .pointerInput(Unit) { detectTapGestures { } }
            .focusRequester(focus).focusable()
            .semantics { paneTitle = "Note" }
            .padding(horizontal = 18.dp, vertical = 14.dp)
        val place = if (below) Modifier.align(Alignment.TopCenter).offset { androidx.compose.ui.unit.IntOffset(0, (y + gap).toInt()) }
            else Modifier.align(Alignment.BottomCenter).offset { androidx.compose.ui.unit.IntOffset(0, -(height - y + gap).toInt()) }
        Column(place.then(card), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText(note.words, 16f, c.text1, book = true, lineHeight = 1.5f)
            WpButton("Close", close, kind = ButtonKind.DIMMED, compact = true)
        }
    }
}
