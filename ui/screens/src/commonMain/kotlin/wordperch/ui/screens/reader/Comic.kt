package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch
import wordperch.client.Checkpoint
import wordperch.client.KeyValueStore
import wordperch.client.PdfLayout
import wordperch.client.PdfPage
import wordperch.client.ReaderBookmarkInput
import wordperch.client.SaveResult
import wordperch.client.ShelfBook
import wordperch.client.WordPerchClient
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.i18n.LocalUiLocale
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.reader_comic_bookmark_page
import wordperch.ui.screens.resources.reader_comic_bookmarks
import wordperch.ui.screens.resources.reader_comic_direction
import wordperch.ui.screens.resources.reader_comic_display
import wordperch.ui.screens.resources.reader_comic_end
import wordperch.ui.screens.resources.reader_comic_kept_book_device
import wordperch.ui.screens.resources.reader_comic_kept_book_phone
import wordperch.ui.screens.resources.reader_comic_kept_series_device
import wordperch.ui.screens.resources.reader_comic_kept_series_phone
import wordperch.ui.screens.resources.reader_comic_last_issue
import wordperch.ui.screens.resources.reader_comic_layout
import wordperch.ui.screens.resources.reader_comic_ltr
import wordperch.ui.screens.resources.reader_comic_mark_failed
import wordperch.ui.screens.resources.reader_comic_marked
import wordperch.ui.screens.resources.reader_comic_next_issue
import wordperch.ui.screens.resources.reader_comic_page_of
import wordperch.ui.screens.resources.reader_comic_pages_of
import wordperch.ui.screens.resources.reader_comic_read_next
import wordperch.ui.screens.resources.reader_comic_remove_bookmark
import wordperch.ui.screens.resources.reader_comic_rtl
import wordperch.ui.screens.resources.reader_comic_scroll
import wordperch.ui.screens.resources.reader_comic_single
import wordperch.ui.screens.resources.reader_comic_two
import wordperch.ui.screens.resources.reader_comic_unmark_failed
import wordperch.ui.screens.resources.reader_comic_unmarked
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.reader_comic_skipped_one
import wordperch.ui.screens.resources.reader_comic_skipped_run
import wordperch.ui.screens.resources.reader_comic_skipped_list

/*
 * Comics and manga (#125). The server draws each page of the archive at one of a few widths, as it does a PDF's.
 * A screen shows one page, or two side by side after the cover, and a wide page is a spread shown alone. Manga reads
 * right to left: the pages turn the other way, and a pair's first page is on the right. A place is a page, so every
 * device opens where the reader left off, and the issue is one chapter, complete at its last page.
 */

/** A page wider than it is tall is a two-page spread, shown alone. */
internal fun isSpread(page: PdfPage): Boolean = page.width > page.height * 1.1f

/**
 * The comic's screens, each its pages (from 0) in reading order. One page a screen, or with [two] the cover alone and
 * then pairs, with a spread always alone and a page left without a partner before it alone too.
 */
internal fun comicViews(pages: List<PdfPage>, two: Boolean): List<List<Int>> {
    if (!two) return pages.indices.map { listOf(it) }
    val views = ArrayList<List<Int>>()
    var i = 0
    while (i < pages.size) {
        val pair = i > 0 && !isSpread(pages[i]) && i + 1 < pages.size && !isSpread(pages[i + 1])
        views += if (pair) listOf(i, i + 1) else listOf(i)
        i += if (pair) 2 else 1
    }
    return views
}

/** The screen page [page] (from 0) is on. */
internal fun viewOf(views: List<List<Int>>, page: Int): Int = views.indexOfFirst { page in it }.coerceAtLeast(0)

/** Which side of the screen [x] is on: -1 the left third, 1 the right third, 0 the middle. */
internal fun tapSide(x: Float, width: Float): Int = when {
    x < width / 3f -> -1
    x > width * 2f / 3f -> 1
    else -> 0
}

/** Which way a tap or arrow on [side] turns: on toward the end, or back. Right to left, the left side goes on. */
internal fun turnFor(side: Int, rtl: Boolean): Int = if (rtl) -side else side

