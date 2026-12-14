package wordperch.ui.screens.tv

import androidx.compose.runtime.produceState
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.withLock
import wordperch.client.DisplayBookDetail
import wordperch.client.DisplayBookOpen
import wordperch.client.Enrichment
import wordperch.client.ReaderBookmark
import wordperch.client.ReaderBookmarkInput
import wordperch.client.WordPerchClient
import wordperch.client.XrayIndex
import wordperch.client.XrayPerson
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.LocalGlass
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpPage
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.rememberWpGlass
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlassSource
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.KeepAwake
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.reader.BookPicture
import wordperch.ui.screens.reader.PageLayout
import wordperch.ui.screens.reader.ReaderTypefaces
import wordperch.ui.screens.reader.rememberReaderFamily
import wordperch.ui.screens.reader.firstBody
import wordperch.ui.screens.reader.CatchUp
import wordperch.ui.screens.reader.ChapterEndStep
import wordperch.ui.screens.reader.ReadingSpeed
import wordperch.ui.screens.reader.minutesAt
import wordperch.ui.screens.reader.readingTime
import wordperch.ui.screens.reader.bookLine
import wordperch.ui.screens.reader.chapterBrief
import wordperch.ui.screens.reader.chapterLine
import wordperch.ui.screens.reader.ChapterStrip
import wordperch.ui.screens.reader.mentionSummary
import wordperch.ui.screens.reader.FocusClock
import wordperch.ui.screens.voice.VoicePanel
import wordperch.ui.screens.voice.VoicePassage
import wordperch.ui.screens.voice.rememberVoiceConversation
import wordperch.ui.screens.reader.FocusLine
import wordperch.ui.screens.reader.ListenChapter
import wordperch.ui.screens.reader.ListenPlayer
import wordperch.ui.screens.reader.MenuRow
import wordperch.ui.screens.reader.NextChapter
import wordperch.ui.screens.reader.PageAction
import wordperch.ui.screens.reader.PinnedWord
import wordperch.ui.screens.reader.ReadMode
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.ReadingAxis
import wordperch.ui.screens.reader.ReadingTracker
import wordperch.ui.screens.reader.RemotePlayer
import wordperch.ui.screens.reader.SeekTarget
import wordperch.ui.screens.reader.Transport
import wordperch.ui.screens.reader.XrayPlace
import wordperch.ui.screens.reader.epigraphSize
import wordperch.ui.screens.reader.focusDisplay
import wordperch.ui.screens.reader.focusOptions
import wordperch.ui.screens.reader.themeRow
import wordperch.ui.screens.reader.headingSize
import wordperch.ui.screens.reader.pageMenu
import wordperch.ui.screens.reader.pageThemes
import wordperch.ui.screens.reader.percent
import wordperch.ui.screens.reader.setting
import wordperch.ui.screens.reader.readingReports
import wordperch.ui.screens.reader.sentenceSpan
import wordperch.ui.screens.reader.xrayLine
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.tokens.Mode
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.tv_reader_about_book
import wordperch.ui.screens.resources.tv_reader_add_bookmark
import wordperch.ui.screens.resources.tv_reader_alignment
import wordperch.ui.screens.resources.tv_reader_ask
import wordperch.ui.screens.resources.tv_reader_book_so_far
import wordperch.ui.screens.resources.tv_reader_bookmark
import wordperch.ui.screens.resources.tv_reader_bookmark_count
import wordperch.ui.screens.resources.tv_reader_bookmark_failed
import wordperch.ui.screens.resources.tv_reader_bookmarks
import wordperch.ui.screens.resources.tv_reader_bookmarks_empty
import wordperch.ui.screens.resources.tv_reader_chapter
import wordperch.ui.screens.resources.tv_reader_chapter_count
import wordperch.ui.screens.resources.tv_reader_chapter_of
import wordperch.ui.screens.resources.tv_reader_citation_changed
import wordperch.ui.screens.resources.tv_reader_cited
import wordperch.ui.screens.resources.tv_reader_comic_kept
import wordperch.ui.screens.resources.tv_reader_complete_failed
import wordperch.ui.screens.resources.tv_reader_completed
import wordperch.ui.screens.resources.tv_reader_contents
import wordperch.ui.screens.resources.tv_reader_describe_uses
import wordperch.ui.screens.resources.tv_reader_direction
import wordperch.ui.screens.resources.tv_reader_display
import wordperch.ui.screens.resources.tv_reader_display_note
import wordperch.ui.screens.resources.tv_reader_font
import wordperch.ui.screens.resources.tv_reader_further
import wordperch.ui.screens.resources.tv_reader_justified
import wordperch.ui.screens.resources.tv_reader_left
import wordperch.ui.screens.resources.tv_reader_ltr
import wordperch.ui.screens.resources.tv_reader_minutes
import wordperch.ui.screens.resources.tv_reader_moment
import wordperch.ui.screens.resources.tv_reader_nobody_in_book
import wordperch.ui.screens.resources.tv_reader_nobody_in_chapter
import wordperch.ui.screens.resources.tv_reader_nobody_on_page
import wordperch.ui.screens.resources.tv_reader_nobody_yet
import wordperch.ui.screens.resources.tv_reader_not_read_through
import wordperch.ui.screens.resources.tv_reader_note
import wordperch.ui.screens.resources.tv_reader_one_page
import wordperch.ui.screens.resources.tv_reader_original
import wordperch.ui.screens.resources.tv_reader_own_look
import wordperch.ui.screens.resources.tv_reader_pages
import wordperch.ui.screens.resources.tv_reader_pdf_pages
import wordperch.ui.screens.resources.tv_reader_pdf_scanned
import wordperch.ui.screens.resources.tv_reader_percent_of_chapter
import wordperch.ui.screens.resources.tv_reader_percent_of_chapter_n
import wordperch.ui.screens.resources.tv_reader_person
import wordperch.ui.screens.resources.tv_reader_place
import wordperch.ui.screens.resources.tv_reader_preparing
import wordperch.ui.screens.resources.tv_reader_remove_bookmark
import wordperch.ui.screens.resources.tv_reader_rtl
import wordperch.ui.screens.resources.tv_reader_section_failed
import wordperch.ui.screens.resources.tv_reader_select_for_controls
import wordperch.ui.screens.resources.tv_reader_shared_look
import wordperch.ui.screens.resources.tv_reader_show
import wordperch.ui.screens.resources.tv_reader_speak_note
import wordperch.ui.screens.resources.tv_reader_start_reading_first
import wordperch.ui.screens.resources.tv_reader_talk_title
import wordperch.ui.screens.resources.tv_reader_text
import wordperch.ui.screens.resources.tv_reader_text_size
import wordperch.ui.screens.resources.tv_reader_theme
import wordperch.ui.screens.resources.tv_reader_this_chapter
import wordperch.ui.screens.resources.tv_reader_this_page
import wordperch.ui.screens.resources.tv_reader_title_chapter
import wordperch.ui.screens.resources.tv_reader_two_pages
import wordperch.ui.screens.resources.tv_reader_up_to_chapter
import wordperch.ui.screens.resources.tv_reader_use_default
import wordperch.ui.screens.resources.tv_reader_use_for_every_book
import wordperch.ui.screens.resources.tv_reader_what_is
import wordperch.ui.screens.resources.tv_reader_who_is
import wordperch.ui.screens.resources.tv_reader_wpm
import wordperch.ui.screens.resources.tv_reader_xray
import wordperch.ui.screens.resources.tv_reader_xray_failed
import wordperch.ui.screens.resources.tv_reader_xray_fills_in
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.resources.tv_reader_talk
import wordperch.ui.screens.resources.tv_reader_percent_of_named
import wordperch.ui.screens.resources.tv_reader_ask_page

/** A paragraph of a TV section: where it starts in the section text, and its words. */
private class Para(val offset: Int, val text: String, val citation: IntRange?)

private fun paragraphs(text: String, citation: IntRange? = null): List<Para> {
    val out = mutableListOf<Para>()
    var at = 0
    for (line in text.split('\n')) {
        if (line.isNotBlank()) {
            val words = line.trim()
            val mark = citation?.let { it.onLine(at + line.indexOfFirst { c -> !c.isWhitespace() }, words.length) }
            out += Para(at, words, mark)
        }
        at += line.length + 1
    }
    return out
}

internal fun IntRange.onLine(start: Int, length: Int): IntRange? {
    val from = maxOf(0, first - start)
    val to = minOf(length - 1, last - start)
    return if (from <= to) from..to else null
}

private class TvBook(val open: DisplayBookOpen, val detail: DisplayBookDetail?, val citation: IntRange?)

