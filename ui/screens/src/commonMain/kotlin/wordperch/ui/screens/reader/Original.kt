package wordperch.ui.screens.reader

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.isCtrlPressed
import androidx.compose.ui.input.pointer.isMetaPressed
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.drop
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.client.Checkpoint
import wordperch.client.PdfLayout
import wordperch.client.SaveResult
import wordperch.client.WordPerchClient
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.rememberLoad

/*
 * A PDF in its original layout (#124): the server draws each page as a picture, at one of a few widths, and the
 * reader shows them in order. A place is the page's start in the reading text, so Text and Original open at the
 * same page and other devices follow along.
 */

/** The smallest of the server's [widths] that covers [pixels] on this screen, or the largest there is. */
internal fun pageWidth(widths: List<Int>, pixels: Float): Int = widths.sorted().let { w -> w.firstOrNull { it >= pixels } ?: w.last() }

/** The page (from 0) a place in the reading text falls on: the last page of its chapter that starts at or before it. */
internal fun pageOf(layout: PdfLayout, href: String?, offset: Int): Int {
    val same = layout.pages.indices.filter { layout.pages[it].href == href }
    return same.lastOrNull { layout.pages[it].offset <= offset } ?: same.firstOrNull() ?: 0
}

/** How far Select zooms a page on a TV, a step at a time, then back to the whole page. */
internal val tvZooms = listOf(1f, 1.5f, 2f, 3f)
internal fun nextZoom(zoom: Float): Float = tvZooms.firstOrNull { it > zoom + 0.01f } ?: 1f

/** A pan, kept so the zoomed page never leaves the screen: half the overhang either way, or none. */
internal fun clampPan(pan: Float, content: Float, view: Float): Float {
    val room = ((content - view) / 2f).coerceAtLeast(0f)
    return pan.coerceIn(-room, room)
}

/** Pages drawn for one book, kept for a while so turning back is instant. */
internal class PageImages(private val client: WordPerchClient, private val edition: String, private val display: Boolean, private val limit: Int = 12) {
    private val images = LinkedHashMap<Pair<Int, Int>, ImageBitmap>()

    /** Any width of [page] already here, the widest first, to show while a sharper one loads. */
    fun peek(page: Int): ImageBitmap? = images.entries.filter { it.key.first == page }.maxByOrNull { it.key.second }?.value

    @OptIn(ExperimentalResourceApi::class)
    suspend fun get(page: Int, width: Int): ImageBitmap? {
        images[page to width]?.let { return it }
        val image = runCatching { client.pdfPage(edition, page, width, display)?.decodeToImageBitmap() }.getOrNull() ?: return null
        images[page to width] = image
        while (images.size > limit) images.remove(images.keys.first())
        return image
    }
}

/** Page [page] (from 1) on white paper, as printed, at [width] pixels; blank paper until it arrives. */
@Composable
internal fun PdfPageImage(images: PageImages, page: Int, count: Int, width: Int, aspect: Float, modifier: Modifier = Modifier) {
    var shown by remember(page) { mutableStateOf(images.peek(page)) }
    LaunchedEffect(page, width) { images.get(page, width)?.let { shown = it } }
    Box(modifier.aspectRatio(aspect).background(Color.White).semantics { contentDescription = "Page $page of $count" }) {
        shown?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.FillBounds) }
    }
}

/**
 * Two fingers zoom by [onZoom]'s factor; so does a wheel with Ctrl or Cmd held, which is also how a browser
 * reports a trackpad pinch. Both are taken before the page list sees them, so it doesn't scroll at the same time.
 */
private fun Modifier.pinchZoom(onZoom: (Float) -> Unit) = pointerInput(Unit) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        do {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.changes.count { it.pressed } >= 2) {
                val zoom = event.calculateZoom()
                if (zoom != 1f) { onZoom(zoom); event.changes.forEach { it.consume() } }
            }
        } while (event.changes.any { it.pressed })
    }
}.pointerInput(Unit) {
    awaitPointerEventScope {
        while (true) {
            val event = awaitPointerEvent(PointerEventPass.Initial)
            if (event.type != PointerEventType.Scroll) continue
            if (!event.keyboardModifiers.isCtrlPressed && !event.keyboardModifiers.isMetaPressed) continue
            val dy = event.changes.firstOrNull()?.scrollDelta?.y ?: continue
            if (dy != 0f) onZoom(if (dy < 0f) 1.1f else 1f / 1.1f)
            event.changes.forEach { it.consume() }
        }
    }
}

/**
 * The PDF's pages one under another on a phone, tablet or browser (#124). Each page fills the width; two fingers or
 * Ctrl with the wheel zoom in, and a double tap shows each whole page instead, then the width again.
 */
