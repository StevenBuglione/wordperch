package wordperch.ui.screens.reader

import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.isShiftPressed
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.text
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.style.Hyphens
import androidx.compose.ui.text.style.LineBreak
import androidx.compose.ui.text.style.TextIndent
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import wordperch.client.BlockDescriptor
import wordperch.client.ReadingMark
import wordperch.client.WordPerchClient
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_paged_open_note
import wordperch.ui.screens.resources.reader_paged_page_of
import wordperch.ui.screens.resources.reader_paged_pages_of

/*
 * Pages (F-07, web and tablet): a chapter laid out a page at a time, whole lines only, and on a wide screen two pages
 * side by side like an open book. Tap or click the right side, swipe, or press → / Page Down / Space for the next page.
 * Turning stays in the chapter (#181): its last page ends with [end], the end-of-chapter step, which is the way on.
 */

/** One paragraph, set and measured for the page width. */
private class SetParagraph(val passage: Passage, val block: Int, val layout: TextLayoutResult, val setting: Setting, val headingGap: Float)

/** Lines [from] to [to] (exclusive) of a paragraph, placed [y] pixels down its page; or a picture when [figure] is set. */
private class Piece(val para: SetParagraph?, val from: Int, val to: Int, val y: Float, val height: Float, val figure: ReadingMark? = null)

