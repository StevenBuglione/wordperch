package wordperch.ui.screens.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitLongPressOrCancellation
import androidx.compose.foundation.gestures.awaitTouchSlopOrCancellation
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.unit.dp
import kotlin.math.abs
import wordperch.client.PdfLayout
import wordperch.client.PdfWord
import wordperch.client.PdfWords
import wordperch.client.ReaderBookmark
import wordperch.client.ReaderNote
import wordperch.client.WordPerchClient

/*
 * Highlights and bookmarks on a PDF's original pages (#124). A text PDF's marks stay on its text, as in Text view:
 * the server says where each word of a page is in the chapter's text and where it is printed, so a highlight is drawn
 * over the words it covers, and words chosen on the page make the same highlight. A scanned page has no words: its
 * bookmarks are the page and how far down it, in ten-thousandths, and highlights wait for text.
 */

/** A bookmark on a scanned page is this many steps from its top to its bottom, as the server keeps it. */
internal const val SCAN_PAGE_DEPTH = 10_000

/** A box on a page, as fractions of it from the top left. */
internal data class PageBox(val x: Float, val y: Float, val w: Float, val h: Float)

/** Words in reading order as boxes, one for each run of them on a line. */
internal fun lineBoxes(words: List<PdfWord>): List<PageBox> {
    val out = mutableListOf<PageBox>()
    for (w in words) {
        val last = out.lastOrNull()
        val sameLine = last != null && w.x >= last.x &&
            abs((last.y + last.h / 2f) - (w.y + w.h / 2f)) < minOf(last.h, w.h) * 0.5f
        if (last != null && sameLine) {
            val top = minOf(last.y, w.y)
            out[out.size - 1] = PageBox(last.x, top, maxOf(last.x + last.w, w.x + w.w) - last.x, maxOf(last.y + last.h, w.y + w.h) - top)
        } else out += PageBox(w.x, w.y, w.w, w.h)
    }
    return out
}

/** Boxes over the words of [words] that are in [start, end) of chapter [href]. */
internal fun markBoxes(words: PdfWords, href: String, start: Int, end: Int): List<PageBox> =
    if (words.href != href || end <= start) emptyList() else lineBoxes(words.words.filter { it.end > start && it.start < end })

/** The word under a point on the page, as fractions of it, or the nearest one; a line away counts for more than across. */
internal fun wordAt(words: List<PdfWord>, x: Float, y: Float): Int? {
    if (words.isEmpty()) return null
    words.indexOfFirst { x >= it.x && x <= it.x + it.w && y >= it.y && y <= it.y + it.h }.takeIf { it >= 0 }?.let { return it }
    return words.indices.minBy { i ->
        val w = words[i]
        val dx = maxOf(w.x - x, 0f, x - (w.x + w.w))
        val dy = maxOf(w.y - y, 0f, y - (w.y + w.h))
        dx * dx + 16f * dy * dy
    }
}

/** Words [from] to [to] of a page, either way round, as a passage: where it starts and ends, and its words as the text has them. */
internal data class PagePassage(val start: Int, val end: Int, val quote: String)

internal fun passage(words: List<PdfWord>, from: Int, to: Int): PagePassage {
    val a = minOf(from, to)
    val b = maxOf(from, to)
    val quote = StringBuilder()
    for (i in a..b) {
        // Halves of a word broken at a line's end meet in the text with nothing between them.
        if (i > a && words[i].start > words[i - 1].end) quote.append(' ')
        quote.append(words[i].text)
    }
    return PagePassage(words[a].start, words[b].end, quote.toString())
}

/** How far down page [page] (from 0) a bookmark at [href]/[offset] sits, as a fraction, or null when it is on another page. */
internal fun bookmarkDepth(layout: PdfLayout, page: Int, words: PdfWords?, href: String, offset: Int): Float? {
    val here = layout.pages.getOrNull(page) ?: return null
    if (here.href != href) return null
    if (!layout.text) return (offset.toFloat() / SCAN_PAGE_DEPTH).coerceIn(0f, 1f)
    if (pageOf(layout, href, offset) != page) return null
    return words?.words?.firstOrNull { it.end > offset }?.y ?: 0f
}

/**
 * Where a bookmark made with [depth] of page [page] (from 0) at the top of the screen goes: on a scan, the page and
 * that depth; on a text PDF, the first word from there down, or the page's start. And the words it starts on.
 */
internal fun bookmarkHere(layout: PdfLayout, page: Int, words: PdfWords?, depth: Float): Pair<Pair<String, Int>, String> {
    val at = layout.pages[page]
    if (!layout.text) return (at.href to (depth.coerceIn(0f, 1f) * SCAN_PAGE_DEPTH).toInt()) to "Page ${page + 1}" // i18n-ignore: saved with the bookmark as its excerpt; Original.kt matches it
    val list = words?.words.orEmpty()
    val first = list.indexOfFirst { it.y + it.h > depth }.takeIf { it >= 0 && depth > 0.02f } ?: 0
    if (list.isEmpty()) return (at.href to at.offset) to "Page ${page + 1}" // i18n-ignore: saved with the bookmark as its excerpt
    val excerpt = passage(list, first, minOf(list.lastIndex, first + 11)).quote
    return (at.href to if (first == 0) at.offset else list[first].start) to excerpt
}