/**
 * The TV reader. The remote pages through one chapter; at its end, the end-of-chapter step completes it and opens the
 * next (#181). Contents and the step are the only ways to another chapter.
 * Select opens the controls: Contents, Ask, Focus, X-Ray, Display and About the book. Back closes them.
 * The position saves to the reader's account as it changes.
 */
@Composable
internal fun TvReader(model: AppModel, route: Route.Reader) {
    val client = model.client ?: return
    val opened = rememberLoad(route, client) {
        val open = client.displayOpen(route.id)
        val target = route.href?.substringBefore('#')
        val offset = route.href?.substringAfter('#', "0")?.toIntOrNull() ?: 0
        val book = if (target == null) open else if (target == open.href) open.copy(offset = offset)
        else client.displaySection(open.editionId, target).let { open.copy(href = it.href, offset = offset, text = it.text, sha256 = it.sha256) }
        val citation = route.citation?.match(route.id, book.href, book.offset, book.text)
        TvBook(book, runCatching { client.displayDetail(route.id) }.getOrNull(), citation)
    }
    val look = remember(route.id) { ReaderLook(model.platform.store, route.id) }
    val theme = look.theme
    WpPage(if (theme.dark) Mode.DARK else Mode.PAPER, theme.page, theme.ink) {
        if (theme.page == null) Backdrop(model, route.id, quiet = true) else Box(Modifier.fillMaxSize().background(theme.page))
        when (val st = opened.state) {
            Load.Loading -> Box(Modifier.fillMaxSize().padding(wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
            is Load.Failed -> Failed(model, st, opened.retry, Modifier.fillMaxSize())
            is Load.Ready -> {
                if (route.citation != null && st.value.citation == null) {
                    LaunchedEffect(st.value) {
                        if (model.route == route) model.notice = tr(Res.string.tv_reader_citation_changed)
                    }
                }
                // A scanned PDF is read only as its pages; a text PDF as its pages when the reader chose Original (#124).
                val layout = st.value.open.layout
                if (layout == "comic") TvComic(model, client, route.id, st.value.open, look)
                else if (layout == "pdf-scan" || (layout == "pdf" && look.original)) TvOriginal(model, client, route.id, st.value.open, look)
                else TvPages(model, client, route.id, st.value, look, route.href != null)
            }
        }
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun TvPages(model: AppModel, client: WordPerchClient, bookId: String, book: TvBook, look: ReaderLook, passage: Boolean) {
    val open = book.open
    val c = wp.colors
    var href by remember(open) { mutableStateOf(open.href) }
    var paras by remember(book) { mutableStateOf(paragraphs(open.text, book.citation)) }
    // The chapter's markup, so the TV sets headings, italics, note numbers, epigraphs and pictures as the phone does.
    var chapterMarks by remember(open) { mutableStateOf<List<wordperch.client.ReadingMark>?>(null) }
    val first = remember(open) { paras.indexOfLast { it.offset <= open.offset }.coerceAtLeast(0) }
    val list = remember(open) { LazyListState(first) }
    val scope = rememberCoroutineScope()
    val pageFocus = remember { FocusRequester() }
    val index = open.sections.indexOfFirst { it.href == href }.coerceAtLeast(0)
    val section = open.sections.getOrNull(index)
    // Chapter numbers come from the book's detail, which counts only real chapters, as the other devices do.
    val numbers = remember(book) { book.detail?.sections.orEmpty().mapNotNull { s -> s.chapter?.let { s.href to it } }.toMap() }
    fun numberOf(i: Int): Int = open.sections.getOrNull(i)?.let { numbers[it.href] ?: it.chapter } ?: (open.sections.take(i + 1).count { it.length > 0 }).coerceAtLeast(1)
    val chapterNumber = numberOf(index)
    val chapterShown = number(chapterNumber)
    val chapter = stringResource(Res.string.tv_reader_chapter, chapterShown)
    // The Talk action is also found again by its label, when Back returns from Talk to the controls.
    val talkLabel = stringResource(Res.string.tv_reader_talk)
    var busy by remember { mutableStateOf(false) }
    // Which panel is open over the page: controls, contents, type (Display), focus or xray.
    var panel by remember { mutableStateOf(model.initialPanel(bookId, passage) ?: model.openXrayOn?.takeIf { model.canAsk }?.let { "xray" }) }
    var pluginView by remember { mutableStateOf<wordperch.client.PluginViewOut?>(null) }
    // Plugin views for the More menu (#107), asked for with the chapter open, once the controls are shown.
    val readerViews by produceState(emptyList<wordperch.client.PluginViewOut>(), bookId, href, panel == "controls") {
        if (panel == "controls" && !model.offline) value = runCatching { client.pluginViews("reader", bookId, href) }.getOrDefault(value)
    }
    // One conversation about the passage at the top of the page, for this reader and book only.
    // A paired display has no reader profile of its own: its pairing is who the conversation belongs to.
    val talker = when (val who = model.session) {
        is wordperch.ui.screens.Session.Reader -> who.profile.id
        is wordperch.ui.screens.Session.Display -> "display:" + who.device.id
        null -> null
    }
    val talk = rememberVoiceConversation(model, talker, bookId)
    var fromTalk by remember { mutableStateOf(false) }
    // Leaving the panel by any route (Back, End) ends and forgets the conversation; focus returns to Talk.
    LaunchedEffect(panel) {
        if (panel != "talk" && talk?.active == true) { talk.end(); fromTalk = true; if (panel == null) panel = "controls" }
        else if (panel == null) fromTalk = false
    }
    // The person or place open in X-Ray, if any; Back returns to the list.
    var xrayName by remember { mutableStateOf(model.openXrayOn.also { model.openXrayOn = null }?.takeIf { model.canAsk }) }
    // The current word or phrase, also used when Page is selected explicitly.
    var focusAt by remember { mutableIntStateOf(first) }
    val focusOffset = remember { mutableIntStateOf(open.offset) }
    val playback = panel == "listen" || panel == "focus"
    val checkpoint = remember { arrayOfNulls<() -> Unit>(1) }
    fun selectMode(mode: ReadMode) {
        ReadingWay.choose(model, bookId, mode)
        if (panel != "focus" && panel != "listen") {
            if (focusAt != list.firstVisibleItemIndex) {
                focusAt = list.firstVisibleItemIndex
                focusOffset.intValue = paras.getOrNull(focusAt)?.offset ?: 0
            }
        } else checkpoint[0]?.invoke()
        when (mode) {
            ReadMode.PAGE -> {
                panel = null
                val target = focusAt
                if (target >= 0) scope.launch { list.scrollToItem(target.coerceAtMost(paras.lastIndex.coerceAtLeast(0))) }
            }
            ReadMode.FOCUS -> panel = "focus"
            ReadMode.LISTEN -> panel = "listen"
        }
    }
    // The reader's bookmarks in this book, which the phone and web share.
    val marks = remember(open) { androidx.compose.runtime.mutableStateListOf<ReaderBookmark>() }
    LaunchedEffect(open) { runCatching { client.bookmarks(bookId, display = true) }.onSuccess { marks.clear(); marks.addAll(it) } }

    // Back with the further-place offer showing stays here; set once the offer's state exists, below.
    val stayHere = remember { arrayOfNulls<() -> Boolean>(1) }
    DisposableEffect(Unit) {
        model.backStep = {
            when (panel) {
                null -> stayHere[0]?.invoke() ?: false
                // The bar isn't a menu: Back leaves the reader from it, as it does from Focus and Listen (#73).
                "controls" -> stayHere[0]?.invoke() ?: false
                "xray" -> { if (xrayName != null) xrayName = null else panel = "controls"; true }
                // Back ends the conversation; the remote lands on Talk, where it was opened.
                "talk" -> { fromTalk = true; panel = "controls"; true }
                // The disposal checkpoint below also covers exiting during active playback.
                "focus", "listen" -> false
                else -> { panel = "controls"; true }
            }
        }
        onDispose { model.backStep = null }
    }
    // What the reader reads on the TV counts as read too, as fast as anyone reads and no faster.
    val tracker = remember(open) { ReadingTracker(readingReports(client, open.editionId, display = true) { 0 }) }
    LaunchedEffect(tracker) { while (true) { delay(2_500); tracker.step() } }
    DisposableEffect(tracker) { onDispose { model.later { tracker.close() } } }
    LaunchedEffect(open, href) {
        chapterMarks = null
        chapterMarks = runCatching { client.markup(open.editionId, href, display = true).marks }.getOrNull()
    }
    LaunchedEffect(open, href, playback) {
        if (playback) return@LaunchedEffect
        snapshotFlow { list.layoutInfo.let { info -> info.visibleItemsInfo.map { Triple(it.index, it.offset, it.size) } to info.viewportEndOffset } }
            .collect { (items, viewEnd) ->
                val top = items.firstOrNull()?.let { paras.getOrNull(it.first) } ?: return@collect
                val whole = items.filter { (_, offset, size) -> offset + size <= viewEnd }.mapNotNull { paras.getOrNull(it.first) }
                val above = items.firstOrNull()?.let { paras.getOrNull(it.first - 1) }
                val end = (whole + listOfNotNull(above)).maxOfOrNull { it.offset + it.text.length } ?: return@collect
                if (end > top.offset) tracker.seen(href, top.offset, end)
            }
    }
    // The TV saves against the place's revision. When another device has read further since, the TV keeps that
    // place and offers to go there, rather than overwriting it from behind (F-12).
    var revision by remember(open) { mutableIntStateOf(open.revision) }
    var further by remember(open) { mutableStateOf<wordperch.client.Checkpoint?>(null) }
    fun ahead(cp: wordperch.client.Checkpoint): Boolean {
        val there = open.sections.indexOfFirst { it.href == cp.href }
        val here = open.sections.indexOfFirst { it.href == href }
        val shown = if (panel == "focus" || panel == "listen") focusOffset.intValue else paras.getOrNull(list.firstVisibleItemIndex)?.offset ?: 0
        return there > here || (there == here && cp.offset > shown + 400)
    }
    suspend fun save(at: String, offset: Int) {
        if (further != null) return
        tracker.beforeSave()
        val reply = try { client.displaySaveProgress(open.editionId, at, offset, revision) }
            catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Throwable) { return }
        tracker.afterSave()
        when {
            reply == null || reply.saved -> reply?.let { revision = it.checkpoint.revision }
            ahead(reply.checkpoint) -> further = reply.checkpoint
            else -> {
                // Another device saved a place behind this one: this TV's place stands.
                revision = reply.checkpoint.revision
                runCatching { client.displaySaveProgress(open.editionId, at, offset, revision) }.getOrNull()?.takeIf { it.saved }?.let { revision = it.checkpoint.revision }
            }
        }
    }
    val lock = remember { kotlinx.coroutines.sync.Mutex() }
    var saved by remember { mutableStateOf(open.href to open.offset) }
    suspend fun persist() {
        lock.withLock {
            val place = href to focusOffset.intValue
            if (place != saved && further == null) { save(place.first, place.second); saved = place }
        }
    }
    checkpoint[0] = { scope.launch { persist() } }
    if (playback) {
        LaunchedEffect(open) { while (true) { delay(10_000); persist() } }
        DisposableEffect(open) { onDispose { model.later { persist() } } }
    }
    fun report(at: Int, a: Int, b: Int) {
        val p = paras.getOrNull(at) ?: return
        focusAt = at
        focusOffset.intValue = p.offset + a
        if (b > a) tracker.seen(href, p.offset + a, p.offset + b)
    }
    LaunchedEffect(open, href, playback) {
        if (playback) return@LaunchedEffect
        snapshotFlow { list.firstVisibleItemIndex }.distinctUntilChanged().drop(1).debounce(1500).collect { i ->
            val p = paras.getOrNull(i) ?: return@collect
            focusAt = i; focusOffset.intValue = p.offset
            persist()
        }
    }
    // Back with the offer showing stays here: this place becomes the saved one.
    stayHere[0] = {
        val there = further
        if (there == null) false else {
            further = null; revision = there.revision
            paras.getOrNull(list.firstVisibleItemIndex)?.let { p -> scope.launch { save(href, p.offset) } }
            true
        }
    }
    // While the book is open, a look every half minute for a place read further on another device.
    LaunchedEffect(open) {
        while (true) {
            delay(30_000)
            if (further != null) continue
            val cp = runCatching { client.displayProgress(open.editionId) }.getOrNull() ?: continue
            if (cp.revision != revision) { if (ahead(cp)) further = cp else revision = cp.revision }
        }
    }

    // What the TV shows, for the reader's phone: the book and the page's top paragraph, or where Focus or
    // Listen has got to, and whether it is playing. Back on Home it says so.
    var playing by remember { mutableStateOf<Boolean?>(null) }
    val top = paras.getOrNull(if (panel == "focus" || panel == "listen") focusAt.takeIf { it >= 0 } ?: list.firstVisibleItemIndex else list.firstVisibleItemIndex)
    val mode = when (panel) { "focus" -> "focus"; "listen" -> "listen"; else -> "pages" }
    LaunchedEffect(href, top?.offset, mode, playing, chapter) {
        model.tvNow.showing = wordperch.client.DisplayNowInput(mode, bookId, open.editionId, open.title, chapter, href, top?.offset ?: 0,
            playing.takeIf { mode != "pages" })
    }
    DisposableEffect(Unit) { onDispose { model.tvNow.showing = wordperch.client.DisplayNowInput("home") } }
    LaunchedEffect(mode) { if (mode == "pages") playing = null }

    suspend fun go(target: String, atEnd: Boolean = false, offset: Int = 0) {
        if (busy) return
        busy = true
        runCatching { client.displaySection(open.editionId, target) }.onSuccess { s ->
            href = s.href
            paras = paragraphs(s.text)
            val at = if (atEnd) paras.size - 1 else paras.indexOfLast { it.offset <= offset }
            focusAt = at.coerceAtLeast(0)
            focusOffset.intValue = paras.getOrNull(focusAt)?.offset ?: 0
            if (!playback) list.scrollToItem(focusAt)
            persist()
        }.onFailure {
            if (it is kotlinx.coroutines.CancellationException) throw it
            model.notice = tr(Res.string.tv_reader_section_failed)
        }
        busy = false
    }

    // The chapters this reader completed, checked in Contents; the end-of-chapter step adds to them.
    var completed by remember(open) { mutableStateOf(book.detail?.sections.orEmpty().filter { it.completed }.map { it.href }.toSet()) }
    LaunchedEffect(open) {
        runCatching { client.completedChapters(open.editionId, display = true) }.onSuccess { r -> completed = r.chapters.map { it.href }.toSet() }
    }
    var completing by remember { mutableStateOf(false) }
    /** What was read in [at] goes in, then it's recorded as completed if it was read through; [said] tells the reader if not. */
    suspend fun complete(at: String, said: Boolean) {
        if (at in completed || numbers[at] == null) return
        for (i in 0 until 10) { if (tracker.flush(at)) break; delay(1_500) }
        runCatching { client.completeChapter(open.editionId, at, "tv", display = true) }
            .onSuccess { r -> completed = r.chapters.map { it.href }.toSet() }
            .onFailure { e ->
                if (said) model.notice = tr(if ((e as? wordperch.client.ApiException)?.code == "chapter_not_read")
                    Res.string.tv_reader_not_read_through else Res.string.tv_reader_complete_failed)
            }
    }

    fun turn(forward: Boolean) = scope.launch {
        val page = list.layoutInfo.viewportSize.height * 0.85f
        val canMove = if (forward) list.canScrollForward else list.canScrollBackward
        if (canMove) {
            list.animateScrollBy(if (forward) page else -page)
            return@launch
        }
        // Paging stays in the chapter: past its last page is its end-of-chapter step; before its first, nothing.
        if (forward) panel = "end"
    }

    // The phone turns the page as the remote's left and right do. Pause and play are Focus's and Listen's.
    LaunchedEffect(open) {
        model.tvNow.commands.collect { action ->
            if (panel != null) return@collect
            when (action) { "next" -> turn(true); "previous" -> turn(false) }
        }
    }

    val size = wp.sizes.typeReadingSize * look.scale
    val layout = look.setting(model.platform.hyphenation)
    val family = rememberReaderFamily(model, look, display = true)
    LaunchedEffect(Unit) { ReaderTypefaces.refresh(model, display = true) }
    val measure = layout.customMargin?.let { (1600f - 7f * it).coerceIn(1000f, 1500f).dp }
        ?: when (look.margins) { "narrow" -> 1500.dp; "wide" -> 1040.dp; else -> 1280.dp }
    val gap = layout.gap(size, (size * 0.8f).dp)

    // How far through the chapter, which the bar covers, and through the book, counted in characters across its sections.
    val total = open.sections.sumOf { it.length }.coerceAtLeast(1)
    val before = open.sections.take(index).sumOf { it.length }
    val here = paras.getOrNull(list.firstVisibleItemIndex)?.offset ?: 0
    val count = remember(paras) { paras.lastOrNull()?.let { it.offset + it.text.length } ?: 0 }
    val progress = if (count == 0) 0f else (here.toFloat() / count).coerceIn(0f, 1f)
    val bookShare = ((before + here).toFloat() / total).coerceIn(0f, 1f)
    // Time at the reader's Reading speed (#181), from the book's detail, which counts each section's words.
    val info = remember(book) { book.detail?.sections.orEmpty().associateBy { it.href } }
    val left = info[href]?.let { s -> readingTime(s.words, s.minutes, ReadingSpeed.wpm) }
        ?.let { kotlin.math.ceil(it * (1f - progress)).toInt().coerceAtLeast(1) }
    val bookLeft = (left ?: 0) + open.sections.drop(index + 1).sumOf { s -> info[s.href]?.minutesAt() ?: 0 }
    val bookLabel = bookLine(bookShare, bookLeft)

    val next = open.sections.drop(index + 1).firstOrNull { it.length > 0 }
    suspend fun advance(): Boolean {
        val target = next ?: return false
        go(target.href)
        return href == target.href
    }
    fun onPlaying(active: Boolean) {
        playing = active
        if (!active) scope.launch { persist() }
    }
    if (playback) {
        val start = remember(panel, href) {
            focusAt to (focusOffset.intValue - (paras.getOrNull(focusAt)?.offset ?: 0)).coerceAtLeast(0)
        }
        if (panel == "listen") {
            val texts = remember(paras) { paras.map { it.text } }
            ListenPlayer(model, bookId, open.title, ListenChapter(href, chapter, texts, start.first, start.second),
                onAt = ::report, hasNext = next != null, onNext = ::advance,
                onFocus = { selectMode(ReadMode.FOCUS) }, onClose = { selectMode(ReadMode.PAGE) },
                remote = model.tvNow.commands, onPlaying = ::onPlaying,
                onChapterEnd = { val at = href; scope.launch { complete(at, said = false) } }, bookLabel = bookLabel,
                display = listOf(themeRow(look)))
        } else {
            TvFocus(model, look, model.platform.screenReaderOn, bookId, open.title, chapter, ::selectMode,
                href, paras, start, model.tvNow.commands, ::onPlaying, next != null, ::advance, ::report,
                onChapterEnd = { val at = href; scope.launch { complete(at, said = false) } }, bookLabel = bookLabel)
        }
        return
    }

    // Whether this chapter has a look back to offer at its end: its debrief, when there's something in it.
    var lookBack by remember(open, href) { mutableStateOf(false) }
    LaunchedEffect(open, href) {
        val number = numbers[href] ?: return@LaunchedEffect
        if (!model.canAsk) return@LaunchedEffect
        lookBack = runCatching { client.chapterDebrief(bookId, number, display = true).moments.isNotEmpty() }.getOrDefault(false)
    }

    val glass = rememberWpGlass()
    Box(Modifier.fillMaxSize()) {
        Column(
            Modifier.fillMaxSize().wpGlassSource(glass).focusRequester(pageFocus).onKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown || panel != null) return@onKeyEvent false
                when (event.key) {
                    // The same remote in every mode (#73): Left and Right step, Down brings the bar.
                    Key.DirectionRight, Key.PageDown, Key.MediaFastForward, Key.Spacebar -> { turn(true); true }
                    Key.DirectionLeft, Key.PageUp, Key.MediaRewind -> { turn(false); true }
                    Key.DirectionDown -> { panel = "controls"; true }
                    Key.DirectionCenter, Key.Enter, Key.NumPadEnter -> {
                        val there = further
                        when {
                            there != null -> { further = null; revision = there.revision; scope.launch { go(there.href, offset = there.offset) } }
                            else -> panel = "controls"
                        }
                        true
                    }
                    Key.Menu -> { panel = "controls"; true }
                    else -> false
                }
            }.focusable(panel == null),
        ) {
            Row(Modifier.fillMaxWidth().padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(stringResource(Res.string.tv_reader_title_chapter, open.title, chapter), wp.sizes.typeSmallSize, c.text3, Modifier.weight(1f), maxLines = 1)
                val ahead = further
                if (panel == null && ahead != null) WpText(
                    stringResource(Res.string.tv_reader_further, number(numberOf(open.sections.indexOfFirst { it.href == ahead.href }.coerceAtLeast(0)))),
                    wp.sizes.typeSmallSize, c.text1, Modifier.semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite },
                    weight = FontWeight.Medium, maxLines = 1)
                else if (panel == null) WpText(stringResource(Res.string.tv_reader_select_for_controls), wp.sizes.typeFootnoteSize, c.text4)
            }
            LazyColumn(
                state = list,
                modifier = Modifier.weight(1f).fillMaxWidth(),
                userScrollEnabled = false,
                contentPadding = PaddingValues(bottom = 200.dp),
                verticalArrangement = Arrangement.spacedBy(gap),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                itemsIndexed(paras, key = { _, p -> "$href@${p.offset}" }) { _, p ->
                    val marks = chapterMarks
                    val opening = remember(marks) { firstBody(marks.orEmpty()) }
                    val set = remember(p.offset, marks, size, look.dropCaps) {
                        setting(p.offset, p.offset + p.text.length, p.text, marks, size, c.text1.copy(alpha = 0.72f), look.dropCaps)
                    }
                    val cited = stringResource(Res.string.tv_reader_cited)
                    androidx.compose.foundation.layout.Column(Modifier.widthIn(max = measure)) {
                        for (figure in set.figures) BookPicture(client, open.editionId, figure, max = 560.dp, display = true)
                        WpText(p.text, set.heading?.let { headingSize(it, size) } ?: if (set.epigraph) epigraphSize(size) else size,
                            if (set.epigraph) c.text1.copy(alpha = 0.82f) else c.text1,
                            Modifier.fillMaxWidth().then(if (set.heading != null || p.citation != null) Modifier.semantics {
                                if (set.heading != null) heading()
                                if (p.citation != null) stateDescription = cited
                            } else Modifier),
                            book = look.serif, lineHeight = if (set.heading != null) 1.25f else look.lineHeight(wp.sizes.typeReadingLineHeight),
                            weight = if (set.heading != null) FontWeight.SemiBold else FontWeight.Normal,
                            align = when { set.epigraph -> TextAlign.Center; look.justify && set.heading == null -> TextAlign.Justify; else -> TextAlign.Start },
                            marks = listOfNotNull(p.citation), mark = c.text1.copy(alpha = 0.16f), spans = set.spans,
                            family = family,
                            letterSpacing = if (set.heading == null) layout.letterEm * size else 0f,
                            wordSpacing = if (set.heading == null) layout.wordEm * size else 0f,
                            indent = if (layout.indents(p.offset, opening, set.heading != null, set.epigraph)) layout.indentEm else 0f,
                            hyphens = layout.hyphens && set.heading == null)
                        // A remote can't point at a note number, so a note's words stand under its paragraph, small.
                        for ((_, words) in set.notes) WpText(words, maxOf(26f, size * 0.72f), c.text2, Modifier.fillMaxWidth().padding(top = 10.dp),
                            book = look.serif, lineHeight = 1.4f)
                    }
                }
            }
        }
        // The page dims behind the controls so the remote's focus reads clearly.
        if (panel != null) Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = if (panel == "controls") 0.74f else 0.62f)))
        if (panel == "xray") Box(Modifier.fillMaxSize().background(Wash.of(c.canvas)))
        when (panel) {
            "controls" -> CompositionLocalProvider(LocalGlass provides glass) {
                // The chapter is named the same way in every mode (#73).
                RemotePlayer(model, ReadMode.PAGE, open.title, chapter, ::selectMode,
                    progress, chapterLine(progress, left), bookLabel, brief = chapterBrief(progress, left),
                    // The scrubber covers this chapter only.
                    target = if (count == 0) null else SeekTarget(
                        label = { f -> tr(Res.string.tv_reader_percent_of_chapter_n, percent(f), chapterShown) },
                        move = { f ->
                            val dest = (f * count).toInt().coerceIn(0, count - 1)
                            val i = paras.indexOfLast { it.offset <= dest }.coerceAtLeast(0)
                            scope.launch { list.scrollToItem(i) }
                        },
                    ),
                    display = pageMenu(look) { panel = "type" },
                    // Ask, X-Ray and Talk are Intelligence: gone when the owner turned it off for this reader.
                    actions = listOfNotNull(
                        PageAction(WpIcons.list, stringResource(Res.string.tv_reader_contents)) { panel = "contents" },
                        // A TV has no selection: its Ask is about the page on screen, in a chat kept in Chats (#211).
                        if (model.canAsk) PageAction(WpIcons.messageCircle, stringResource(Res.string.tv_reader_ask_page)) { panel = null; model.ask(bookId = bookId, title = open.title) } else null,
                        if (model.canAsk) PageAction(WpIcons.sparkles, stringResource(Res.string.tv_reader_xray)) { panel = "xray" } else null,
                    ) + listOfNotNull(talk?.takeIf { model.canAsk }?.let { voice -> PageAction(WpIcons.audioLines, talkLabel) {
                        val from = list.firstVisibleItemIndex.coerceAtLeast(0)
                        val p = paras.drop(from).take(4).firstOrNull { it.text.trim().length >= 40 } ?: paras.getOrNull(from)
                        if (p != null && talker != null) {
                            voice.start(VoicePassage(talker, bookId, open.title, chapter, href, p.offset,
                                p.text.replace(Regex("\\s+"), " ").trim().take(280)))
                            fromTalk = false
                            panel = "talk"
                        }
                    } }),
                    focusAction = if (fromTalk && talk != null) talkLabel else null,
                    more = listOf(
                        MenuRow(stringResource(Res.string.tv_reader_bookmarks), icon = WpIcons.bookmark) { panel = "bookmarks" },
                        MenuRow(stringResource(if (model.platform.canListen) Res.string.tv_reader_speak_note else Res.string.tv_reader_note), icon = WpIcons.notebookPen) { panel = "note" },
                        MenuRow(stringResource(Res.string.tv_reader_about_book), icon = WpIcons.book) { panel = null; model.open(Route.Book(bookId, open.title)) },
                    ) + readerViews.map { view ->
                        MenuRow((view.node as? wordperch.client.ViewNode.Section)?.title ?: view.pluginName, icon = WpIcons.puzzle) {
                            pluginView = view; panel = "plugin"
                        }
                    })
            }
            "contents" -> TvContents(open, href, completed, { h -> info[h]?.minutesAt() ?: 0 }, ::numberOf, Modifier.align(Alignment.TopStart),
                chapterLine(progress, left) to bookLabel) { s -> panel = null; scope.launch { go(s.href) } }
            // The chapter's end: Complete chapter records it and opens the next; Look back opens its debrief.
            "end" -> {
                val focus = remember { FocusRequester() }
                val number = numbers[href]
                val last = next == null
                Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    Box(Modifier.clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(horizontal = 80.dp, vertical = 20.dp)) {
                        ChapterEndStep(number, chapterMarks?.firstOrNull { it.kind == "heading" }?.let { m -> paras.firstOrNull { it.offset <= m.start && m.start < it.offset + it.text.length }?.text?.trim() }
                            ?.takeUnless { t -> Regex("^(chapter|part)\\s+[\\divxlc]+\\.?$", RegexOption.IGNORE_CASE).matches(t) },
                            last = last, done = href in completed, busy = completing || busy,
                            onComplete = {
                                completing = true
                                scope.launch {
                                    try {
                                        complete(href, said = true)
                                        val target = next
                                        if (target == null) { panel = null; model.open(Route.Finished(bookId, open.title)) }
                                        else { go(target.href); panel = null }
                                    } finally { completing = false }
                                }
                            },
                            onLookBack = if (number != null && lookBack) { { panel = null; model.open(Route.Debrief(bookId, open.title, number)) } } else null,
                            focus = focus)
                    }
                }
                LaunchedEffect(Unit) { runCatching { delay(80); focus.requestFocus() } }
            }
            // What a plugin adds to the reader (#107), drawn from its data with the kit; Back returns to the controls.
            "plugin" -> pluginView?.let { view -> TvPluginPanel(model, view, bookId, href, Modifier.align(Alignment.TopStart)) }
            "bookmarks" -> {
                val top = paras.getOrNull(list.firstVisibleItemIndex)
                val marked = top?.let { p -> marks.firstOrNull { it.href == href && it.offset == p.offset } }
                TvBookmarks(marks.sortedWith(compareBy({ b -> open.sections.indexOfFirst { it.href == b.href } }, { it.offset })), marked != null,
                    Modifier.align(Alignment.TopStart),
                    onToggle = {
                        scope.launch {
                            if (marked != null) runCatching { client.deleteBookmark(marked.id, display = true) }.onSuccess { marks.removeAll { it.id == marked.id } }
                            else if (top != null) runCatching {
                                client.addBookmark(bookId, ReaderBookmarkInput(href, top.offset, top.text.replace(Regex("\\s+"), " ").take(140).ifBlank { chapter }), display = true)
                            }.onSuccess { saved -> marks.removeAll { it.id == saved.id }; marks.add(saved) }
                                .onFailure { model.notice = tr(Res.string.tv_reader_bookmark_failed, failure(it).message) }
                        }
                    }) { b -> panel = null; scope.launch { go(b.href, offset = b.offset) } }
            }
            "type" -> TvDisplay(look, open.title, Modifier.align(Alignment.TopEnd), pdf = open.layout == "pdf",
                typefaces = ReaderTypefaces.fonts?.families?.keys?.toList().orEmpty())
            "talk" -> talk?.let { voice ->
                Column(Modifier.align(Alignment.BottomStart).padding(start = wp.sizes.spaceMarginX.dp, bottom = 60.dp).width(1100.dp)
                    .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(36.dp),
                    verticalArrangement = Arrangement.spacedBy(18.dp)) {
                    WpText(stringResource(Res.string.tv_reader_talk_title), 34f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                    VoicePanel(voice, Modifier.fillMaxWidth()) { fromTalk = true; panel = "controls" }
                }
            }
            "note" -> {
                // Pinned to the first paragraph of prose on the page, past a chapter's heading; it stays put while the panel is open.
                val p = remember {
                    val from = list.firstVisibleItemIndex.coerceAtLeast(0)
                    paras.drop(from).take(4).firstOrNull { it.text.trim().length >= 40 } ?: paras.getOrNull(from)
                }
                if (p == null) panel = null
                else TvSpokenNote(model, client, bookId, TvPassage(href, p.offset, p.text, numberOf(index)), Modifier.align(Alignment.BottomStart)) { said ->
                    panel = null; model.notice = said
                }
            }
            "xray" -> {
                val shown = list.layoutInfo.visibleItemsInfo.mapNotNull { paras.getOrNull(it.index) }
                val place = XrayPlace(href, shown.minOfOrNull { it.offset }, shown.maxOfOrNull { it.offset + it.text.length })
                TvXray(model, client, bookId, open.title, place, book.detail?.enrichments.orEmpty(), chapterNumber, xrayName, { xrayName = it },
                    Modifier.align(Alignment.BottomStart)) { target, offset ->
                    panel = null; xrayName = null
                    scope.launch { go(target, offset = offset) }
                }
            }
        }
    }
    LaunchedEffect(panel) { if (panel == null) runCatching { pageFocus.requestFocus() } }
}