/** What a comic's reading settings are kept under: its series, or the book when it names none. */
internal fun comicKey(layout: PdfLayout, bookId: String): String =
    layout.series?.trim()?.lowercase()?.takeIf { it.isNotEmpty() }?.let { "series:$it" } ?: "book:$bookId"

/**
 * How a comic series reads on this device: its direction, which starts as its file says, and its layout, which
 * starts as two pages where the screen is wide and one where it isn't.
 */
internal class ComicPrefs(private val store: KeyValueStore, key: String, fileDirection: String?) {
    private val directionKey = "comic.direction@$key"
    private val layoutKey = "comic.layout@$key"
    var direction by mutableStateOf(store.get(directionKey)?.takeIf { it in setOf("ltr", "rtl") } ?: fileDirection ?: "ltr"); private set
    var chosen by mutableStateOf(store.get(layoutKey)?.takeIf { it in comicLayouts }); private set
    val rtl: Boolean get() = direction == "rtl"
    fun direction(value: String) { direction = value; store.put(directionKey, value) }
    fun layout(value: String) { chosen = value; store.put(layoutKey, value) }
    /** "single", "two" or "scroll". */
    fun layout(wide: Boolean): String = chosen ?: if (wide) "two" else "single"
}

internal val comicLayouts = setOf("single", "two", "scroll")

/** Saves a page as the reader's place, and saves over a place another device saved since. */
private class ComicPlace(private val model: AppModel, private val client: WordPerchClient, private val bookId: String, private val edition: String, var revision: Int) {
    suspend fun save(href: String) {
        // A comic kept on this device keeps the place too, marked unsent until the server takes it (#93).
        val keep = model.saved.holds(bookId)
        val reader = (model.session as? Session.Reader)?.profile?.id
            ?: return run { if (keep) model.saved.place(bookId, Checkpoint(href, 0, revision), unsent = true) }
        suspend fun once() = runCatching { client.saveProgress(edition, reader, href, 0, revision, model.platform.deviceName) }.getOrNull()
        var result = once()
        if (result is SaveResult.Moved) { revision = result.current?.revision ?: revision; result = once() }
        if (result is SaveResult.Saved) revision = result.checkpoint.revision
        if (keep) model.saved.place(bookId, (result as? SaveResult.Saved)?.checkpoint ?: Checkpoint(href, 0, revision), unsent = result == null)
    }
}

