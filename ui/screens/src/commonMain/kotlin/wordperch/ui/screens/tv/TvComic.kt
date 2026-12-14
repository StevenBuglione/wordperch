package wordperch.ui.screens.tv

import wordperch.ui.screens.reader.issuesSkipped
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import wordperch.client.DisplayBookOpen
import wordperch.client.PdfLayout
import wordperch.client.ShelfBook
import wordperch.client.WordPerchClient
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.reader.ComicPrefs
import wordperch.ui.screens.reader.PageImages
import wordperch.ui.screens.reader.PageMarks
import wordperch.ui.screens.reader.PageMarksLayer
import wordperch.ui.screens.reader.PdfPageImage
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.clampPan
import wordperch.ui.screens.reader.comicKey
import wordperch.ui.screens.reader.comicViews
import wordperch.ui.screens.reader.nextZoom
import wordperch.ui.screens.reader.pageWidth
import wordperch.ui.screens.reader.turnFor
import wordperch.ui.screens.reader.viewOf
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.tv_comic_end
import wordperch.ui.screens.resources.tv_comic_last
import wordperch.ui.screens.resources.tv_comic_next
import wordperch.ui.screens.resources.tv_comic_select_to_read
import wordperch.ui.screens.resources.tv_hint_zoom
import wordperch.ui.screens.resources.tv_hint_zoomed
import wordperch.ui.screens.resources.tv_where_end_of_issue
import wordperch.ui.screens.resources.tv_where_page
import wordperch.ui.screens.resources.tv_where_pages
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number

/**
 * A comic on the TV (#125): two pages side by side after the cover, unless Display says one, and a wide page alone.
 * Left and right turn the way the comic reads, so a manga's next page is to the left. Select zooms in a step at a
 * time, the arrows move around while zoomed, and Back shows the whole screen again. After the last page comes the
 * end of the issue, where Select opens the next one.
 */