/** A dark wash from the bottom of the screen, under the controls. */
private object Wash {
    fun of(canvas: Color) = androidx.compose.ui.graphics.Brush.verticalGradient(
        0f to Color.Transparent, 0.4f to canvas.copy(alpha = 0.5f), 0.62f to canvas.copy(alpha = 0.94f), 1f to canvas,
    )
}

/** The reader's bookmarks, with marking this page first; Select on a bookmark goes there. */
@Composable
private fun TvPluginPanel(model: AppModel, view: wordperch.client.PluginViewOut, bookId: String, href: String, modifier: Modifier) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    Column(modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 60.dp, bottom = 60.dp).width(720.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        WpText((view.node as? wordperch.client.ViewNode.Section)?.title ?: view.pluginName, 34f, c.text1, weight = FontWeight.SemiBold)
        Box(Modifier.focusRequester(first).focusGroup()) {
            wordperch.ui.screens.settings.PluginView(model, view, "reader", Modifier.fillMaxWidth(), bookId, href, card = false)
        }
    }
    LaunchedEffect(Unit) { runCatching { delay(80); first.requestFocus() } }
}

@Composable
private fun TvBookmarks(marks: List<ReaderBookmark>, marked: Boolean, modifier: Modifier, onToggle: () -> Unit, onPick: (ReaderBookmark) -> Unit) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    Column(modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 60.dp, bottom = 60.dp).width(720.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            WpText(stringResource(Res.string.tv_reader_bookmarks), 34f, c.text1, Modifier.weight(1f), weight = FontWeight.SemiBold)
            WpText(pluralStringResource(Res.plurals.tv_reader_bookmark_count, marks.size, number(marks.size)), wp.sizes.typeSmallSize, c.text3)
        }
        WpButton(stringResource(if (marked) Res.string.tv_reader_remove_bookmark else Res.string.tv_reader_add_bookmark), onToggle, Modifier.focusRequester(first),
            kind = ButtonKind.SECONDARY, icon = WpIcons.bookmark)
        if (marks.isEmpty()) WpText(stringResource(Res.string.tv_reader_bookmarks_empty), 24f, c.text3, lineHeight = 34f / 24f)
        LazyColumn(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            items(marks, key = { it.id }) { b ->
                val f = rememberInteraction()
                Column(Modifier.fillMaxWidth().wpTap(f, { onPick(b) }).clip(RoundedCornerShape(wp.sizes.radiusRow.dp))
                    .background(if (f.focused) c.primary else Color.Transparent).padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(b.chapter?.let { stringResource(Res.string.tv_reader_chapter, number(it)) } ?: stringResource(Res.string.tv_reader_bookmark), 26f, if (f.focused) c.textOnPrimary else c.text1, weight = FontWeight.Medium, maxLines = 1)
                    WpText(b.excerpt, 22f, if (f.focused) c.textOnPrimary else c.text3, book = true, maxLines = 2)
                }
            }
        }
    }
    LaunchedEffect(Unit) { runCatching { delay(80); first.requestFocus() } }
}

