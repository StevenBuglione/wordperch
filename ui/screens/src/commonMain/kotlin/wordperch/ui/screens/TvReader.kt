package wordperch.ui.screens

import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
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
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.graphics.graphicsLayer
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
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.heading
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
import wordperch.client.DisplayBookDetail
import wordperch.client.DisplayBookOpen
import wordperch.client.Enrichment
import wordperch.client.ReaderBookmark
import wordperch.ui.kit.WpChip
import wordperch.client.XrayPerson
import wordperch.client.XrayIndex
import wordperch.client.ReaderBookmarkInput
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpPage
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.tokens.Mode

/** A paragraph of a TV section: where it starts in the section text, and its words. */
private class Para(val offset: Int, val text: String)

private fun paragraphs(text: String): List<Para> {
    val out = mutableListOf<Para>()
    var at = 0
    for (line in text.split('\n')) {
        if (line.isNotBlank()) out += Para(at, line.trim())
        at += line.length + 1
    }
    return out
}

private class TvBook(val open: DisplayBookOpen, val detail: DisplayBookDetail?)

/**
 * The TV reader. The remote pages through the chapter; at the end of one it moves to the next.
 * Select opens the controls: Contents, Ask, Focus, X-Ray, Display and About the book. Back closes them.
 * The position saves to the reader's account as it changes.
 */