/** Words chosen on one page, [from] to [to] by index, either way round. */
internal data class PageChoice(val page: Int, val from: Int, val to: Int)

/** The reader's marks in one PDF, and the words of the pages that have been shown. */
internal class PageMarks(private val client: WordPerchClient, private val edition: String, private val display: Boolean, val text: Boolean) {
    val words = mutableStateMapOf<Int, PdfWords>()
    val notes = mutableStateListOf<ReaderNote>()
    val bookmarks = mutableStateListOf<ReaderBookmark>()

    /** The words of page [page] (from 0), asked for once; a scan has none to ask for. */
    suspend fun wordsOf(page: Int): PdfWords? {
        if (!text) return null
        words[page]?.let { return it }
        return runCatching { client.pdfWords(edition, page + 1, display) }.getOrNull()?.also { words[page] = it }
    }

    suspend fun load(bookId: String) {
        runCatching { client.notes(bookId, display).notes }.onSuccess { list -> notes.clear(); notes.addAll(list.filter { it.placement == null }) }
        runCatching { client.bookmarks(bookId, display) }.onSuccess { list -> bookmarks.clear(); bookmarks.addAll(list) }
    }
}

private val marker = Color(0xFFFFCF3F).copy(alpha = 0.55f)
private val choosing = Color(0xFF3D7BFF).copy(alpha = 0.32f)
private val ribbon = Color(0xFFD9452B)

/** The reader's highlights, the words being chosen and bookmark ribbons, drawn over page [page] (from 0). */
@Composable
internal fun PageMarksLayer(marks: PageMarks, layout: PdfLayout, page: Int, choice: PageChoice?) {
    LaunchedEffect(page) { marks.wordsOf(page) }
    val words = marks.words[page]
    Canvas(Modifier.fillMaxSize()) {
        fun box(b: PageBox, color: Color, blend: BlendMode = BlendMode.SrcOver) = drawRect(color,
            Offset(b.x * size.width - 1.5f, b.y * size.height), Size(b.w * size.width + 3f, b.h * size.height), blendMode = blend)
        if (words != null) {
            for (n in marks.notes) for (b in markBoxes(words, n.href, n.start, n.end)) box(b, marker, BlendMode.Multiply)
            choice?.takeIf { it.page == page }?.let { c ->
                val list = words.words
                if (c.from in list.indices && c.to in list.indices) for (b in lineBoxes(list.subList(minOf(c.from, c.to), maxOf(c.from, c.to) + 1))) box(b, choosing)
            }
        }
        for (m in marks.bookmarks) {
            val depth = bookmarkDepth(layout, page, words, m.href, m.offset) ?: continue
            // A ribbon at the page's right edge, level with the bookmarked line.
            val w = 14.dp.toPx()
            val h = 22.dp.toPx()
            val x = size.width - 26.dp.toPx()
            val y = (depth * size.height - 4.dp.toPx()).coerceIn(0f, size.height - h)
            drawPath(Path().apply {
                moveTo(x, y); lineTo(x + w, y); lineTo(x + w, y + h); lineTo(x + w / 2f, y + h - 6.dp.toPx()); lineTo(x, y + h); close()
            }, ribbon)
        }
    }
}

/**
 * Choosing words on a page: a long press, or a drag with a mouse, picks the word there, and moving on takes in the
 * words up to where the pointer is. On a scan, which has no words, [onScan] says why nothing can be chosen.
 */
internal fun Modifier.chooseWords(marks: PageMarks, page: Int, onChoice: (PageChoice) -> Unit, onScan: () -> Unit) = pointerInput(page, marks.text) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        val start = if (down.type == PointerType.Mouse) {
            awaitTouchSlopOrCancellation(down.id) { change, _ -> change.consume() } ?: return@awaitEachGesture
        } else {
            awaitLongPressOrCancellation(down.id) ?: return@awaitEachGesture
        }
        if (!marks.text) { onScan(); return@awaitEachGesture }
        val words = marks.words[page]?.words?.takeIf { it.isNotEmpty() } ?: return@awaitEachGesture
        fun at(p: Offset) = wordAt(words, p.x / size.width, p.y / size.height) ?: 0
        val anchor = at(if (down.type == PointerType.Mouse) down.position else start.position)
        onChoice(PageChoice(page, anchor, at(start.position)))
        start.consume()
        drag(start.id) { change ->
            onChoice(PageChoice(page, anchor, at(change.position)))
            change.consume()
        }
    }
}