/** The chapters, the current one marked; Select jumps there. */
@Composable
private fun TvContents(open: DisplayBookOpen, href: String, completed: Set<String>, minutesOf: (String) -> Int, numberOf: (Int) -> Int, modifier: Modifier,
    progress: Pair<String, String>, onPick: (wordperch.client.SectionInfo) -> Unit) {
    val c = wp.colors
    val current = open.sections.indexOfFirst { it.href == href }.coerceAtLeast(0)
    val list = rememberLazyListState((current - 3).coerceAtLeast(0))
    val here = remember { FocusRequester() }
    Column(modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 60.dp, bottom = 60.dp).width(620.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            WpText(stringResource(Res.string.tv_reader_contents), 34f, c.text1, Modifier.weight(1f), weight = FontWeight.SemiBold)
            val sections = open.sections.count { it.length > 0 }
            WpText(pluralStringResource(Res.plurals.tv_reader_chapter_count, sections, number(sections)), wp.sizes.typeSmallSize, c.text3)
        }
        // The player bar is the line alone; the chapter's and the book's numbers live here (#73).
        wordperch.ui.screens.reader.ProgressSummary(progress.first, progress.second, tv = true)
        LazyColumn(state = list, verticalArrangement = Arrangement.spacedBy(4.dp)) {
            itemsIndexed(open.sections, key = { _, s -> s.href }) { i, s ->
                if (s.length == 0) return@itemsIndexed
                val f = rememberInteraction()
                val on = i == current
                Row(
                    Modifier.fillMaxWidth().then(if (on) Modifier.focusRequester(here) else Modifier).wpTap(f, { onPick(s) })
                        .clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(if (f.focused) c.primary else Color.Transparent)
                        .padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    val ink = if (f.focused) c.textOnPrimary else c.text1
                    val done = stringResource(Res.string.tv_reader_completed)
                    if (on) Box(Modifier.padding(end = 14.dp).size(10.dp).clip(CircleShape).background(c.position))
                    WpText(stringResource(Res.string.tv_reader_chapter, number(numberOf(i))), 26f, ink, Modifier.weight(1f), weight = FontWeight.Medium, maxLines = 1)
                    if (s.href in completed) wordperch.ui.kit.WpIconView(WpIcons.check, 24f, if (f.focused) c.textOnPrimary else c.text3,
                        Modifier.padding(end = 16.dp).semantics { contentDescription = done })
                    minutesOf(s.href).takeIf { it > 0 }?.let { m -> WpText(stringResource(Res.string.tv_reader_minutes, number(m)), 20f, if (f.focused) c.textOnPrimary else c.text3, maxLines = 1) }
                }
            }
        }
    }
    LaunchedEffect(Unit) { runCatching { delay(80); here.requestFocus() } }
}