@Composable
internal fun TvReader(model: AppModel, route: Route.Reader) {
    val client = model.client ?: return
    val opened = rememberLoad(route.id, route.href, client) {
        val open = client.displayOpen(route.id)
        val target = route.href?.substringBefore('#')
        val book = if (target == null || target == open.href) open
        else client.displaySection(open.editionId, target).let { open.copy(href = it.href, offset = route.href.orEmpty().substringAfter('#', "0").toIntOrNull() ?: 0, text = it.text, sha256 = it.sha256) }
        TvBook(book, runCatching { client.displayDetail(route.id) }.getOrNull())
    }
    val look = remember(route.id) { ReaderLook(model.platform.store, route.id) }
    val theme = look.theme
    WpPage(if (theme.dark) Mode.DARK else Mode.PAPER, theme.page, theme.ink) {
        if (theme.page == null) Backdrop(model, route.id, quiet = true) else Box(Modifier.fillMaxSize().background(theme.page))
        when (val st = opened.state) {
            Load.Loading -> Box(Modifier.fillMaxSize().padding(wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
            is Load.Failed -> Failed(model, st, opened.retry, Modifier.fillMaxSize())
            is Load.Ready -> TvPages(model, client, route.id, st.value, look)
        }
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun TvPages(model: AppModel, client: WordPerchClient, bookId: String, book: TvBook, look: ReaderLook) {
    val open = book.open
    val c = wp.colors
    var href by remember(open) { mutableStateOf(open.href) }
    var paras by remember(open) { mutableStateOf(paragraphs(open.text)) }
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
    val chapters = open.sections.count { it.length > 0 }.coerceAtLeast(1)
    fun numberOf(i: Int): Int = open.sections.getOrNull(i)?.let { numbers[it.href] ?: it.chapter } ?: (open.sections.take(i + 1).count { it.length > 0 }).coerceAtLeast(1)
    val chapter = "Chapter ${numberOf(index)}"
    var busy by remember { mutableStateOf(false) }
    // Which panel is open over the page: controls, contents, type (Display), focus or xray.
    var panel by remember { mutableStateOf(model.tourPanel.also { model.tourPanel = null } ?: model.openXrayOn?.let { "xray" }) }
    // The person or place open in X-Ray, if any; Back returns to the list.
    var xrayName by remember { mutableStateOf(model.openXrayOn.also { model.openXrayOn = null }) }
    // Where Focus reached, so Back from it returns the page there.
    var focusAt by remember { mutableIntStateOf(-1) }
    // The reader's bookmarks in this book, which the phone and web share.
    val marks = remember(open) { androidx.compose.runtime.mutableStateListOf<ReaderBookmark>() }
    LaunchedEffect(open) { runCatching { client.bookmarks(bookId, display = true) }.onSuccess { marks.clear(); marks.addAll(it) } }

    // Back with the further-place offer showing stays here; set once the offer's state exists, below.
    val stayHere = remember { arrayOfNulls<() -> Boolean>(1) }
    DisposableEffect(Unit) {
        model.backStep = {
            when (panel) {
                null -> stayHere[0]?.invoke() ?: false
                "controls" -> { panel = null; true }
                "xray" -> { if (xrayName != null) xrayName = null else panel = "controls"; true }
                "focus", "listen" -> {
                    panel = null
                    val to = focusAt
                    if (to >= 0) scope.launch { list.scrollToItem(to.coerceIn(0, (paras.size - 1).coerceAtLeast(0))) }
                    true
                }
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
    LaunchedEffect(open, href) {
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
        val shown = paras.getOrNull(list.firstVisibleItemIndex)?.offset ?: 0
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
    LaunchedEffect(open, href) {
        snapshotFlow { list.firstVisibleItemIndex }.distinctUntilChanged().drop(1).debounce(1500).collect { i ->
            val p = paras.getOrNull(i) ?: return@collect
            save(href, p.offset)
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
    val top = paras.getOrNull(if (panel == "focus" || panel == "listen") focusAt.coerceAtLeast(list.firstVisibleItemIndex) else list.firstVisibleItemIndex)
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
            list.scrollToItem(at.coerceAtLeast(0))
            save(s.href, paras.getOrNull(at.coerceAtLeast(0))?.offset ?: 0)
        }
        busy = false
    }

    fun turn(forward: Boolean) = scope.launch {
        val page = list.layoutInfo.viewportSize.height * 0.85f
        val canMove = if (forward) list.canScrollForward else list.canScrollBackward
        if (canMove) {
            list.animateScrollBy(if (forward) page else -page)
            return@launch
        }
        val next = open.sections.getOrNull(index + if (forward) 1 else -1)
        // Past the last page of the book: it's finished.
        if (next == null) { if (forward) model.open(Route.Finished(bookId, open.title)); return@launch }
        go(next.href, atEnd = !forward)
    }

    // The phone turns the page as the remote's left and right do. Pause and play are Focus's and Listen's.
    LaunchedEffect(open) {
        model.tvNow.commands.collect { action ->
            if (panel != null) return@collect
            when (action) { "next" -> turn(true); "previous" -> turn(false) }
        }
    }

    val size = wp.sizes.typeReadingSize * look.scale
    val measure = when (look.margins) { "narrow" -> 1500.dp; "wide" -> 1040.dp; else -> 1280.dp }
    val gap = (size * 0.8f).dp

    // How far through the book, counted in characters across its sections.
    val total = open.sections.sumOf { it.length }.coerceAtLeast(1)
    val before = open.sections.take(index).sumOf { it.length }
    val here = paras.getOrNull(list.firstVisibleItemIndex)?.offset ?: 0
    val progress = ((before + here).toFloat() / total).coerceIn(0f, 1f)
    val left = section?.let { s -> if (s.length > 0 && s.minutes > 0) (s.minutes * (1f - here.toFloat() / s.length)).toInt().coerceAtLeast(1) else null }

    // Listen starts at the page's top paragraph; a chapter it moves on to starts at the beginning.
    val listenFrom = remember(panel == "listen") { href to list.firstVisibleItemIndex }
    if (panel == "listen") {
        // Listen reads the chapter on the page, and moves to the next chapter at its end.
        val texts = remember(paras) { paras.map { it.text } }
        ListenPlayer(model, bookId, open.title, ListenChapter(href, chapter, texts, if (href == listenFrom.first) listenFrom.second else 0),
            onAt = { focusAt = it },
            onNext = {
                val next = open.sections.drop(index + 1).firstOrNull { it.length > 0 }
                if (next == null) false else { scope.launch { go(next.href); focusAt = 0 }; true }
            },
            onFocus = { panel = "focus" },
            onClose = { model.backStep?.invoke() },
            remote = model.tvNow.commands, onPlaying = { playing = it })
        return
    }
    if (panel == "focus") {
        TvFocus(look, model.platform.screenReaderOn, "${open.title}, $chapter", paras, list.firstVisibleItemIndex, model.tvNow.commands, { playing = it },
            onNext = {
                // At the end of a chapter Focus reads on into the next, as Listen does; the book's end stops it.
                val next = open.sections.drop(index + 1).firstOrNull { it.length > 0 }
                if (next == null) false else { scope.launch { go(next.href) }; true }
            }) { focusAt = it }
        return
    }

    // Reading on from one chapter into the next offers a look back at the one just finished, when it has
    // something to show: for 15 seconds Select opens its debrief instead of the controls. Reading stays where it is.
    var ended by remember(open) { mutableStateOf<Int?>(null) }
    var lastIndex by remember(open) { mutableStateOf<Int?>(null) }
    LaunchedEffect(open, index) {
        val was = lastIndex
        lastIndex = index
        if (was == null || index != was + 1) { ended = null; return@LaunchedEffect }
        val number = numberOf(was)
        val worth = runCatching { client.chapterDebrief(bookId, number, display = true).moments.isNotEmpty() }.getOrDefault(false)
        if (!worth) return@LaunchedEffect
        ended = number
        kotlinx.coroutines.delay(15_000)
        ended = null
    }

    Box(Modifier.fillMaxSize()) {
        Column(
            Modifier.fillMaxSize().focusRequester(pageFocus).focusable().onKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown || panel != null) return@onKeyEvent false
                when (event.key) {
                    Key.DirectionDown, Key.DirectionRight, Key.PageDown, Key.MediaFastForward, Key.Spacebar -> { turn(true); true }
                    Key.DirectionUp, Key.DirectionLeft, Key.PageUp, Key.MediaRewind -> { turn(false); true }
                    Key.DirectionCenter, Key.Enter, Key.NumPadEnter -> {
                        val look = ended
                        val there = further
                        when {
                            there != null -> { further = null; revision = there.revision; scope.launch { go(there.href, offset = there.offset) } }
                            look != null -> { ended = null; model.open(Route.Debrief(bookId, open.title, look)) }
                            else -> panel = "controls"
                        }
                        true
                    }
                    Key.Menu -> { panel = "controls"; true }
                    else -> false
                }
            },
        ) {
            Row(Modifier.fillMaxWidth().padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText("${open.title}, $chapter", wp.sizes.typeSmallSize, c.text3, Modifier.weight(1f), maxLines = 1)
                val lookBack = ended
                val ahead = further
                if (panel == null && ahead != null) WpText(
                    "Further on another device: Chapter ${numberOf(open.sections.indexOfFirst { it.href == ahead.href }.coerceAtLeast(0))}. Select to go there, Back to stay.",
                    wp.sizes.typeSmallSize, c.text1, Modifier.semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite },
                    weight = FontWeight.Medium, maxLines = 1)
                else if (panel == null && lookBack != null) WpText("That was Chapter $lookBack. Select to look back.", wp.sizes.typeSmallSize, c.text1,
                    Modifier.semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }, weight = FontWeight.Medium)
                else if (panel == null) WpText("Select for controls", wp.sizes.typeFootnoteSize, c.text4)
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
                    val set = remember(p.offset, marks, size, look.dropCaps) {
                        setting(p.offset, p.offset + p.text.length, p.text, marks, size, c.text1.copy(alpha = 0.72f), look.dropCaps)
                    }
                    androidx.compose.foundation.layout.Column(Modifier.widthIn(max = measure)) {
                        for (figure in set.figures) BookPicture(client, open.editionId, figure, max = 560.dp, display = true)
                        WpText(p.text, set.heading?.let { headingSize(it, size) } ?: if (set.epigraph) epigraphSize(size) else size,
                            if (set.epigraph) c.text1.copy(alpha = 0.82f) else c.text1,
                            Modifier.fillMaxWidth().then(if (set.heading != null) Modifier.semantics { heading() } else Modifier),
                            book = look.serif, lineHeight = if (set.heading != null) 1.25f else look.lineHeight(wp.sizes.typeReadingLineHeight),
                            weight = if (set.heading != null) FontWeight.SemiBold else FontWeight.Normal,
                            align = when { set.epigraph -> TextAlign.Center; look.justify && set.heading == null -> TextAlign.Justify; else -> TextAlign.Start },
                            spans = set.spans)
                        // A remote can't point at a note number, so a note's words stand under its paragraph, small.
                        for ((_, words) in set.notes) WpText(words, maxOf(26f, size * 0.72f), c.text2, Modifier.fillMaxWidth().padding(top = 10.dp),
                            book = look.serif, lineHeight = 1.4f)
                    }
                }
            }
        }
        // The page dims behind the controls so the remote's focus reads clearly.
        if (panel != null) Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.62f)))
        if (panel == "controls" || panel == "xray") Box(Modifier.fillMaxSize().background(Wash.of(c.canvas)))
        when (panel) {
            "controls" -> TvControls(chapter, chapters, progress, left, left?.let { l -> l + open.sections.drop(index + 1).sumOf { it.minutes } },
                onPanel = { if (it == "ask") { panel = null; model.ask(bookId = bookId, title = open.title) } else panel = it },
                canListen = model.platform.canListen, focusWords = look.focusWords,
                onBook = { panel = null; model.open(Route.Book(bookId, open.title)) },
                modifier = Modifier.align(Alignment.BottomStart))
            "contents" -> TvContents(open, href, ::numberOf, Modifier.align(Alignment.TopStart)) { s -> panel = null; scope.launch { go(s.href) } }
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
                                .onFailure { model.notice = "Couldn't add the bookmark. ${failure(it).message}" }
                        }
                    }) { b -> panel = null; scope.launch { go(b.href, offset = b.offset) } }
            }
            "type" -> TvDisplay(look, open.title, Modifier.align(Alignment.TopEnd))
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
                TvXray(model, client, bookId, open.title, place, book.detail?.enrichments.orEmpty(), chapter, xrayName, { xrayName = it },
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

/** The bar Select opens: where you are in the book, then what you can do. */
@Composable
private fun TvControls(
    chapter: String, chapters: Int, progress: Float, left: Int?, bookLeft: Int?,
    onPanel: (String) -> Unit, onBook: () -> Unit, modifier: Modifier, canListen: Boolean = false, focusWords: Int = 1,
) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    Column(modifier.fillMaxWidth().padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 60.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
        Box(Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(3.dp)).background(c.fill2)) {
            Box(Modifier.fillMaxWidth(progress).height(6.dp).background(c.position))
        }
        Row(Modifier.fillMaxWidth()) {
            WpText("$chapter of $chapters", wp.sizes.typeSmallSize, c.text2, Modifier.weight(1f), maxLines = 1)
            WpText(listOfNotNull(left?.let { "$it min left in chapter" }, bookLeft?.let { m ->
                (if (m < 60) "$m min" else if (m % 60 == 0) "${m / 60} h" else "${m / 60} h ${m % 60} m") + " left in the book" })
                .joinToString(", ").ifEmpty { "${(progress * 100).toInt()}% of the book" }, wp.sizes.typeSmallSize, c.text3, maxLines = 1)
        }
        // The row scrolls with the remote's focus, so every control stays whole however many there are.
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(top = 8.dp, bottom = 8.dp), horizontalArrangement = Arrangement.spacedBy(16.dp), verticalAlignment = Alignment.CenterVertically) {
            WpButton("Contents", { onPanel("contents") }, Modifier.focusRequester(first), kind = ButtonKind.SECONDARY, icon = WpIcons.list)
            WpButton("Bookmarks", { onPanel("bookmarks") }, kind = ButtonKind.SECONDARY, icon = WpIcons.bookmark)
            WpButton(if (canListen) "Speak a note" else "Note", { onPanel("note") }, kind = ButtonKind.SECONDARY, icon = WpIcons.notebookPen)
            WpButton("Listen", { onPanel("listen") }, kind = ButtonKind.SECONDARY, icon = WpIcons.headphones)
            WpButton("Ask", { onPanel("ask") }, kind = ButtonKind.SECONDARY, icon = WpIcons.mic)
            WpButton(if (focusWords == 1) "One word at a time" else "A few words at a time", { onPanel("focus") }, kind = ButtonKind.SECONDARY, icon = WpIcons.scanText)
            WpButton("X-Ray", { onPanel("xray") }, kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles)
            WpButton("Display", { onPanel("type") }, kind = ButtonKind.SECONDARY, icon = WpIcons.type)
            WpButton("About the book", onBook, kind = ButtonKind.SECONDARY, icon = WpIcons.book)
        }
        WpText("Back returns to the page.", wp.sizes.typeFootnoteSize, c.text4, maxLines = 1)
    }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
}