@OptIn(FlowPreview::class)
@Composable
internal fun OriginalPages(
    model: AppModel, client: WordPerchClient, edition: String, title: String, checkpoint: Checkpoint?, look: ReaderLook,
    /** A text PDF can go back to its text in Display; a scan has only this. */
    canShowText: Boolean,
) {
    val loaded = rememberLoad(edition, client) { client.pdfLayout(edition) }
    var sheet by remember { mutableStateOf(false) }
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    val phone = wp.isPhone
    Box(Modifier.fillMaxSize().background(wp.colors.canvas).windowInsetsPadding(safe)) {
        when (val st = loaded.state) {
            Load.Loading -> androidx.compose.foundation.layout.Column(Modifier.fillMaxSize()) {
                ReaderTopBar(model, title, null, panel = false, onType = null)
                Box(Modifier.padding(horizontal = wp.sizes.spaceMarginX.dp)) { Skeletons(5) }
            }
            is Load.Failed -> androidx.compose.foundation.layout.Column(Modifier.fillMaxSize()) {
                ReaderTopBar(model, title, null, panel = false, onType = null)
                Failed(model, st, loaded.retry)
            }
            is Load.Ready -> {
                val layout = st.value
                val list = rememberLazyListState(pageOf(layout, checkpoint?.href, checkpoint?.offset ?: 0))
                PageList(client, edition, layout, list)
                SavePlace(model, client, edition, layout, list, checkpoint)
                val page = list.firstVisibleItemIndex + 1
                Box(Modifier.align(Alignment.TopCenter)) {
                    ReaderTopBar(model, title, "Page $page of ${layout.pages.size}", panel = false, onType = { sheet = !sheet })
                }
            }
        }
        if (!phone && sheet) Box(Modifier.align(Alignment.TopEnd).padding(top = 56.dp, end = 24.dp)) {
            WpSheet("Display", Modifier.width(400.dp).heightIn(max = 680.dp), onDismiss = { sheet = false }) {
                DisplayOptions(look, model.platform, pdf = canShowText, pages = true)
            }
        }
    }
    if (phone) PageDrawer("Display", sheet, { sheet = false }) { DisplayOptions(look, model.platform, pdf = canShowText, pages = true) }
}

@Composable
private fun PageList(client: WordPerchClient, edition: String, layout: PdfLayout, list: LazyListState) {
    val images = remember(edition) { PageImages(client, edition, display = false) }
    var fitPage by remember { mutableStateOf(false) }
    var zoom by remember { mutableFloatStateOf(1f) }
    val across = rememberScrollState()
    val scope = rememberCoroutineScope()
    val density = LocalDensity.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val view = maxWidth
        val viewPx = with(density) { view.toPx() }
        val tall = maxHeight - 72.dp
        fun zoomBy(factor: Float) {
            val before = zoom
            zoom = (zoom * factor).coerceIn(1f, 5f)
            // Keep the middle of the screen where it was as the pages grow or shrink.
            val middle = (across.value + viewPx / 2f) / (viewPx * before)
            scope.launch { across.scrollTo((middle * viewPx * zoom - viewPx / 2f).toInt().coerceAtLeast(0)) }
        }
        Box(
            Modifier.fillMaxSize()
                .pinchZoom(::zoomBy)
                .pointerInput(Unit) { detectTapGestures(onDoubleTap = { fitPage = !fitPage; zoom = 1f; scope.launch { across.scrollTo(0) } }) }
                .horizontalScroll(across, enabled = zoom > 1f),
        ) {
            LazyColumn(
                state = list,
                modifier = Modifier.width(view * zoom).fillMaxHeight(),
                contentPadding = PaddingValues(top = 72.dp, bottom = 48.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                items(layout.pages.size, key = { it }) { i ->
                    val p = layout.pages[i]
                    val aspect = (p.width / p.height).takeIf { it.isFinite() && it > 0f } ?: 0.77f
                    val base = if (fitPage) minOf(view, tall * aspect) else view
                    val shown = base * zoom
                    PdfPageImage(images, i + 1, layout.pages.size, pageWidth(layout.widths, with(density) { shown.toPx() }), aspect, Modifier.width(shown))
                }
            }
        }
    }
}

/** Saves the page on screen as the reader's place once it has stayed there a moment, as the text reader does. */
@OptIn(FlowPreview::class)
@Composable
private fun SavePlace(model: AppModel, client: WordPerchClient, edition: String, layout: PdfLayout, list: LazyListState, checkpoint: Checkpoint?) {
    val reader = (model.session as? Session.Reader)?.profile?.id ?: return
    var revision by remember(edition) { mutableIntStateOf(checkpoint?.revision ?: 0) }
    LaunchedEffect(edition, layout) {
        snapshotFlow { list.firstVisibleItemIndex }.distinctUntilChanged().drop(1).debounce(1_500).collect { i ->
            val page = layout.pages.getOrNull(i) ?: return@collect
            suspend fun save() = runCatching { client.saveProgress(edition, reader, page.href, page.offset, revision, model.platform.deviceName) }.getOrNull()
            when (val result = save()) {
                is SaveResult.Saved -> revision = result.checkpoint.revision
                // Another device saved since: this page is where the reader is now, so it is saved over it.
                is SaveResult.Moved -> {
                    revision = result.current?.revision ?: revision
                    (save() as? SaveResult.Saved)?.let { revision = it.checkpoint.revision }
                }
                null -> Unit
            }
        }
    }
}