private val tvScales = listOf(0.8f, 0.9f, 1f, 1.15f, 1.3f, 1.5f)

/** Display: how the page is set on this TV. Left and right change the focused setting. */
@Composable
internal fun TvDisplay(look: ReaderLook, title: String, modifier: Modifier, pdf: Boolean = false, pages: Boolean = false,
    comic: wordperch.ui.screens.reader.ComicPrefs? = null,
    /** The reader's own typefaces, which the Font row steps through after WordPerch's two (#144). */
    typefaces: List<String> = emptyList()) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    Column(modifier.padding(end = wp.sizes.spaceMarginX.dp, top = 90.dp).width(640.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(24.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.padding(start = 12.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText(stringResource(Res.string.tv_reader_display), 32f, c.text1, Modifier.weight(1f), weight = FontWeight.SemiBold)
            WpText(stringResource(Res.string.tv_reader_display_note), 20f, c.text3)
        }
        // A text PDF reads as text, or as its pages in their original layout (#124).
        if (pdf) DisplayRow(stringResource(Res.string.tv_reader_show), stringResource(if (pages) Res.string.tv_reader_original else Res.string.tv_reader_text), Modifier.focusRequester(first)) { look.original(!pages) }
        // A comic reads one way or the other, a page or two at a time, kept for its series on this TV (#125).
        if (comic != null) {
            DisplayRow(stringResource(Res.string.tv_reader_direction), stringResource(if (comic.rtl) Res.string.tv_reader_rtl else Res.string.tv_reader_ltr), Modifier.focusRequester(first)) {
                comic.direction(if (comic.rtl) "ltr" else "rtl")
            }
            val two = comic.layout(wide = true) != "single"
            DisplayRow(stringResource(Res.string.tv_reader_pages), stringResource(if (two) Res.string.tv_reader_two_pages else Res.string.tv_reader_one_page)) { comic.layout(if (two) "single" else "two") }
            WpText(stringResource(Res.string.tv_reader_comic_kept), 18f, c.text3,
                Modifier.padding(start = 12.dp, top = 12.dp, end = 12.dp), lineHeight = 1.4f)
            LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
            return@Column
        }
        if (pages) {
            WpText(stringResource(if (pdf) Res.string.tv_reader_pdf_pages else Res.string.tv_reader_pdf_scanned), 18f, c.text3,
                Modifier.padding(start = 12.dp, top = 12.dp, end = 12.dp), lineHeight = 1.4f)
            LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
            return@Column
        }
        val theme = pageThemes.indexOf(look.theme).coerceAtLeast(0)
        DisplayRow(stringResource(Res.string.tv_reader_theme), look.theme.label, if (pdf) Modifier else Modifier.focusRequester(first)) { d -> look.theme(pageThemes[(theme + d).mod(pageThemes.size)]) }
        val scale = tvScales.indexOfFirst { it >= look.scale - 0.01f }.takeIf { it >= 0 } ?: 2
        DisplayRow(stringResource(Res.string.tv_reader_text_size), null, dots = scale to tvScales.size) { d -> look.scale(tvScales[(scale + d).coerceIn(0, tvScales.size - 1)]) }
        val faces = listOf("newsreader" to "Newsreader", "inter" to "Inter") + typefaces.map { "font:$it" to it } // i18n-ignore: typeface names
        val face = faces.indexOfFirst { it.first == look.font }.coerceAtLeast(0)
        DisplayRow(stringResource(Res.string.tv_reader_font), faces[face].second) { d -> look.typeface(faces[(face + d).mod(faces.size)].first) }
        // A remote steps through each control's presets; a custom value set on this TV's look stays until one is picked.
        for (control in PageLayout.all) {
            val stored = look.stored(control)
            val at = control.presets.indexOfFirst { it.first == control.choice(stored) }
            DisplayRow(control.title, control.label(stored)) { d ->
                val from = if (at >= 0) at else control.presets.indexOfFirst { it.first == control.default }
                look.set(control, control.presets[(from + d).coerceIn(0, control.presets.size - 1)].first)
            }
        }
        DisplayRow(stringResource(Res.string.tv_reader_alignment), stringResource(if (look.justify) Res.string.tv_reader_justified else Res.string.tv_reader_left)) { look.justify(!look.justify) }
        WpText(stringResource(if (look.ownLook) Res.string.tv_reader_own_look else Res.string.tv_reader_shared_look, title), 18f, c.text3,
            Modifier.padding(start = 12.dp, top = 12.dp, end = 12.dp), lineHeight = 1.4f)
        if (look.ownLook) Row(Modifier.padding(start = 12.dp, top = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpButton(stringResource(Res.string.tv_reader_use_for_every_book), look::useForEveryBook, kind = ButtonKind.SECONDARY)
            WpButton(stringResource(Res.string.tv_reader_use_default), look::useDefault, kind = ButtonKind.SECONDARY)
        }
    }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
}

/** One Display setting. Select steps it forward; left and right step it either way. */
@Composable
private fun DisplayRow(label: String, value: String?, modifier: Modifier = Modifier, dots: Pair<Int, Int>? = null, change: (Int) -> Unit) {
    val c = wp.colors
    val f = rememberInteraction()
    val ink = if (f.focused) c.textOnPrimary else c.text1
    val dim = if (f.focused) c.textOnPrimary.copy(alpha = 0.7f) else c.text3
    Row(
        modifier.fillMaxWidth().onPreviewKeyEvent { e ->
            if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
            when (e.key) {
                Key.DirectionLeft -> { change(-1); true }
                Key.DirectionRight -> { change(1); true }
                else -> false
            }
        }.wpTap(f, { change(1) }).clip(RoundedCornerShape(wp.sizes.radiusRow.dp)).background(if (f.focused) c.primary else Color.Transparent)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WpText(label, 24f, ink, Modifier.weight(1f), weight = FontWeight.Medium, maxLines = 1)
        if (f.focused) WpIconView(WpIcons.chevronLeft, 20f, dim, Modifier.padding(end = 10.dp))
        if (dots != null) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText("A", 18f, dim)
                repeat(dots.second) { i -> Box(Modifier.size(10.dp).clip(CircleShape).background(if (i <= dots.first) ink else dim.copy(alpha = 0.35f))) }
                WpText("A", 28f, dim)
            }
        } else WpText(value.orEmpty(), 22f, dim, maxLines = 1)
        if (f.focused) WpIconView(WpIcons.chevronRight, 20f, dim, Modifier.padding(start = 10.dp))
    }
}