/** A comic on a phone, tablet or browser (#125). */
@OptIn(FlowPreview::class)
@Composable
internal fun ComicReader(model: AppModel, client: WordPerchClient, bookId: String, edition: String, title: String, checkpoint: Checkpoint?, look: ReaderLook) {
    // A comic kept on this device has its pages' layout with it, so it opens without the server.
    val loaded = rememberLoad(edition, client) { model.saved.open(bookId)?.takeIf { it.editionId == edition }?.pages ?: client.pdfLayout(edition) }
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    Box(Modifier.fillMaxSize().background(wp.colors.canvas).windowInsetsPadding(safe)) {
        when (val st = loaded.state) {
            Load.Loading -> Column(Modifier.fillMaxSize()) {
                ReaderTopBar(model, title, null, panel = false, onType = null)
                Box(Modifier.padding(horizontal = wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
            }
            is Load.Failed -> Column(Modifier.fillMaxSize()) {
                ReaderTopBar(model, title, null, panel = false, onType = null)
                Failed(model, st, loaded.retry)
            }
            is Load.Ready -> ComicPages(model, client, bookId, edition, title, checkpoint, look, st.value)
        }
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun ComicPages(model: AppModel, client: WordPerchClient, bookId: String, edition: String, title: String, checkpoint: Checkpoint?,
    look: ReaderLook, layout: PdfLayout) {
    val prefs = remember(layout, bookId) { ComicPrefs(look.deviceStore, comicKey(layout, bookId), layout.direction) }
    val images = remember(edition) {
        PageImages(client, edition, display = false, kept = { n -> model.saved.book(bookId)?.takeIf { it.editionId == edition }?.let { model.saved.page(bookId, n) } })
    }
    val marks = remember(edition) { PageMarks(client, edition, display = false, text = false) }
    LaunchedEffect(bookId, edition) { marks.load(bookId) }
    var next by remember(bookId) { mutableStateOf<ShelfBook?>(null) }
    // What reading on skips: "Issue 4 isn't in your library" (#136).
    var skipped by remember(bookId) { mutableStateOf<String?>(null) }
    LaunchedEffect(bookId) {
        runCatching { client.nextIssue(bookId) }
            .onSuccess { next = it.book; skipped = issuesSkipped(it.skipped) }
            // Without the server, the next issue as it stood when the comic was kept here.
            .onFailure { if (it is kotlinx.coroutines.CancellationException) throw it; next = model.saved.book(bookId)?.next }
    }
    val place = remember(edition) { ComicPlace(model, client, bookId, edition, checkpoint?.revision ?: 0) }
    // The page the reader is on, which outlasts a change of layout; and whether they have reached the end.
    var page by remember(edition) { mutableIntStateOf(layout.pages.indexOfFirst { it.href == checkpoint?.href }.coerceAtLeast(0)) }
    var atEnd by remember(edition) { mutableStateOf(false) }
    var chrome by remember { mutableStateOf(true) }
    var panel by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val phone = wp.isPhone
    // A page chosen from Bookmarks, until the pages have gone to it.
    var goTo by remember { mutableStateOf<Int?>(null) }

    // The page on screen is saved once it has stayed a moment.
    LaunchedEffect(edition) {
        snapshotFlow { page }.distinctUntilChanged().drop(1).debounce(1_500).collect { layout.pages.getOrNull(it)?.let { p -> place.save(p.href) } }
    }
    // The end of the issue: its last page is the place, and the issue is complete.
    LaunchedEffect(edition) {
        snapshotFlow { atEnd }.filter { it }.collect {
            val last = layout.pages.last().href
            place.save(last)
            runCatching { client.completeChapter(edition, last, "page") }
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = !phone && maxWidth > maxHeight
        val mode = prefs.layout(wide)
        val views = remember(layout, mode) { comicViews(layout.pages, mode == "two") }
        val here = marks.bookmarks.filter { it.href == layout.pages.getOrNull(page)?.href }
        val locale = LocalUiLocale.current
        fun toggleMark() = scope.launch {
            if (here.isNotEmpty()) {
                for (m in here) runCatching { client.deleteBookmark(m.id) }.onSuccess { marks.bookmarks.remove(m) }
                    .onFailure { e -> model.notice = tr(Res.string.reader_comic_unmark_failed, failure(e).message.toString()); return@launch }
                model.notice = tr(Res.string.reader_comic_unmarked)
                return@launch
            }
            val (at, excerpt) = bookmarkHere(layout, page, null, 0f)
            runCatching { client.addBookmark(bookId, ReaderBookmarkInput(at.first, at.second, excerpt)) }
                .onSuccess { m -> if (marks.bookmarks.none { it.id == m.id }) marks.bookmarks.add(m); model.notice = tr(Res.string.reader_comic_marked, locale.number(page + 1)) }
                .onFailure { e -> model.notice = tr(Res.string.reader_comic_mark_failed, failure(e).message.toString()) }
        }
        key(mode) {
            if (mode == "scroll") ComicScroll(images, layout, page, next, title, { page = it; atEnd = false }, { atEnd = true }, goTo, { goTo = null },
                onNext = { b -> model.open(Route.Reader(b.id, b.title)) }, onClose = { model.back() }, skipped = skipped)
            else ComicPager(images, marks, layout, views, prefs.rtl, page, next, title, chrome,
                onPage = { page = it; atEnd = false }, onEnd = { atEnd = true }, onChrome = { chrome = !chrome }, goTo = goTo, onGone = { goTo = null },
                onNext = { b -> model.open(Route.Reader(b.id, b.title)) }, onClose = { model.back() }, skipped = skipped)
        }
        if (chrome || mode == "scroll") Box(Modifier.align(Alignment.TopCenter)) {
            val shown = views.getOrNull(viewOf(views, page)).orEmpty()
            val where = when {
                atEnd -> stringResource(Res.string.reader_comic_end)
                mode != "scroll" && shown.size == 2 -> stringResource(Res.string.reader_comic_pages_of, number(shown[0] + 1), number(shown[1] + 1), number(layout.pages.size))
                else -> stringResource(Res.string.reader_comic_page_of, number(page + 1), number(layout.pages.size))
            }
            ReaderTopBar(model, title, where, panel = false,
                onType = { panel = if (panel == "display") null else "display" }, extra = {
                    Tool(WpIcons.list, stringResource(Res.string.reader_comic_bookmarks), { panel = if (panel == "bookmarks") null else "bookmarks" })
                    Tool(WpIcons.bookmark, stringResource(if (here.isNotEmpty()) Res.string.reader_comic_remove_bookmark else Res.string.reader_comic_bookmark_page), { toggleMark() }, on = here.isNotEmpty())
                })
        }
        if (!phone && panel != null) Box(Modifier.align(Alignment.TopEnd).padding(top = 56.dp, end = 24.dp)) {
            WpSheet(stringResource(if (panel == "display") Res.string.reader_comic_display else Res.string.reader_comic_bookmarks), Modifier.width(400.dp).heightIn(max = 680.dp), onDismiss = { panel = null }) {
                if (panel == "display") ComicOptions(prefs, look, model, wide, layout)
                else BookmarkList(marks, layout) { p -> panel = null; goTo = p }
            }
        }
    }
    if (phone) {
        PageDrawer(stringResource(Res.string.reader_comic_display), panel == "display", { panel = null }) { ComicOptions(prefs, look, model, false, layout) }
        PageDrawer(stringResource(Res.string.reader_comic_bookmarks), panel == "bookmarks", { panel = null }) { BookmarkList(marks, layout) { p -> panel = null; goTo = p } }
    }
}

/** Display for a comic: which way it reads and how its pages are laid out, kept for its series on this device. */
@Composable
internal fun ColumnScope.ComicOptions(prefs: ComicPrefs, look: ReaderLook, model: AppModel, wide: Boolean, layout: PdfLayout) {
    val c = wp.colors
    Choice(stringResource(Res.string.reader_comic_direction), listOf("ltr" to stringResource(Res.string.reader_comic_ltr),
        "rtl" to stringResource(Res.string.reader_comic_rtl)), prefs.direction, prefs::direction)
    Spacer(Modifier.height(4.dp))
    val single = "single" to stringResource(Res.string.reader_comic_single)
    val scroll = "scroll" to stringResource(Res.string.reader_comic_scroll)
    val choices = if (wp.isPhone) listOf(single, scroll)
        else listOf(single, "two" to stringResource(Res.string.reader_comic_two), scroll)
    Choice(stringResource(Res.string.reader_comic_layout), choices, prefs.layout(wide).let { if (wp.isPhone && it == "two") "single" else it }, prefs::layout)
    val series = layout.series
    WpText(when {
        series != null && wp.isPhone -> stringResource(Res.string.reader_comic_kept_series_phone, series)
        series != null -> stringResource(Res.string.reader_comic_kept_series_device, series)
        wp.isPhone -> stringResource(Res.string.reader_comic_kept_book_phone)
        else -> stringResource(Res.string.reader_comic_kept_book_device)
    },
        13f, c.text3, Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 8.dp), lineHeight = 1.4f)
    DeviceOptions(look, model.platform)
}

/** The issue's screens side by side, turned by swipe, by a tap at either side or by the arrow keys. */
@Composable
private fun ComicPager(
    images: PageImages, marks: PageMarks, layout: PdfLayout, views: List<List<Int>>, rtl: Boolean, page: Int, next: ShelfBook?, title: String,
    chrome: Boolean, onPage: (Int) -> Unit, onEnd: () -> Unit, onChrome: () -> Unit, goTo: Int?, onGone: () -> Unit,
    onNext: (ShelfBook) -> Unit, onClose: () -> Unit, skipped: String? = null,
) {
    val pager = rememberPagerState(initialPage = viewOf(views, page)) { views.size + 1 }
    val scope = rememberCoroutineScope()
    val focus = remember { FocusRequester() }
    var zoom by remember { mutableFloatStateOf(1f) }
    var panX by remember { mutableFloatStateOf(0f) }
    var panY by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(pager) {
        snapshotFlow { pager.currentPage }.distinctUntilChanged().collect { v ->
            zoom = 1f; panX = 0f; panY = 0f
            if (v >= views.size) onEnd() else onPage(views[v].first())
        }
    }
    LaunchedEffect(goTo) { goTo?.let { pager.scrollToPage(viewOf(views, it)); onGone() } }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    fun turn(by: Int) = scope.launch { pager.animateScrollToPage((pager.currentPage + by).coerceIn(0, views.size)) }
    BoxWithConstraints(
        Modifier.fillMaxSize().clipToBounds().focusRequester(focus).focusable().onKeyEvent { e ->
            if (e.type != KeyEventType.KeyDown) return@onKeyEvent false
            when (e.key) {
                Key.DirectionLeft -> { turn(turnFor(-1, rtl)); true }
                Key.DirectionRight -> { turn(turnFor(1, rtl)); true }
                Key.Spacebar, Key.PageDown -> { turn(1); true }
                Key.PageUp -> { turn(-1); true }
                else -> false
            }
        },
    ) {
        val density = LocalDensity.current
        val w = constraints.maxWidth.toFloat()
        val h = constraints.maxHeight.toFloat()
        fun pan(dx: Float, dy: Float) {
            panX = clampPan(panX + dx, w * zoom, w)
            panY = clampPan(panY + dy, h * zoom, h)
        }
        HorizontalPager(
            pager,
            Modifier.fillMaxSize()
                .pinchZoom { f -> zoom = (zoom * f).coerceIn(1f, 4f); pan(0f, 0f) }
                .pointerInput(rtl) {
                    detectTapGestures(
                        onTap = { o -> when (val side = tapSide(o.x, size.width.toFloat())) { 0 -> onChrome(); else -> if (zoom == 1f) turn(turnFor(side, rtl)) } },
                        onDoubleTap = { zoom = if (zoom > 1f) 1f else 2f; panX = 0f; panY = 0f },
                    )
                }
                .then(if (zoom > 1f) Modifier.pointerInput(Unit) { detectDragGestures { change, drag -> change.consume(); pan(drag.x, drag.y) } } else Modifier),
            reverseLayout = rtl,
            userScrollEnabled = zoom == 1f,
            beyondViewportPageCount = 1,
            key = { it },
        ) { v ->
            if (v >= views.size) {
                ComicEnd(title, next, onNext, onClose, skipped)
                return@HorizontalPager
            }
            val shown = if (v == pager.currentPage) Modifier.graphicsLayer { scaleX = zoom; scaleY = zoom; translationX = panX; translationY = panY } else Modifier
            // The pages sit under the top bar, whether or not it shows, so they don't move when it comes and goes.
            Box(Modifier.fillMaxSize().padding(top = COMIC_TOP, bottom = COMIC_BOTTOM).then(shown), contentAlignment = Alignment.Center) {
                ComicView(images, marks, layout, views[v], rtl, with(density) { w.toDp() }, with(density) { h.toDp() } - COMIC_TOP - COMIC_BOTTOM, zoom)
            }
        }
    }
}

private val COMIC_TOP = 64.dp
private val COMIC_BOTTOM = 16.dp

/** One screen: its pages side by side, the first on the left, or on the right when the comic reads right to left. */
@Composable
private fun ComicView(images: PageImages, marks: PageMarks, layout: PdfLayout, pages: List<Int>, rtl: Boolean, maxW: Dp, maxH: Dp, zoom: Float) {
    val density = LocalDensity.current
    val aspects = pages.map { i -> layout.pages[i].let { p -> (p.width / p.height).takeIf { it.isFinite() && it > 0f } ?: 0.66f } }
    // The pages fill the height, or the width when that is what runs out first.
    val height = minOf(maxH, maxW / aspects.sum())
    val order = if (rtl) pages.indices.reversed() else pages.indices
    Row(horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically) {
        for (k in order) {
            val i = pages[k]
            val width = height * aspects[k]
            PdfPageImage(images, i + 1, layout.pages.size, pageWidth(layout.widths, with(density) { (width * zoom).toPx() }), aspects[k],
                Modifier.size(width, height)) { PageMarksLayer(marks, layout, i, null) }
        }
    }
}

/** The pages one under another, each the screen's width up to a comfortable size, with the end of the issue last. */
@Composable
private fun ComicScroll(images: PageImages, layout: PdfLayout, page: Int, next: ShelfBook?, title: String, onPage: (Int) -> Unit, onEnd: () -> Unit,
    goTo: Int?, onGone: () -> Unit, onNext: (ShelfBook) -> Unit, onClose: () -> Unit, skipped: String? = null) {
    val list = rememberLazyListState(page)
    val density = LocalDensity.current
    LaunchedEffect(list) {
        snapshotFlow { list.firstVisibleItemIndex to (list.layoutInfo.visibleItemsInfo.lastOrNull()?.index == layout.pages.size) }
            .distinctUntilChanged().collect { (i, end) -> if (end) onEnd() else onPage(i.coerceAtMost(layout.pages.lastIndex)) }
    }
    LaunchedEffect(goTo) { goTo?.let { list.scrollToItem(it); onGone() } }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val width = minOf(maxWidth, 900.dp)
        LazyColumn(Modifier.fillMaxSize(), list, contentPadding = PaddingValues(top = 72.dp, bottom = 48.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp), horizontalAlignment = Alignment.CenterHorizontally) {
            items(layout.pages.size, key = { it }) { i ->
                val p = layout.pages[i]
                val aspect = (p.width / p.height).takeIf { it.isFinite() && it > 0f } ?: 0.66f
                PdfPageImage(images, i + 1, layout.pages.size, pageWidth(layout.widths, with(density) { width.toPx() }), aspect, Modifier.width(width))
            }
            item(key = "end") { Box(Modifier.fillMaxWidth().heightIn(min = 420.dp)) { ComicEnd(title, next, onNext, onClose, skipped) } }
        }
    }
}

/** The end of an issue: the next one in its series, or word that this is the last there is. */
@Composable
internal fun ComicEnd(title: String, next: ShelfBook?, onNext: (ShelfBook) -> Unit, onClose: () -> Unit, skipped: String? = null) {
    val c = wp.colors
    Box(Modifier.fillMaxSize().padding(24.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 420.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(10.dp)) {
            WpText(stringResource(Res.string.reader_comic_end), 13f, c.text3, weight = FontWeight.SemiBold)
            WpText(title, 22f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
            Spacer(Modifier.height(14.dp))
            if (next != null) {
                Column(Modifier.fillMaxWidth().background(c.raised, RoundedCornerShape(18.dp)).padding(20.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(stringResource(Res.string.reader_comic_next_issue), 13f, c.text3, weight = FontWeight.SemiBold)
                    WpText(next.title, 18f, c.text1, weight = FontWeight.Medium, maxLines = 2)
                    skipped?.let { WpText(it, 14f, c.text3, maxLines = 2) }
                    Spacer(Modifier.height(8.dp))
                    WpButton(stringResource(Res.string.reader_comic_read_next), { onNext(next) }, icon = WpIcons.arrowRight, modifier = Modifier.fillMaxWidth())
                }
            } else {
                WpText(stringResource(Res.string.reader_comic_last_issue), 15f, c.text2, lineHeight = 1.4f)
                Spacer(Modifier.height(8.dp))
                WpButton(stringResource(Res.string.common_close), onClose, kind = ButtonKind.SECONDARY)
            }
        }
    }
}

/** "Issue 4 isn't in your library", "Issues 4 and 5 aren't…" or "Issues 4 to 7 aren't…": what reading on skips (#136); null for none. */
internal fun issuesSkipped(numbers: List<Int>): String? {
    if (numbers.isEmpty()) return null
    val sorted = numbers.sorted()
    return when {
        sorted.size == 1 -> tr(Res.string.reader_comic_skipped_one, sorted.single())
        sorted.size > 2 && sorted.last() - sorted.first() == sorted.size - 1 ->
            tr(Res.string.reader_comic_skipped_run, sorted.first(), sorted.last())
        else -> tr(Res.string.reader_comic_skipped_list, sorted.dropLast(1).joinToString(", "), sorted.last())
    }
}