/** The reader's bookmarks, with marking this page first; Select on a bookmark goes there. */
@Composable
private fun TvBookmarks(marks: List<ReaderBookmark>, marked: Boolean, modifier: Modifier, onToggle: () -> Unit, onPick: (ReaderBookmark) -> Unit) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    Column(modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 60.dp, bottom = 60.dp).width(720.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            WpText("Bookmarks", 34f, c.text1, Modifier.weight(1f), weight = FontWeight.SemiBold)
            WpText(if (marks.size == 1) "1 bookmark" else "${marks.size} bookmarks", wp.sizes.typeSmallSize, c.text3)
        }
        WpButton(if (marked) "Remove this page's bookmark" else "Bookmark this page", onToggle, Modifier.focusRequester(first),
            kind = ButtonKind.SECONDARY, icon = WpIcons.bookmark)
        if (marks.isEmpty()) WpText("Bookmarks you add here, on your phone or on the web show up in every copy of this book.", 24f, c.text3, lineHeight = 34f / 24f)
        LazyColumn(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            items(marks, key = { it.id }) { b ->
                val f = rememberInteraction()
                Column(Modifier.fillMaxWidth().wpTap(f, { onPick(b) }).clip(RoundedCornerShape(wp.sizes.radiusRow.dp))
                    .background(if (f.focused) c.primary else Color.Transparent).padding(horizontal = 20.dp, vertical = 14.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(b.chapter?.let { "Chapter $it" } ?: "Bookmark", 26f, if (f.focused) c.textOnPrimary else c.text1, weight = FontWeight.Medium, maxLines = 1)
                    WpText(b.excerpt, 22f, if (f.focused) c.textOnPrimary else c.text3, book = true, maxLines = 2)
                }
            }
        }
    }
    LaunchedEffect(Unit) { runCatching { delay(80); first.requestFocus() } }
}