/**
 * X-Ray on TV: the people and places met so far, on this page, in this chapter or in the book so far,
 * and a page for each. Built on the reader's server and cut at their place before it reaches the TV.
 */
@Composable
private fun TvXray(
    model: AppModel, client: WordPerchClient, bookId: String, title: String, place: XrayPlace, guide: List<Enrichment>, chapter: Int,
    person: String?, onPerson: (String?) -> Unit, modifier: Modifier, onJump: (String, Int) -> Unit,
) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    var which by remember { mutableStateOf("chapter") }
    var round by remember { mutableIntStateOf(0) }
    var index by remember(which, round) { mutableStateOf<XrayIndex?>(null) }
    LaunchedEffect(which, round) { index = runCatching { client.xray(bookId, which, place.href, place.from, place.to, display = true) }.getOrNull() ?: XrayIndex(null, which) }
    Column(modifier.fillMaxWidth().padding(start = wp.sizes.spaceMarginX.dp, end = wp.sizes.spaceMarginX.dp, bottom = 70.dp), verticalArrangement = Arrangement.spacedBy(24.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            WpIconView(WpIcons.sparkles, 28f, c.text1)
            WpText(person ?: stringResource(Res.string.tv_reader_xray), 32f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            if (person == null) listOf("page" to Res.string.tv_reader_this_page, "chapter" to Res.string.tv_reader_this_chapter, "book" to Res.string.tv_reader_book_so_far).forEach { (k, label) ->
                WpChip(stringResource(label), which == k, { which = k })
            }
            Spacer(Modifier.weight(1f))
            Row(Modifier.clip(RoundedCornerShape(50)).background(c.fill2).padding(horizontal = 18.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpIconView(WpIcons.shieldCheck, 18f, c.text2)
                WpText(stringResource(Res.string.tv_reader_up_to_chapter, number(index?.upTo ?: chapter)), 20f, c.text1, weight = FontWeight.SemiBold)
            }
        }
        if (person != null) {
            TvXrayPerson(model, client, bookId, title, person, onOpen = onPerson, onJump = onJump)
            return@Column
        }
        val x = index
        val entries = x?.entries.orEmpty()
        if (x?.behind == true) CatchUp(client, bookId, display = true, Modifier.widthIn(max = 760.dp)) { round++ }
        when {
            x == null -> Skeletons(1)
            entries.isEmpty() && (which != "book" || guide.isEmpty()) -> Box(Modifier.focusRequester(first).focusable()) {
                WpStateBlock(WpIcons.sparkles, stringResource(if (x.upTo == null) Res.string.tv_reader_start_reading_first else Res.string.tv_reader_nobody_yet),
                    stringResource(if (x.upTo == null) Res.string.tv_reader_xray_fills_in else when (which) {
                        "page" -> Res.string.tv_reader_nobody_on_page; "chapter" -> Res.string.tv_reader_nobody_in_chapter
                        else -> Res.string.tv_reader_nobody_in_book }))
            }
            else -> LazyRow(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                itemsIndexed(entries, key = { _, e -> e.kind + e.name }) { i, e ->
                    TvXrayCard(e.name, stringResource(if (e.kind == "place") Res.string.tv_reader_place else Res.string.tv_reader_person), xrayLine(e, which),
                        if (i == 0) Modifier.focusRequester(first) else Modifier) { onPerson(e.name) }
                }
                if (which == "book") itemsIndexed(guide, key = { _, e -> "g" + e.fieldKey }) { i, e ->
                    TvXrayCard(e.title, e.category, e.valueText, if (i == 0 && entries.isEmpty()) Modifier.focusRequester(first) else Modifier,
                        if (e.quoteHref.isNotBlank()) ({ onJump(e.quoteHref, 0) }) else null)
                }
            }
        }
    }
    LaunchedEffect(index, person) { if (person == null && index != null) runCatching { delay(80); first.requestFocus() } }
}

/** One person or place on TV: mentions by chapter up to the reader's, who they're with, and moments to jump to. */
@Composable
private fun TvXrayPerson(model: AppModel, client: WordPerchClient, bookId: String, title: String, name: String,
                         onOpen: (String) -> Unit, onJump: (String, Int) -> Unit) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    val selection = wordperch.ui.screens.reader.rememberXraySelection(model, client, bookId, name)
    val person = selection.person ?: run {
        if (selection.error == null) Skeletons(1) else WpText(stringResource(Res.string.tv_reader_xray_failed, name, selection.error.orEmpty()), 22f, c.text2, Modifier.semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite })
        return
    }
    Row(horizontalArrangement = Arrangement.spacedBy(40.dp)) {
        Column(Modifier.width(560.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            WpText(person.mentionSummary(), 22f, c.text2)
            if (person.chapters.count { it > 0 } > 1) ChapterStrip(person.chapters)
            val about = selection.result?.about
            val message = when {
                about != null -> about.because ?: about.facts.firstOrNull()
                selection.request != null -> stringResource(Res.string.tv_reader_preparing)
                selection.notice != null -> selection.notice
                person.offer != null -> stringResource(Res.string.tv_reader_describe_uses, person.offer?.model.orEmpty())
                else -> null
            }
            // The wait, a Stop, a refusal and the description are each read out as they change (#31).
            if (message != null) WpText(message, 22f, if (about != null) c.text1 else c.text2,
                Modifier.semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }, book = about != null, lineHeight = 1.45f, maxLines = 5)
            androidx.compose.foundation.layout.FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                WpButton(selection.action, {
                    selection.activate { model.ask(tr(if (person.kind == "place") Res.string.tv_reader_what_is else Res.string.tv_reader_who_is, name), bookId, title) }
                }, Modifier.focusRequester(first), kind = ButtonKind.SECONDARY, icon = if (selection.request == null) WpIcons.sparkles else null)
                person.connections.take(3).forEach { link -> WpChip(link.name, false, { onOpen(link.name) }) }
            }
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            itemsIndexed(person.moments, key = { i, _ -> i }) { _, m ->
                TvXrayCard(stringResource(Res.string.tv_reader_chapter, number(m.chapter)), stringResource(Res.string.tv_reader_moment), m.quote, Modifier) { onJump(m.href, m.start) }
            }
        }
    }
    LaunchedEffect(person) { runCatching { delay(80); first.requestFocus() } }
}