@Composable
internal fun TvComic(model: AppModel, client: WordPerchClient, bookId: String, open: DisplayBookOpen, look: ReaderLook) {
    val loaded = rememberLoad(open.editionId, client) { client.pdfLayout(open.editionId, display = true) }
    when (val st = loaded.state) {
        Load.Loading -> Box(Modifier.fillMaxSize().padding(wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
        is Load.Failed -> Failed(model, st, loaded.retry, Modifier.fillMaxSize())
        is Load.Ready -> TvComicPages(model, client, bookId, open, st.value, look)
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun TvComicPages(model: AppModel, client: WordPerchClient, bookId: String, open: DisplayBookOpen, layout: PdfLayout, look: ReaderLook) {
    val c = wp.colors
    val images = remember(open.editionId) { PageImages(client, open.editionId, display = true) }
    val marks = remember(open.editionId) { PageMarks(client, open.editionId, display = true, text = false) }
    LaunchedEffect(bookId, open.editionId) { marks.load(bookId) }
    val prefs = remember(layout, bookId) { ComicPrefs(look.deviceStore, comicKey(layout, bookId), layout.direction) }
    var next by remember(bookId) { mutableStateOf<ShelfBook?>(null) }
    var skipped by remember(bookId) { mutableStateOf<String?>(null) }
    LaunchedEffect(bookId) {
        runCatching { client.nextIssue(bookId, display = true) }.getOrNull()?.let { next = it.book; skipped = issuesSkipped(it.skipped) }
    }
    // A TV has no scroll: one page or two.
    val two = prefs.layout(wide = true) != "single"
    val views = remember(layout, two) { comicViews(layout.pages, two) }
    var page by remember(open.editionId) { mutableIntStateOf(layout.pages.indexOfFirst { it.href == open.href }.coerceAtLeast(0)) }
    var atEnd by remember(open.editionId) { mutableStateOf(false) }
    val view = if (atEnd) views.size else viewOf(views, page)
    var zoom by remember { mutableFloatStateOf(1f) }
    var panX by remember { mutableFloatStateOf(0f) }
    var panY by remember { mutableFloatStateOf(0f) }
    var display by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    val density = LocalDensity.current

    DisposableEffect(Unit) {
        model.backStep = {
            when {
                display -> { display = false; true }
                zoom > 1f -> { zoom = 1f; panX = 0f; panY = 0f; true }
                else -> false
            }
        }
        onDispose { model.backStep = null }
    }

    var revision by remember(open) { mutableIntStateOf(open.revision) }
    suspend fun save(href: String) {
        runCatching { client.displaySaveProgress(open.editionId, href, 0, revision) }.getOrNull()?.let { revision = it.checkpoint.revision }
    }
    LaunchedEffect(layout) {
        snapshotFlow { page }.distinctUntilChanged().drop(1).debounce(1_500).collect { i -> layout.pages.getOrNull(i)?.let { save(it.href) } }
    }
    // The end of the issue completes it, as a chapter read on the TV.
    LaunchedEffect(atEnd) {
        if (!atEnd) return@LaunchedEffect
        val last = layout.pages.last().href
        save(last)
        runCatching { client.completeChapter(open.editionId, last, "tv", display = true) }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val viewW = with(density) { maxWidth.toPx() }
        val viewH = with(density) { (maxHeight - 156.dp).toPx() }
        fun turn(by: Int) {
            val target = (view + by).coerceIn(0, views.size)
            if (target == view) return
            zoom = 1f; panX = 0f; panY = 0f
            if (target == views.size) atEnd = true else { atEnd = false; page = views[target].first() }
        }
        fun pan(dx: Float, dy: Float) {
            panX = clampPan(panX + dx, viewW * zoom, viewW)
            panY = clampPan(panY + dy, viewH * zoom, viewH)
        }
        Column(
            Modifier.fillMaxSize().focusRequester(focus).onKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown || display) return@onKeyEvent false
                val zoomed = zoom > 1f
                when (event.key) {
                    Key.DirectionCenter, Key.Enter, Key.NumPadEnter -> {
                        if (atEnd) { next?.let { model.open(Route.Reader(it.id, it.title)) } ?: model.back(); return@onKeyEvent true }
                        val before = zoom
                        zoom = nextZoom(zoom)
                        when {
                            zoom == 1f -> { panX = 0f; panY = 0f }
                            // Zooming in starts at the top of the first page, where reading starts.
                            before == 1f -> { panX = clampPan(if (prefs.rtl) -Float.MAX_VALUE else Float.MAX_VALUE, viewW * zoom, viewW); panY = clampPan(Float.MAX_VALUE, viewH * zoom, viewH) }
                            else -> pan(0f, 0f)
                        }
                        true
                    }
                    Key.DirectionRight -> { if (zoomed) pan(-viewW / 4f, 0f) else turn(turnFor(1, prefs.rtl)); true }
                    Key.DirectionLeft -> { if (zoomed) pan(viewW / 4f, 0f) else turn(turnFor(-1, prefs.rtl)); true }
                    Key.DirectionDown -> { if (zoomed) pan(0f, -viewH / 4f) else display = true; true }
                    Key.DirectionUp -> { if (zoomed) pan(0f, viewH / 4f); zoomed }
                    Key.PageDown, Key.MediaFastForward, Key.Spacebar -> { turn(1); true }
                    Key.PageUp, Key.MediaRewind -> { turn(-1); true }
                    Key.Menu -> { display = true; true }
                    else -> false
                }
            }.focusable(!display),
        ) {
            Row(Modifier.fillMaxWidth().padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                val total = number(layout.pages.size)
                val where = if (atEnd) stringResource(Res.string.tv_where_end_of_issue, open.title) else views[view].let { v ->
                    if (v.size == 2) stringResource(Res.string.tv_where_pages, open.title, number(v[0] + 1), number(v[1] + 1), total)
                    else stringResource(Res.string.tv_where_page, open.title, number(v[0] + 1), total)
                }
                WpText(where, wp.sizes.typeSmallSize, c.text3, Modifier.weight(1f), maxLines = 1)
                if (!display && !atEnd) WpText(stringResource(if (zoom > 1f) Res.string.tv_hint_zoomed else Res.string.tv_hint_zoom),
                    wp.sizes.typeFootnoteSize, c.text4, maxLines = 1)
            }
            Box(Modifier.fillMaxSize().clipToBounds(), contentAlignment = Alignment.TopCenter) {
                if (atEnd) {
                    TvComicEnd(open.title, next, skipped)
                    return@Box
                }
                val pages = views[view]
                val aspects = pages.map { i -> layout.pages[i].let { p -> (p.width / p.height).takeIf { it.isFinite() && it > 0f } ?: 0.66f } }
                val fitH = minOf(viewH, viewW / aspects.sum())
                val order = if (prefs.rtl) pages.indices.reversed() else pages.indices
                Row(Modifier.graphicsLayer { scaleX = zoom; scaleY = zoom; translationX = panX; translationY = panY }) {
                    for (k in order) {
                        val i = pages[k]
                        val w = fitH * aspects[k]
                        PdfPageImage(images, i + 1, layout.pages.size, pageWidth(layout.widths, w * zoom), aspects[k],
                            Modifier.size(with(density) { w.toDp() }, with(density) { fitH.toDp() })) { PageMarksLayer(marks, layout, i, null) }
                    }
                }
            }
        }
        LaunchedEffect(display) { if (!display) runCatching { focus.requestFocus() } }
        // The next screen is drawn ahead, so turning is instant.
        LaunchedEffect(view) {
            views.getOrNull(view + 1)?.forEach { i -> images.get(i + 1, pageWidth(layout.widths, viewW / 2f)) }
        }
        if (display) {
            Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.62f)))
            TvDisplay(look, open.title, Modifier.align(Alignment.TopEnd), pages = true, comic = prefs)
        }
    }
}

/** The end of an issue on the TV: Select opens the next one, or goes back when there isn't one. */
@Composable
private fun TvComicEnd(title: String, next: ShelfBook?, skipped: String? = null) {
    val c = wp.colors
    Box(Modifier.fillMaxSize().padding(bottom = 120.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = 760.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText(stringResource(Res.string.tv_comic_end), 22f, c.text3, weight = FontWeight.SemiBold)
            WpText(title, 40f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
            Spacer(Modifier.height(24.dp))
            if (next != null) {
                Column(Modifier.fillMaxWidth().background(c.primary, RoundedCornerShape(wp.sizes.radiusSheet.dp)).padding(28.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpText(stringResource(Res.string.tv_comic_next), 20f, c.textOnPrimary.copy(alpha = 0.8f), weight = FontWeight.SemiBold)
                    WpText(next.title, 32f, c.textOnPrimary, weight = FontWeight.SemiBold, maxLines = 2)
                    skipped?.let { WpText(it, 22f, c.textOnPrimary.copy(alpha = 0.8f), maxLines = 2) }
                    WpText(stringResource(Res.string.tv_comic_select_to_read), 20f, c.textOnPrimary.copy(alpha = 0.8f))
                }
            } else {
                WpText(stringResource(Res.string.tv_comic_last), 24f, c.text2, lineHeight = 1.4f)
            }
        }
    }
}