/** The chapters, the current one marked; Select jumps there. */
@Composable
private fun TvContents(open: DisplayBookOpen, href: String, numberOf: (Int) -> Int, modifier: Modifier, onPick: (wordperch.client.SectionInfo) -> Unit) {
    val c = wp.colors
    val current = open.sections.indexOfFirst { it.href == href }.coerceAtLeast(0)
    val list = rememberLazyListState((current - 3).coerceAtLeast(0))
    val here = remember { FocusRequester() }
    Column(modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 60.dp, bottom = 60.dp).width(620.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(28.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            WpText("Contents", 34f, c.text1, Modifier.weight(1f), weight = FontWeight.SemiBold)
            WpText("${open.sections.count { it.length > 0 }} chapters", wp.sizes.typeSmallSize, c.text3)
        }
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
                    if (on) Box(Modifier.padding(end = 14.dp).size(10.dp).clip(CircleShape).background(c.position))
                    WpText("Chapter ${numberOf(i)}", 26f, ink, Modifier.weight(1f), weight = FontWeight.Medium, maxLines = 1)
                    if (s.minutes > 0) WpText("${s.minutes} min", 20f, if (f.focused) c.textOnPrimary else c.text3, maxLines = 1)
                }
            }
        }
    }
    LaunchedEffect(Unit) { runCatching { delay(80); here.requestFocus() } }
}