@Composable
private fun TvXrayCard(title: String, kind: String, body: String, modifier: Modifier, open: (() -> Unit)?) {
    val c = wp.colors
    val f = rememberInteraction()
    val ink = if (f.focused) c.textOnPrimary else c.text1
    val dim = if (f.focused) c.textOnPrimary.copy(alpha = 0.72f) else c.text3
    Column(
        modifier.width(if (f.focused) 420.dp else 260.dp).wpTap(f, open)
            .clip(RoundedCornerShape(wp.sizes.radiusCard.dp)).background(if (f.focused) c.primary else Color.Transparent).padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        WpText(title, 30f, ink, book = true, weight = FontWeight.Medium, maxLines = 2)
        WpText(kind, 20f, dim, weight = FontWeight.SemiBold, maxLines = 1)
        WpText(body, 20f, if (f.focused) ink else dim, Modifier.padding(top = 4.dp), lineHeight = 1.45f, maxLines = if (f.focused) 6 else 2)
    }
}

/** Focus on TV: one word at a time at the reader's pace. Select pauses; left and right go a sentence; up and down set the pace. */
@Composable
private fun TvFocus(
    model: AppModel, look: ReaderLook, sentences: Boolean, bookId: String, title: String, chapter: String, choose: (ReadMode) -> Unit,
    href: String, paras: List<Para>, from: Pair<Int, Int>, remote: kotlinx.coroutines.flow.Flow<String>, onPlaying: (Boolean) -> Unit,
    hasNext: Boolean, onNext: suspend () -> Boolean, onAt: (Int, Int, Int) -> Unit,
    onChapterEnd: () -> Unit = {}, bookLabel: String = "",
) {
    val c = wp.colors
    val focus = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    var at by remember(href) { mutableIntStateOf(from.first) }
    val line = remember(href, at) { FocusLine(paras.getOrNull(at)?.text.orEmpty()) }
    val list = line.words
    var word by remember(href) { mutableIntStateOf(line.wordAt(from.second)) }
    var seek by remember { mutableIntStateOf(0) }
    var playing by remember(bookId) { mutableStateOf(false) }
    KeepAwake(model, playing)
    var countdown by remember { mutableStateOf(model.tourNext) }
    val wpm = look.pace
    val n = word.coerceIn(0, list.lastIndex.coerceAtLeast(0))
    val shownWords = if (sentences) sentenceSpan(list, n) else if (look.focusVoice) 1 else look.focusWords
    val current = list.subList(n, (n + shownWords).coerceAtMost(list.size)).joinToString(" ")
    val sentence = if (playing) "" else line.context(n)
    var started by remember(bookId) { mutableStateOf(false) }
    LaunchedEffect(href, at, n, playing, seek) {
        if (playing || seek != 0) started = true
        if (!started) return@LaunchedEffect
        val start = line.start(n)
        onAt(at, start, if (playing) line.end(n + shownWords - 1) else start)
    }
    LaunchedEffect(playing) { onPlaying(playing) }
    LaunchedEffect(remote) { remote.collect { a ->
        if (countdown) countdown = false
        when (a) { "pause" -> playing = false; "play" -> playing = true }
    } }
    FocusClock(line, playing, look, sentences, model.platform.speaker, seek, { word }, { word = it }) {
        if (at < paras.lastIndex) { at++; word = 0 }
        else { playing = false; countdown = hasNext; word = n; if (!hasNext) onChapterEnd() }
    }
    // The pace shows for a moment when up or down changes it, then the screen is the word again.
    var paceShown by remember { mutableStateOf(false) }
    val initialPace = remember { wpm }
    LaunchedEffect(wpm) { if (wpm != initialPace || paceShown) { paceShown = true; delay(1500); paceShown = false } }
    // How far through the chapter.
    val count = remember(paras) { paras.lastOrNull()?.let { it.offset + it.text.length } ?: 0 }
    val left = count - (paras.getOrNull(at)?.offset ?: 0) - line.start(n)
    val minutes = kotlin.math.ceil(left / (wpm * 6f)).toInt().coerceAtLeast(1)
    val shown = if (count == 0) 0f else (count - left).toFloat() / count
    fun destination(f: Float): Pair<Int, Int> {
        val dest = (f * count).toInt().coerceIn(0, count - 1)
        val i = paras.indexOfLast { it.offset <= dest }.coerceAtLeast(0)
        return i to FocusLine(paras[i].text).wordAt(dest - paras[i].offset)
    }
    var preview by remember(href, playing) { mutableStateOf<Pair<Int, Int>?>(null) }
    val passage = remember(preview, paras) { preview?.let { FocusLine(paras[it.first].text) } }
    val sampleIndex = preview?.second ?: 0
    val peek = passage?.sample(sampleIndex, shownWords)
    val context = passage?.context(sampleIndex) ?: sentence
    fun back() {
        if (n < 3 && line.sentenceStart(n) == 0 && at > 0) {
            at--
            val previous = FocusLine(paras[at].text)
            word = previous.sentenceStart(previous.words.lastIndex)
        } else word = line.previous(n)
        seek++
    }
    fun ahead() {
        val next = line.next(n)
        if (next < list.size) word = next else if (at < paras.lastIndex) { at++; word = 0 }
        seek++
    }
    val glass = rememberWpGlass()
    Box(Modifier.fillMaxSize().wpGlassSource(glass).background(c.canvas).focusRequester(focus).onKeyEvent { e ->
        if (!playing || e.type != KeyEventType.KeyDown) return@onKeyEvent false
        when (e.key) {
            Key.DirectionCenter, Key.Enter, Key.NumPadEnter, Key.MediaPlayPause, Key.Spacebar -> { playing = false; true }
            Key.DirectionLeft, Key.MediaRewind -> { back(); true }
            Key.DirectionRight, Key.MediaFastForward -> { ahead(); true }
            // Down brings the bar, as in Page and Listen (#73); the pace is on the bar.
            Key.DirectionDown -> { playing = false; true }
            else -> false
        }
    }.focusable(playing)) {
        if (paceShown && playing) WpText(stringResource(Res.string.tv_reader_wpm, number(wpm)), 25f, c.text2, Modifier.align(Alignment.TopCenter).padding(top = 70.dp))
        if (sentences) WpText(peek ?: current, 44f, c.text1, Modifier.align(Alignment.Center).padding(horizontal = 160.dp).fillMaxWidth()
            .semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }, book = true, align = TextAlign.Center, lineHeight = 1.4f)
        // The word on its fixed point: ticks, slot and ticks are fixed heights, so nothing that changes can move it.
        if (!sentences) Column(Modifier.align(androidx.compose.ui.BiasAlignment(0f, -0.1f)).fillMaxWidth().padding(horizontal = 120.dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.width(3.dp).height(36.dp).background(c.text4))
            Box(Modifier.fillMaxWidth().height(168.dp), contentAlignment = Alignment.Center) {
                val size = when (shownWords) { 3 -> 80f; 2 -> 96f; else -> 112f }
                PinnedWord(peek ?: current, size, look.focusSerif, phrase = shownWords > 1)
            }
            Box(Modifier.width(3.dp).height(36.dp).background(c.text4))
        }
        if (!playing && !sentences && model.style.value.sentence) WpText(context, 34f, c.text2,
            Modifier.align(androidx.compose.ui.BiasAlignment(0f, 0.255f)).widthIn(max = 1220.dp),
            book = true, italic = true, align = TextAlign.Center, lineHeight = 1.4f, maxLines = 2)
        // One gold hairline along the bottom edge: the only thing besides the word while it plays.
        if (playing) Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(4.dp).background(c.fill2)) {
            Box(Modifier.fillMaxWidth(shown).height(4.dp).background(c.position))
        }
    }
    if (countdown) NextChapter(model, bookId, title, chapter.filter { it.isDigit() }.toIntOrNull(),
        onNext = { scope.launch { playing = onNext(); countdown = false } }, onStay = { countdown = false }, onComplete = onChapterEnd)
    else androidx.compose.animation.AnimatedVisibility(!playing, enter = androidx.compose.animation.EnterTransition.None,
        exit = if (wp.reduceMotion) androidx.compose.animation.ExitTransition.None else
            androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(wordperch.ui.tokens.Motion.EXIT))) {
        CompositionLocalProvider(LocalGlass provides glass) {
            RemotePlayer(model, ReadMode.FOCUS, title, chapter, choose, shown, chapterLine(shown, minutes),
                bookLabel, focusDisplay(look), Transport(false, { playing = true }, ::back, ::ahead),
                stringResource(Res.string.tv_reader_wpm, number(wpm)), { look.pace(look.speeds.getOrElse(look.speeds.indexOf(wpm) + 1) { look.speeds.first() }) },
                target = if (count <= 0) null else SeekTarget(
                    label = { tr(Res.string.tv_reader_percent_of_named, percent(it), chapter) },
                    move = { f ->
                        val (i, n) = destination(f)
                        at = i
                        word = n
                        seek++
                    },
                    preview = { preview = it?.let(::destination) },
                ), more = focusOptions(look, model.platform.speaker != null && !sentences), brief = chapterBrief(shown, minutes))
        }
    }
    LaunchedEffect(playing) { if (playing) focus.requestFocus() }
}