@Composable
internal fun PagedView(
    client: WordPerchClient, edition: String, blocks: List<BlockDescriptor>, texts: MutableMap<String, String>,
    markup: Map<String, List<ReadingMark>>, loadMarkup: suspend (String) -> Unit, look: ReaderLook, size: Float, side: Dp, measure: Dp,
    at: Int, onAt: (Int) -> Unit, marked: (String, Int, Int) -> List<IntRange>,
    onTap: () -> Unit, onHold: (Passage, Int?) -> Unit, onNote: (OpenNote) -> Unit,
    /** The spread on screen: its section and the text from its first line to its last. */
    onSeen: (String, Int, Int) -> Unit = { _, _, _ -> },
    /** A place to turn to: a block and a character in it, such as the place another device saved. */
    aim: Pair<Int, Int>? = null, onAimed: () -> Unit = {},
    /** The end-of-chapter step, set after the chapter's last line or on a page of its own. */
    end: @Composable () -> Unit,
) {
    val c = wp.colors
    val density = LocalDensity.current
    val measurer = rememberTextMeasurer(64)
    // The chapter on screen, and its blocks' indices.
    var href by remember { mutableStateOf(blocks.getOrNull(at)?.href) }
    val chapter = remember(href) { blocks.indices.filter { blocks[it].href == href } }
    var loaded by remember(href) { mutableStateOf(false) }
    LaunchedEffect(href) {
        val h = href ?: return@LaunchedEffect
        loadMarkup(h)
        for (i in chapter) if (texts[blocks[i].id] == null) runCatching { client.block(edition, blocks[i].id).text }.getOrNull()?.let { texts[blocks[i].id] = it }
        loaded = true
    }
    // Where to land once the chapter is set: a page holding this block, or the chapter's last page when going back.
    var target by remember { mutableIntStateOf(at) }
    var toLast by remember { mutableStateOf(false) }
    var targetOffset by remember { mutableIntStateOf(-1) }
    var page by remember(href) { mutableIntStateOf(0) }
    // The block last reported as the spread's first, and jumps asked for from outside (contents, search, scrubber).
    var reported by remember { mutableIntStateOf(-1) }
    // The spread's first character, so laying the chapter out again keeps the same page in view.
    var held by remember { mutableIntStateOf(-1) }
    var jumps by remember { mutableIntStateOf(0) }
    LaunchedEffect(at) {
        if (at == reported) return@LaunchedEffect
        val h = blocks.getOrNull(at)?.href ?: return@LaunchedEffect
        target = at; toLast = false
        if (h != href) href = h else jumps++
    }
    LaunchedEffect(aim) {
        val (i, o) = aim ?: return@LaunchedEffect
        val h = blocks.getOrNull(i)?.href ?: return@LaunchedEffect
        // The furthest place there is stands for the chapter's last page, where its end-of-chapter step is.
        target = i; targetOffset = if (o == Int.MAX_VALUE) -1 else o; toLast = o == Int.MAX_VALUE
        if (h != href) href = h else jumps++
        onAimed()
    }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val top = 64.dp; val bottom = 64.dp; val gutter = 64.dp
        val wide = maxWidth >= 980.dp && look.columns == 2
        val columns = if (wide) 2 else 1
        val columnWidth = if (wide) minOf((maxWidth - side * 2 - gutter) / 2, measure) else minOf(maxWidth - side * 2, measure)
        val pageHeight = maxHeight - top - bottom
        val widthPx = with(density) { columnWidth.roundToPx() }
        val heightPx = with(density) { pageHeight.toPx() }
        val setLayout = LocalPageSetting.current
        val ownFamily = LocalReaderFamily.current
        val gapPx = with(density) { setLayout.gap(size, (size * if (wp.isPhone) 0.9f else 0.82f).dp).toPx() }

        val marks = href?.let { markup[it] }
        val serif = look.serif
        val bookFont = wp.book; val uiFont = wp.ui
        val bodyLine = look.lineHeight(wp.sizes.typeReadingLineHeight)
        val pages: List<List<Piece>> = remember(href, loaded, marks, widthPx, heightPx, size, serif, look.spacing, look.justify, look.dropCaps, notesVersion(marked, href), setLayout, ownFamily) {
            val opening = firstBody(marks.orEmpty())
            if (!loaded) return@remember emptyList()
            val paragraphs = ArrayList<SetParagraph>()
            val figures = ArrayList<Pair<Int, ReadingMark>>()
            for (i in chapter) {
                val block = blocks[i]
                for (p in blockParagraphs(blocks, i, texts) ?: continue) {
                    val set = setting(p.start, p.end, p.text, marks, size, c.reading.copy(alpha = 0.72f), look.dropCaps)
                    set.figures.forEach { figures += paragraphs.size to it }
                    val body = set.heading == null
                    val styled = buildAnnotatedString {
                        append(p.text)
                        if (body) spaceWords(p.text, setLayout.wordEm * size, setLayout.letterEm * size)
                        for ((r, s) in set.spans) addStyle(s, r.first.coerceIn(0, p.text.length), (r.last + 1).coerceIn(0, p.text.length))
                        for (r in marked(block.href, p.start, p.end)) {
                            val a = (r.first - p.start).coerceIn(0, p.text.length); val b = (r.last + 1 - p.start).coerceIn(0, p.text.length)
                            if (b > a) addStyle(SpanStyle(background = c.reading.copy(alpha = 0.16f)), a, b)
                        }
                    }
                    val style = TextStyle(color = if (set.epigraph) c.reading.copy(alpha = 0.82f) else c.reading, fontFamily = ownFamily ?: if (serif) bookFont else uiFont,
                        letterSpacing = if (body) (setLayout.letterEm * size).sp else TextUnit.Unspecified,
                        textIndent = if (setLayout.indents(p.start, opening, !body, set.epigraph)) TextIndent(firstLine = setLayout.indentEm.em) else null,
                        hyphens = if (setLayout.hyphens && body) Hyphens.Auto else Hyphens.Unspecified,
                        lineBreak = if (setLayout.hyphens && body) LineBreak.Paragraph else LineBreak.Unspecified,
                        fontSize = (set.heading?.let { headingSize(it, size) } ?: if (set.epigraph) epigraphSize(size) else size).sp,
                        fontWeight = if (set.heading != null) FontWeight.SemiBold else FontWeight.Normal,
                        lineHeight = (if (set.heading != null) 1.25f else bodyLine).em,
                        textAlign = when { set.epigraph -> TextAlign.Center; look.justify && set.heading == null -> TextAlign.Justify; else -> TextAlign.Start },
                        lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None))
                    val layout = measurer.measure(styled, style, constraints = Constraints(maxWidth = widthPx))
                    paragraphs += SetParagraph(p, i, layout, set, if (set.heading != null) gapPx else 0f)
                }
            }
            // Lay the lines into pages: a paragraph that doesn't fit breaks between lines, never through one.
            val out = ArrayList<List<Piece>>()
            var current = ArrayList<Piece>()
            var y = 0f
            fun turn() { if (current.isNotEmpty()) out += current; current = ArrayList(); y = 0f }
            for ((n, para) in paragraphs.withIndex()) {
                for ((_, figure) in figures.filter { it.first == n }) {
                    val h = minOf(widthPx * 0.62f, heightPx * 0.7f)
                    if (y > 0 && y + h > heightPx) turn()
                    current += Piece(null, 0, 0, y, h, figure); y += h + gapPx
                }
                if (y > 0) y += para.headingGap
                val layout = para.layout
                var line = 0
                while (line < layout.lineCount) {
                    val startTop = layout.getLineTop(line)
                    var last = line
                    while (last < layout.lineCount && y + (layout.getLineBottom(last) - startTop) <= heightPx) last++
                    if (last == line) {
                        if (y == 0f) last = line + 1 else { turn(); continue }
                    }
                    val h = layout.getLineBottom(last - 1) - startTop
                    current += Piece(para, line, last, y, h)
                    y += h
                    line = last
                    if (line < layout.lineCount) turn()
                }
                y += gapPx
                if (y >= heightPx) turn()
            }
            turn()
            // The end-of-chapter step goes under the last line, or on a page of its own when there's no room.
            val room = with(density) { END_STEP.toPx() }
            val used = out.lastOrNull()?.lastOrNull()?.let { it.y + it.height } ?: 0f
            if (out.isNotEmpty() && used + room > heightPx) out += emptyList<Piece>()
            out
        }
        val perSpread = columns
        val spreads = (pages.size + perSpread - 1) / perSpread
        // Land on the page holding the target block once the chapter is laid out.
        LaunchedEffect(pages, jumps) {
            if (pages.isEmpty()) return@LaunchedEffect
            // A place inside a block lands on the page whose lines reach past it.
            // A paragraph can run on from one block into the next, so a place is found by where its lines reach.
            val aimAt = when {
                targetOffset >= 0 -> targetOffset
                target == reported && held >= 0 -> held
                else -> blocks.getOrNull(target)?.takeIf { it.href == href }?.start
            }
            val p = if (toLast) pages.size - 1 else pages.indexOfFirst { pg ->
                pg.any { it.para != null && (if (aimAt != null) it.para.passage.start + it.para.layout.getLineEnd(it.to - 1) > aimAt
                    else it.para.block >= target) }
            }.let { if (it < 0) 0 else it }
            targetOffset = -1
            page = (p / perSpread) * perSpread
            toLast = false
        }
        // Tell the reader which block the spread starts with, so the place is saved and the progress line moves.
        LaunchedEffect(page, pages) {
            val owner = pages.getOrNull(page)?.firstOrNull { it.para != null }?.para?.block ?: return@LaunchedEffect
            val text = (page until minOf(page + perSpread, pages.size)).flatMap { pages[it] }.filter { it.para != null && it.to > it.from }
            val first = text.firstOrNull()?.para
            val last = text.lastOrNull()
            // The block holding the spread's first line, which may be after the block its paragraph began in.
            val top = first?.let { it.passage.start + it.layout.getLineStart(text.first().from) }
            val block = top?.let { t -> chapter.firstOrNull { t >= blocks[it].start && t < blocks[it].end } } ?: owner
            held = top ?: -1
            if (block != reported) { reported = block; target = block; onAt(block) }
            if (first != null && last?.para != null) {
                val a = first.passage.start + first.layout.getLineStart(text.first().from)
                val b = last.para.passage.start + last.para.layout.getLineEnd(last.to - 1)
                if (b > a) onSeen(first.passage.href, a, b)
            }
        }
        // Turning never leaves the chapter: the next one opens from its end-of-chapter step, Contents or the chapter control.
        fun next() { if (page + perSpread < pages.size) page += perSpread }
        fun previous() { if (page - perSpread >= 0) page -= perSpread }
        Box(Modifier.fillMaxSize().focusRequester(focus).focusable()
            .onPreviewKeyEvent { e ->
                if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                when (e.key) {
                    Key.DirectionRight, Key.PageDown -> { next(); true }
                    Key.DirectionLeft, Key.PageUp -> { previous(); true }
                    Key.Spacebar -> { if (e.isShiftPressed) previous() else next(); true }
                    else -> false
                }
            }
            .pointerInput(pages, page) {
                var dragged = 0f
                detectHorizontalDragGestures(onDragStart = { dragged = 0f }, onDragEnd = {
                    if (dragged < -60) next() else if (dragged > 60) previous()
                }) { _, amount -> dragged += amount }
            }
            // Space between paragraphs, the margins and the gutter turn pages or show the controls too.
            .pointerInput(pages, page) {
                detectTapGestures { at ->
                    when {
                        at.x < this@pointerInput.size.width * 0.22f -> previous()
                        at.x > this@pointerInput.size.width * 0.78f -> next()
                        else -> onTap()
                    }
                }
            }) {
            Row(Modifier.align(Alignment.TopCenter).padding(top = top), horizontalArrangement = Arrangement.spacedBy(gutter)) {
                for (k in 0 until columns) {
                    val pieces = pages.getOrNull(page + k)
                    Box(Modifier.width(columnWidth).height(pageHeight)) {
                        pieces?.forEach { piece -> PieceView(client, edition, piece, columnWidth, onTap, onHold, onNote, next = ::next, previous = ::previous) }
                        // The chapter's last page ends with its end-of-chapter step.
                        if (pages.isNotEmpty() && page + k == pages.size - 1) {
                            if (pieces.isNullOrEmpty()) Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { end() }
                            else {
                                val used = with(density) { (pieces.last().let { it.y + it.height }).toDp() }
                                Box(Modifier.fillMaxWidth().offset(y = used + 40.dp)) { end() }
                            }
                        }
                    }
                }
            }
            if (pages.isNotEmpty()) {
                val shown = page / perSpread + 1
                WpText(if (columns == 2) stringResource(Res.string.reader_paged_pages_of, number(page + 1), number(minOf(page + 2, pages.size)), number(pages.size))
                    else stringResource(Res.string.reader_paged_page_of, number(shown), number(spreads)),
                    13f, c.text3, Modifier.align(Alignment.BottomCenter).padding(bottom = 22.dp))
            }
        }
    }
}