private val tvScales = listOf(0.8f, 0.9f, 1f, 1.15f, 1.3f, 1.5f)
private val spacings = listOf("compact" to "Compact", "normal" to "Normal", "relaxed" to "Roomy")
private val marginSet = listOf("narrow" to "Narrow", "normal" to "Normal", "wide" to "Wide")

/** Display: how the page is set on this TV. Left and right change the focused setting. */
@Composable
private fun TvDisplay(look: ReaderLook, title: String, modifier: Modifier) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    Column(modifier.padding(end = wp.sizes.spaceMarginX.dp, top = 90.dp).width(640.dp)
        .clip(RoundedCornerShape(wp.sizes.radiusSheet.dp)).background(c.raised).padding(24.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Row(Modifier.padding(start = 12.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText("Display", 32f, c.text1, Modifier.weight(1f), weight = FontWeight.SemiBold)
            WpText("Changes show on the page", 20f, c.text3)
        }
        val theme = pageThemes.indexOf(look.theme).coerceAtLeast(0)
        DisplayRow("Theme", look.theme.label, Modifier.focusRequester(first)) { d -> look.theme(pageThemes[(theme + d).mod(pageThemes.size)]) }
        val scale = tvScales.indexOfFirst { it >= look.scale - 0.01f }.takeIf { it >= 0 } ?: 2
        DisplayRow("Text size", null, dots = scale to tvScales.size) { d -> look.scale(tvScales[(scale + d).coerceIn(0, tvScales.size - 1)]) }
        DisplayRow("Font", if (look.serif) "Newsreader" else "Inter") { look.serif(!look.serif) }
        val sp = spacings.indexOfFirst { it.first == look.spacing }.coerceAtLeast(1)
        DisplayRow("Line spacing", spacings[sp].second) { d -> look.spacing(spacings[(sp + d).coerceIn(0, spacings.size - 1)].first) }
        val mg = marginSet.indexOfFirst { it.first == look.margins }.coerceAtLeast(1)
        DisplayRow("Margins", marginSet[mg].second) { d -> look.margins(marginSet[(mg + d).coerceIn(0, marginSet.size - 1)].first) }
        DisplayRow("Alignment", if (look.justify) "Justified" else "Left") { look.justify(!look.justify) }
        WpText(if (look.ownLook) "$title has its own look on this TV. Your phone and tablet keep their own."
            else "Changes apply to $title on this TV. Reading in Settings sets every other book.", 18f, c.text3,
            Modifier.padding(start = 12.dp, top = 12.dp, end = 12.dp), lineHeight = 1.4f)
        if (look.ownLook) Row(Modifier.padding(start = 12.dp, top = 8.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpButton("Use for every book", look::useForEveryBook, kind = ButtonKind.SECONDARY)
            WpButton("Use default", look::useDefault, kind = ButtonKind.SECONDARY)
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
    model: AppModel, client: WordPerchClient, bookId: String, title: String, place: XrayPlace, guide: List<Enrichment>, chapter: String,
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
            WpText(person ?: "X-Ray", 32f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            if (person == null) listOf("page" to "This page", "chapter" to "This chapter", "book" to "Book so far").forEach { (k, label) ->
                WpChip(label, which == k, { which = k })
            }
            Spacer(Modifier.weight(1f))
            Row(Modifier.clip(RoundedCornerShape(50)).background(c.fill2).padding(horizontal = 18.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpIconView(WpIcons.shieldCheck, 18f, c.text2)
                WpText(index?.upTo?.let { "Up to Chapter $it" } ?: "Up to $chapter", 20f, c.text1, weight = FontWeight.SemiBold)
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
                WpStateBlock(WpIcons.sparkles, if (x.upTo == null) "Start reading first" else "Nobody here yet",
                    if (x.upTo == null) "X-Ray fills in as you read." else when (which) {
                        "page" -> "No one you've met comes up on this page."; "chapter" -> "No one you've met comes up in this chapter so far."
                        else -> "People and places show here once they've come up a few times in what you've read." })
            }
            else -> LazyRow(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                itemsIndexed(entries, key = { _, e -> e.kind + e.name }) { i, e ->
                    TvXrayCard(e.name, if (e.kind == "place") "Place" else "Person", xrayLine(e, which),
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
    var p by remember(name) { mutableStateOf<XrayPerson?>(null) }
    var described by remember(name) { mutableStateOf<XrayPerson?>(null) }
    LaunchedEffect(name) {
        p = runCatching { client.xrayPerson(bookId, name, display = true) }.getOrNull() ?: XrayPerson(name, "person")
        described = runCatching { client.xrayPerson(bookId, name, describe = true, display = true) }.getOrNull()
    }
    val person = p ?: run { Skeletons(1); return }
    Row(horizontalArrangement = Arrangement.spacedBy(40.dp)) {
        Column(Modifier.width(560.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            val times = if (person.total == 1) "once" else "${person.total} times"
            WpText("Comes up $times up to Chapter ${person.upTo}" + (person.firstChapter?.let { ", first in Chapter $it." } ?: "."), 22f, c.text2)
            ChapterStrip(person.chapters)
            val about = described?.about
            if (about?.because != null) WpText(about.because.orEmpty(), 22f, c.text1, book = true, lineHeight = 1.45f, maxLines = 5)
            else if (described == null) WpText("Your server is reading what you've read about them\u2026", 20f, c.text3, italic = true)
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                WpButton("Ask about them", { model.ask(if (person.kind == "place") "What is $name?" else "Who is $name?", bookId, title) },
                    Modifier.focusRequester(first), kind = ButtonKind.SECONDARY, icon = WpIcons.sparkles)
                person.connections.take(3).forEach { link -> WpChip(link.name, false, { onOpen(link.name) }) }
            }
        }
        LazyRow(horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            itemsIndexed(person.moments, key = { i, _ -> i }) { _, m ->
                TvXrayCard("Chapter ${m.chapter}", "Moment", m.quote, Modifier) { onJump(m.href, m.start) }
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
    look: ReaderLook, sentences: Boolean, where: String, paras: List<Para>, from: Int, remote: kotlinx.coroutines.flow.Flow<String>, onPlaying: (Boolean) -> Unit,
    onNext: () -> Boolean, onAt: (Int) -> Unit,
) {
    val c = wp.colors
    val focus = remember { FocusRequester() }
    // Starts at the page's paragraph; a chapter it reads on into starts at its beginning.
    val first = remember { paras }
    var at by remember(paras) { mutableIntStateOf(if (paras === first) from.coerceAtLeast(0) else 0) }
    var word by remember(paras) { mutableIntStateOf(0) }
    var playing by remember { mutableStateOf(true) }
    LaunchedEffect(at) { onAt(at) }
    LaunchedEffect(playing) { onPlaying(playing) }
    // The reader's phone pauses and plays, as Select does.
    LaunchedEffect(Unit) { remote.collect { a -> when (a) { "pause" -> playing = false; "play" -> playing = true } } }
    val list = remember(at) { paras.getOrNull(at)?.text?.split(Regex("\\s+"))?.filter { it.isNotBlank() }.orEmpty() }
    val wpm = look.pace
    LaunchedEffect(playing, list, wpm) {
        while (playing) {
            if (word >= list.size) {
                if (at + 1 >= paras.size) { if (!onNext()) playing = false; break }
                at += 1; word = 0; break
            }
            // Words at a time as set in Settings; with a screen reader on, a sentence at a time.
            val step = if (sentences) sentenceSpan(list, word) else look.focusWords
            val w = list.subList(word, (word + step).coerceAtMost(list.size)).last()
            val bare = w.trimEnd('\'', '"', '’', '”', ')')
            val pause = if (!look.focusPause) 1.0 else when { bare.endsWith('.') || bare.endsWith('?') || bare.endsWith('!') -> 2.0; bare.endsWith(',') || bare.endsWith(';') -> 1.5; w.length > 8 -> 1.3; else -> 1.0 }
            delay((60_000.0 / wpm * step * pause).toLong())
            word += step
        }
    }
    val n = word.coerceIn(0, (list.size - 1).coerceAtLeast(0))
    val shownWords = if (sentences) sentenceSpan(list, n) else look.focusWords
    val current = if (shownWords == 1) list.getOrNull(n).orEmpty() else list.subList(n, (n + shownWords).coerceAtMost(list.size)).joinToString(" ")
    val ends = { w: String -> w.trimEnd('\'', '"', '’', '”', ')').let { it.endsWith('.') || it.endsWith('?') || it.endsWith('!') } }
    fun sentenceStart(i: Int): Int { var x = i.coerceIn(0, (list.size - 1).coerceAtLeast(0)); while (x > 0 && !ends(list[x - 1])) x--; return x }
    fun sentenceEnd(i: Int): Int { var x = i.coerceIn(0, (list.size - 1).coerceAtLeast(0)); while (x < list.size - 1 && !ends(list[x])) x++; return x }
    val sentence = remember(list, n) { if (list.isEmpty()) "" else list.subList(sentenceStart(n), sentenceEnd(n) + 1).joinToString(" ").take(260) }
    // The pace shows for a moment when up or down changes it, then the screen is the word again.
    var paceShown by remember { mutableStateOf(false) }
    LaunchedEffect(wpm) { paceShown = true; delay(1500); paceShown = false }
    // How far through the chapter.
    val shown = if (paras.isEmpty()) 0f else ((at + (if (list.isEmpty()) 0f else n.toFloat() / list.size)) / paras.size).coerceIn(0f, 1f)
    Box(
        Modifier.fillMaxSize().background(c.canvas).focusRequester(focus).focusable().onKeyEvent { e ->
            if (e.type != KeyEventType.KeyDown) return@onKeyEvent false
            when (e.key) {
                Key.DirectionCenter, Key.Enter, Key.NumPadEnter, Key.MediaPlayPause, Key.Spacebar -> { playing = !playing; true }
                // A sentence back (or the one before, right at a sentence's start) and a sentence ahead.
                Key.DirectionLeft, Key.MediaRewind -> { val s0 = sentenceStart(n); word = if (n - s0 < 3 && s0 > 0) sentenceStart(s0 - 1) else s0; true }
                Key.DirectionRight, Key.MediaFastForward -> { word = (sentenceEnd(n) + 1).coerceAtMost(list.size); true }
                Key.DirectionUp -> { look.pace(look.speeds.getOrElse(look.speeds.indexOf(wpm) + 1) { look.speeds.last() }); true }
                Key.DirectionDown -> { look.pace(look.speeds.getOrElse(look.speeds.indexOf(wpm) - 1) { look.speeds.first() }); true }
                else -> false
            }
        },
    ) {
        val fade = { v: Boolean -> if (v) 1f else 0f }
        val chrome by androidx.compose.animation.core.animateFloatAsState(fade(!playing), androidx.compose.animation.core.tween(if (playing) 160 else 240), label = "chrome")
        val pace by androidx.compose.animation.core.animateFloatAsState(fade(!playing || paceShown), androidx.compose.animation.core.tween(200), label = "pace")
        Row(Modifier.align(Alignment.TopStart).fillMaxWidth().padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 40.dp), verticalAlignment = Alignment.CenterVertically) {
            WpText(where, wp.sizes.typeSmallSize, c.text3, Modifier.weight(1f).graphicsLayer { alpha = chrome }, maxLines = 1)
            Row(Modifier.graphicsLayer { alpha = pace }.clip(RoundedCornerShape(50)).background(c.fill2).padding(horizontal = 20.dp, vertical = 10.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(if (playing) "$wpm words a minute" else "Paused \u00b7 $wpm words a minute", 20f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
            }
        }
        if (sentences) WpText(current, 44f, c.text1, Modifier.align(Alignment.Center).padding(horizontal = 160.dp).fillMaxWidth()
            .semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }, book = true, align = TextAlign.Center, lineHeight = 1.4f)
        // The word on its fixed point: ticks, slot and ticks are fixed heights, so nothing that changes can move it.
        if (!sentences) Column(Modifier.align(androidx.compose.ui.BiasAlignment(0f, -0.1f)).fillMaxWidth().padding(horizontal = 120.dp),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Box(Modifier.width(3.dp).height(36.dp).background(c.text4))
            Box(Modifier.fillMaxWidth().height(168.dp), contentAlignment = Alignment.Center) {
                if (shownWords > 1) WpText(current, if (shownWords == 3) 80f else 96f, c.text1, Modifier.fillMaxWidth(), weight = FontWeight.Medium, maxLines = 1, align = TextAlign.Center)
                else PinnedWord(current, 112f)
            }
            Box(Modifier.width(3.dp).height(36.dp).background(c.text4))
        }
        // Paused: the sentence for context and what the remote does, under the word, which stays put.
        Column(Modifier.align(Alignment.BottomCenter).fillMaxWidth().graphicsLayer { alpha = chrome }.padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 64.dp),
            horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(36.dp)) {
            if (!sentences) WpText(sentence, 30f, c.text3, Modifier.widthIn(max = 1200.dp), book = true, italic = true, align = TextAlign.Center, lineHeight = 1.45f, maxLines = 3)
            WpText("Select plays. Left and right go a sentence. Up and down change the pace. Back returns to the page.",
                wp.sizes.typeFootnoteSize, c.text4, maxLines = 1)
        }
        // One gold hairline along the bottom edge: the only thing besides the word while it plays.
        Box(Modifier.align(Alignment.BottomStart).fillMaxWidth().height(4.dp).background(c.fill2)) {
            Box(Modifier.fillMaxWidth(shown).height(4.dp).background(c.position))
        }
    }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
}

