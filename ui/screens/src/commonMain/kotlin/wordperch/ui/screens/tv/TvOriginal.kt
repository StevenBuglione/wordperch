package wordperch.ui.screens.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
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
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import wordperch.client.DisplayBookOpen
import wordperch.client.PdfLayout
import wordperch.client.WordPerchClient
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.reader.PageImages
import wordperch.ui.screens.reader.PdfPageImage
import wordperch.ui.screens.reader.ReaderLook
import wordperch.ui.screens.reader.clampPan
import wordperch.ui.screens.reader.nextZoom
import wordperch.ui.screens.reader.pageOf
import wordperch.ui.screens.reader.pageWidth
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.tv_hint_zoom
import wordperch.ui.screens.resources.tv_hint_zoomed
import wordperch.ui.screens.resources.tv_where_page
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number

/**
 * A PDF's pages on the TV (#124), each whole on the screen. Left and right turn the page. Select zooms in a step at a
 * time and then back to the whole page; while zoomed, the arrows move around the page and Back shows it whole again.
 * Down opens Display, where a text PDF goes back to its text.
 */
@OptIn(FlowPreview::class)
@Composable
internal fun TvOriginal(model: AppModel, client: WordPerchClient, bookId: String, open: DisplayBookOpen, look: ReaderLook, initialPage: Int? = null) {
    val loaded = rememberLoad(open.editionId, client) { client.pdfLayout(open.editionId, display = true) }
    when (val st = loaded.state) {
        Load.Loading -> Box(Modifier.fillMaxSize().padding(wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
        is Load.Failed -> Failed(model, st, loaded.retry, Modifier.fillMaxSize())
        is Load.Ready -> TvPdfPages(model, client, bookId, open, st.value, look, initialPage)
    }
}

@OptIn(FlowPreview::class)
@Composable
private fun TvPdfPages(model: AppModel, client: WordPerchClient, bookId: String, open: DisplayBookOpen, layout: PdfLayout, look: ReaderLook, initialPage: Int?) {
    val c = wp.colors
    val images = remember(open.editionId) { PageImages(client, open.editionId, display = true) }
    // The reader's highlights and bookmarks, shown on the page; a TV doesn't change them.
    val marks = remember(open.editionId) { wordperch.ui.screens.reader.PageMarks(client, open.editionId, display = true, text = layout.text) }
    LaunchedEffect(bookId, open.editionId) { marks.load(bookId) }
    var page by remember(layout) { mutableIntStateOf(initialPage ?: pageOf(layout, open.href, open.offset)) }
    var zoom by remember { mutableFloatStateOf(1f) }
    var panX by remember { mutableFloatStateOf(0f) }
    var panY by remember { mutableFloatStateOf(0f) }
    var display by remember { mutableStateOf(false) }
    val focus = remember { FocusRequester() }
    val density = LocalDensity.current

    // Back shows the whole page again before it leaves the book.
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

    // The page on screen is the reader's place, saved once it has stayed a moment.
    var revision by remember(open) { mutableIntStateOf(open.revision) }
    LaunchedEffect(layout) {
        snapshotFlow { page }.distinctUntilChanged().drop(1).debounce(1_500).collect { i ->
            val p = layout.pages.getOrNull(i) ?: return@collect
            runCatching { client.displaySaveProgress(open.editionId, p.href, p.offset, revision) }.getOrNull()?.let { revision = it.checkpoint.revision }
        }
    }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val viewW = with(density) { maxWidth.toPx() }
        // Under the title line, with a margin below the page.
        val viewH = with(density) { (maxHeight - 156.dp).toPx() }
        val p = layout.pages.getOrNull(page) ?: return@BoxWithConstraints
        val aspect = (p.width / p.height).takeIf { it.isFinite() && it > 0f } ?: 0.77f
        // The whole page fits the screen under the title line.
        val fitW = minOf(viewW, viewH * aspect)
        val fitH = fitW / aspect
        val stepX = viewW / 4f
        val stepY = viewH / 4f
        fun turn(by: Int) {
            val next = (page + by).coerceIn(0, layout.pages.lastIndex)
            if (next != page) { page = next; panX = 0f; panY = 0f }
        }
        fun pan(dx: Float, dy: Float) {
            panX = clampPan(panX + dx, fitW * zoom, viewW)
            panY = clampPan(panY + dy, fitH * zoom, viewH)
        }
        Column(
            Modifier.fillMaxSize().focusRequester(focus).onKeyEvent { event ->
                if (event.type != KeyEventType.KeyDown || display) return@onKeyEvent false
                val zoomed = zoom > 1f
                when (event.key) {
                    Key.DirectionCenter, Key.Enter, Key.NumPadEnter -> {
                        val before = zoom
                        zoom = nextZoom(zoom)
                        when {
                            zoom == 1f -> { panX = 0f; panY = 0f }
                            // Zooming in starts at the top of the page, where reading starts.
                            before == 1f -> { panX = 0f; panY = clampPan(Float.MAX_VALUE, fitH * zoom, viewH) }
                            else -> pan(0f, 0f)
                        }
                        true
                    }
                    Key.DirectionRight -> { if (zoomed) pan(-stepX, 0f) else turn(1); true }
                    Key.DirectionLeft -> { if (zoomed) pan(stepX, 0f) else turn(-1); true }
                    Key.DirectionDown -> { if (zoomed) pan(0f, -stepY) else display = true; true }
                    Key.DirectionUp -> { if (zoomed) pan(0f, stepY); zoomed }
                    Key.PageDown, Key.MediaFastForward, Key.Spacebar -> { turn(1); true }
                    Key.PageUp, Key.MediaRewind -> { turn(-1); true }
                    Key.Menu -> { display = true; true }
                    else -> false
                }
            }.focusable(!display),
        ) {
            Row(Modifier.fillMaxWidth().padding(horizontal = wp.sizes.spaceMarginX.dp, vertical = 36.dp), verticalAlignment = Alignment.CenterVertically) {
                WpText(stringResource(Res.string.tv_where_page, open.title, number(page + 1), number(layout.pages.size)), wp.sizes.typeSmallSize, c.text3, Modifier.weight(1f), maxLines = 1)
                if (!display) WpText(stringResource(if (zoom > 1f) Res.string.tv_hint_zoomed else Res.string.tv_hint_zoom),
                    wp.sizes.typeFootnoteSize, c.text4, maxLines = 1)
            }
            // The zoomed page stays under the title line.
            Box(Modifier.fillMaxSize().clipToBounds(), contentAlignment = Alignment.TopCenter) {
                val width = pageWidth(layout.widths, fitW * zoom)
                PdfPageImage(images, page + 1, layout.pages.size, width, aspect,
                    Modifier.size(with(density) { fitW.toDp() }, with(density) { fitH.toDp() })
                        .graphicsLayer { scaleX = zoom; scaleY = zoom; translationX = panX; translationY = panY }) {
                    wordperch.ui.screens.reader.PageMarksLayer(marks, layout, page, null)
                }
            }
        }
        // The page takes the remote whenever Display is closed; asked once it is laid out.
        LaunchedEffect(display) { if (!display) runCatching { focus.requestFocus() } }
        // The next page is drawn ahead, so turning is instant.
        LaunchedEffect(page) { layout.pages.getOrNull(page + 1)?.let { images.get(page + 2, pageWidth(layout.widths, fitW)) } }
        if (display) {
            Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.62f)))
            TvDisplay(look, open.title, Modifier.align(Alignment.TopEnd), pdf = layout.text, pages = true)
        }
    }
}