/** Room the end-of-chapter step needs under a chapter's last line. */
private val END_STEP = 220.dp

/** A key for the highlights in the chapter on screen, so pages are set again when one is added. */
private fun notesVersion(marked: (String, Int, Int) -> List<IntRange>, href: String?): Int =
    href?.let { marked(it, 0, Int.MAX_VALUE).hashCode() } ?: 0

@Composable
private fun PieceView(
    client: WordPerchClient, edition: String, piece: Piece, width: Dp,
    onTap: () -> Unit, onHold: (Passage, Int?) -> Unit, onNote: (OpenNote) -> Unit, next: () -> Unit, previous: () -> Unit,
) {
    // Where this line of text sits on screen, and focus to come back to when a note it holds closes.
    val placed = remember { arrayOfNulls<androidx.compose.ui.layout.LayoutCoordinates>(1) }
    val back = remember { androidx.compose.ui.focus.FocusRequester() }
    val density = LocalDensity.current
    val y = with(density) { piece.y.toDp() }
    val h = with(density) { piece.height.toDp() }
    piece.figure?.let { f ->
        Box(Modifier.offset(y = y).width(width).height(h), contentAlignment = Alignment.Center) { BookPicture(client, edition, f, max = h) }
        return
    }
    val para = piece.para ?: return
    val layout = para.layout
    val lineTop = layout.getLineTop(piece.from)
    val words = para.passage.text.substring(layout.getLineStart(piece.from), layout.getLineEnd(piece.to - 1, visibleEnd = true))
    val lineFrom = layout.getLineStart(piece.from); val lineTo = layout.getLineEnd(piece.to - 1, visibleEnd = true)
    val notesHere = para.setting.notes.filter { (r, _) -> r.first in lineFrom until lineTo }
    Canvas(Modifier.offset(y = y).size(width, h)
        .onGloballyPositioned { placed[0] = it }
        .then(if (notesHere.isEmpty()) Modifier else Modifier.focusRequester(back).focusable())
        .semantics {
            text = AnnotatedString(words)
            if (notesHere.isNotEmpty()) customActions = notesHere.map { (r, n) ->
                androidx.compose.ui.semantics.CustomAccessibilityAction(tr(Res.string.reader_paged_open_note, para.passage.text.substring(r.first, (r.last + 1).coerceAtMost(para.passage.text.length)))) {
                    onNote(OpenNote(n, placed[0]?.localToRoot(Offset.Zero)?.y ?: 0f, back)); true
                }
            }
        }
        .pointerInput(para, piece.from) {
            detectTapGestures(
                onTap = { at ->
                    val i = layout.getOffsetForPosition(Offset(at.x, at.y + lineTop))
                    val note = para.setting.notes.firstOrNull { i in (it.first.first - 1)..(it.first.last + 1) }
                    when {
                        note != null -> onNote(OpenNote(note.second, placed[0]?.localToRoot(at)?.y ?: at.y, back))
                        at.x < size.width * 0.28f -> previous()
                        at.x > size.width * 0.72f -> next()
                        else -> onTap()
                    }
                },
                onLongPress = { at -> onHold(para.passage, layout.getOffsetForPosition(Offset(at.x, at.y + lineTop))) },
            )
        }) {
        clipRect { translate(top = -lineTop) { drawText(layout) } }
    }
}
