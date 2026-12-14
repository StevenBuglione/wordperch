package wordperch.ui.screens.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlass
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.screens.Speaker
import wordperch.ui.screens.say
import kotlin.math.roundToInt
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_chapter_continue
import wordperch.ui.screens.resources.reader_chapter_next
import wordperch.ui.screens.resources.reader_playback_chapter_complete
import wordperch.ui.screens.resources.reader_playback_look_back
import wordperch.ui.screens.resources.reader_playback_pause

/** Keep the exact word on its page or paragraph. At the scroll limit, the requested
 * paragraph can still be visible below the top, even in a later block. */
internal fun pageAnchor(
    block: Int, top: Int, end: Int, saved: Pair<Int, Int>, lastBlockAtScrollLimit: Int? = null,
): Pair<Int, Int> {
    if (saved.first == block && saved.second in top until end) return saved
    if (lastBlockAtScrollLimit != null && saved.first in block..lastBlockAtScrollLimit &&
        saved.second >= 0 && (saved.first > block || saved.second >= top)) return saved
    return block to top
}

/**
 * Offsets stay in the source string's UTF-16 coordinates, including newlines and repeated spaces. A word that doesn't
 * [fit] (on a phone, one too wide even at its smallest size) goes in two or more even steps, each but the last ending
 * with a hyphen; the steps keep the word's own offsets (#181).
 */
internal class FocusLine(val text: String, private val fits: ((String) -> Boolean)? = null) {
    private val ranges = Regex("\\S+").findAll(text).flatMap { m -> split(m.range) }.toList()
    val words = ranges.mapIndexed { i, r ->
        val piece = text.substring(r)
        if (i + 1 < ranges.size && ranges[i + 1].first == r.last + 1) "$piece-" else piece
    }
    private fun split(r: IntRange): List<IntRange> {
        val fits = fits ?: return listOf(r)
        if (fits(text.substring(r))) return listOf(r)
        val length = r.last - r.first + 1
        // The fewest even pieces that each fit with their hyphen, never parting a surrogate pair.
        for (parts in 2..maxOf(2, length / 3)) {
            val size = (length + parts - 1) / parts
            val out = ArrayList<IntRange>()
            var from = r.first
            while (from <= r.last) {
                var to = minOf(r.last + 1, from + size)
                if (to <= r.last && text[to].isLowSurrogate()) to++
                out.add(from until to)
                from = to
            }
            if (out.withIndex().all { (i, p) -> fits(text.substring(p) + if (i < out.lastIndex) "-" else "") }) return out
        }
        return listOf(r)
    }
    fun wordAt(offset: Int): Int = ranges.indexOfFirst { it.last >= offset }.takeIf { it >= 0 } ?: words.lastIndex.coerceAtLeast(0)
    fun start(n: Int) = ranges.getOrNull(n)?.first ?: text.length
    fun end(n: Int) = ranges.getOrNull(n)?.let { it.last + 1 } ?: text.length
    fun sentenceStart(n: Int): Int {
        var i = n.coerceIn(0, words.lastIndex.coerceAtLeast(0))
        while (i > 0 && !endsSentence(words[i - 1])) i--
        return i
    }
    fun next(n: Int) = (n + sentenceSpan(words, n)).coerceAtMost(words.size)
    fun previous(n: Int): Int {
        val first = sentenceStart(n)
        return if (n - first < 3 && first > 0) sentenceStart(first - 1) else first
    }
    fun sample(index: Int, count: Int) = words.subList(index, (index + count).coerceAtMost(words.size)).joinToString(" ")
    fun context(n: Int) = words.subList(sentenceStart(n), next(n)).joinToString(" ").take(240)
}

/** One clock for phone, web and TV. A seek interrupts the current delay or utterance. */
@Composable
internal fun FocusClock(
    line: FocusLine?, playing: Boolean, look: ReaderLook, sentences: Boolean, speaker: Speaker?, seek: Int,
    index: () -> Int, move: (Int) -> Unit, done: () -> Unit,
) {
    val advance by rememberUpdatedState(done)
    val voice = speaker?.takeIf { look.focusVoice && !sentences && !it.unavailable }
    LaunchedEffect(line, playing, look.pace, look.focusWords, voice, seek) {
        if (!playing || line == null) return@LaunchedEffect
        val words = line.words
        while (index() < words.size) {
            val n = index()
            if (voice != null) {
                val last = (line.next(n) - 1).coerceAtMost(n + 45)
                val start = line.start(n)
                val phrase = line.text.substring(start, line.end(last))
                if (voice.say(phrase, (look.pace / 170f).coerceIn(0.8f, 2.5f), null) { a, _ ->
                    move(line.wordAt(start + a).coerceIn(n, last))
                }) {
                    move(last + 1)
                    continue
                }
                look.focusVoice(false)
                return@LaunchedEffect
            }
            val count = if (sentences) sentenceSpan(words, n) else look.focusWords.coerceAtMost(words.size - n)
            val w = words[n + count - 1].trimEnd('\'', '"', '’', '”', ')')
            val pause = if (!look.focusPause) 1.0 else when {
                endsSentence(w) -> 2.0
                w.endsWith(',') || w.endsWith(';') -> 1.5
                w.length > 8 -> 1.3
                else -> 1.0
            }
            delay((60_000.0 / look.pace * count * pause).toLong())
            move(n + count)
        }
        advance()
    }
}

internal fun focusPivot(word: String): IntRange {
    val target = when (word.length) { 0, 1 -> 0; in 2..5 -> 1; in 6..9 -> 2; in 10..13 -> 3; else -> 4 }
    val start = if (target > 0 && word[target].isLowSurrogate()) target - 1 else target
    var after = (start + if (word.getOrNull(start)?.isHighSurrogate() == true) 2 else 1).coerceAtMost(word.length)
    while (after < word.length && word[after].category == CharCategory.NON_SPACING_MARK) after++
    return start until after
}

/** Keep kerning and the spoken word intact. Align the measured glyph, including proportional and italic faces. */
@Composable
internal fun PinnedWord(
    word: String, base: Float, serif: Boolean, phrase: Boolean = false,
    /** Where across the width the focus letter sits: the middle, or about 38% from the left on a phone (#181). */
    at: Float = 0.5f,
    /** The smallest a single word may shrink to, as a share of [base]; a longer one is split before it gets here. */
    floor: Float = 0f,
) {
    if (word.isEmpty()) return
    val c = wp.colors
    val pivot = focusPivot(word)
    val text = buildAnnotatedString {
        append(word)
        if (!phrase) addStyle(SpanStyle(color = c.position), pivot.first, pivot.last + 1)
    }
    val style = TextStyle(fontFamily = if (serif) wp.book else wp.ui, fontWeight = FontWeight.Medium,
        fontSize = base.sp, color = c.text1)
    val measure = rememberTextMeasurer()
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val natural = measure.measure(text, style, softWrap = false)
        val center = if (phrase) natural.size.width / 2f else natural.getBoundingBox(pivot.first).center.x
        // The word's real extents either side of its focus letter, each against the room on its side.
        val room = (constraints.maxWidth - 4).coerceAtLeast(1).toFloat()
        val fit = minOf(1f, room * at / center.coerceAtLeast(1f), room * (1 - at) / (natural.size.width - center).coerceAtLeast(1f),
            constraints.maxHeight.toFloat() / natural.size.height.coerceAtLeast(1))
        val scale = if (phrase) fit else maxOf(fit, floor)
        val fitted = style.copy(fontSize = (base * scale).sp)
        val result = measure.measure(text, fitted, softWrap = false)
        val anchor = if (phrase) result.size.width / 2f else result.getBoundingBox(pivot.first).center.x
        Layout({ BasicText(text, style = fitted, softWrap = false, maxLines = 1) }) { children, limits ->
            val item = children.single().measure(limits.copy(minWidth = 0))
            layout(limits.maxWidth, item.height) { item.place((limits.maxWidth * at - anchor).roundToInt(), 0) }
        }
    }
}

/**
 * Up next, at a chapter's end in Focus and Listen (#181): a countdown that, run out, does what Continue does: the
 * chapter is recorded as complete and the next one opens. Pause, Back and Look back stop it, and the chapter isn't
 * completed.
 */
internal class UpNext(seconds: Int, private val complete: () -> Unit, private val next: () -> Unit, private val stay: () -> Unit) {
    var left by mutableIntStateOf(seconds); private set
    /** Whether the reader went on or stayed; the countdown does nothing more after either. */
    var settled = false; private set
    fun proceed() { if (!settled) { settled = true; complete(); next() } }
    fun pause() { if (!settled) { settled = true; stay() } }
    suspend fun run() {
        while (left > 0 && !settled) { delay(1000); if (!settled) left-- }
        proceed()
    }
}

/** The timer is owned by the visible card. Leaving, pausing or opening the debrief cancels it. */
@Composable
internal fun NextChapter(
    model: AppModel, bookId: String?, title: String, chapter: Int?,
    onNext: () -> Unit, onStay: () -> Unit,
    /** Continue, or the countdown running out: the chapter is complete. */
    onComplete: () -> Unit = {},
) {
    val tv = wp.isTv
    val c = wp.colors
    val first = remember { FocusRequester() }
    val next by rememberUpdatedState(onNext)
    val stay by rememberUpdatedState(onStay)
    val complete by rememberUpdatedState(onComplete)
    val upNext = remember { UpNext(10, { complete() }, { next() }, { stay() }) }
    val seconds = upNext.left
    fun proceed() = upNext.proceed()
    DisposableEffect(model) {
        val back: () -> Boolean = { upNext.pause(); true }
        model.closeOverlay = back
        onDispose { if (model.closeOverlay === back) model.closeOverlay = null }
    }
    LaunchedEffect(Unit) {
        if (tv) first.requestFocus()
        upNext.run()
    }
    Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.94f)).pointerInput(Unit) { detectTapGestures {} }
        .padding(horizontal = 16.dp), contentAlignment = Alignment.Center) {
        Column(Modifier.widthIn(max = if (tv) 1040.dp else 444.dp).fillMaxWidth().pullToDismiss { upNext.pause() }.wpGlass(RoundedCornerShape(30.dp))
            .padding(if (tv) 44.dp else 22.dp), verticalArrangement = Arrangement.spacedBy(if (tv) 36.dp else 18.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 32.dp else 16.dp)) {
                Box(Modifier.size(if (tv) 96.dp else 56.dp), contentAlignment = Alignment.Center) {
                    Canvas(Modifier.fillMaxSize().padding(3.dp)) {
                        val stroke = Stroke(if (tv) 5.dp.toPx() else 3.dp.toPx(), cap = StrokeCap.Round)
                        drawCircle(c.fill2, style = stroke)
                        drawArc(c.position, -90f, seconds * 36f, false, style = stroke)
                    }
                    WpText(seconds.toString(), if (tv) 36f else 21f, c.text1, weight = FontWeight.Medium)
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    WpText(chapter?.let { stringResource(Res.string.reader_playback_chapter_complete, number(it)) } ?: title, if (tv) 25f else 14f, c.text2, maxLines = 1)
                    WpText(stringResource(Res.string.reader_chapter_next), if (tv) 74f else 30f, c.text1, book = true, weight = FontWeight.Medium, maxLines = 1)
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton(stringResource(Res.string.reader_chapter_continue), ::proceed, Modifier.weight(1f).focusRequester(first), compact = !tv, icon = WpIcons.play)
                WpButton(stringResource(Res.string.reader_playback_pause), { upNext.pause() }, Modifier.weight(1f), kind = ButtonKind.SECONDARY, compact = !tv)
            }
            if (chapter != null && bookId != null) WpButton(stringResource(Res.string.reader_playback_look_back, number(chapter)), {
                upNext.pause()
                model.open(Route.Debrief(bookId, title, chapter))
            }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED, compact = !tv, icon = WpIcons.history)
        }
    }
}

/** A playing reader has no visible buttons to receive the browser's keyboard focus. */
@Composable
internal fun Modifier.readerKeyboard(): Modifier {
    if (wp.device != wordperch.ui.tokens.Device.WEB) return this
    val focus = remember { FocusRequester() }
    LaunchedEffect(focus) { focus.requestFocus() }
    return focusRequester(focus).focusable()
}

/** Media keys work even without visible controls. Arrows on TV belong to the remote's focus graph. */
@Composable
internal fun PlaybackKeys(model: AppModel, play: () -> Unit, previous: () -> Unit, next: () -> Unit) {
    val toggle by rememberUpdatedState(play)
    val back by rememberUpdatedState(previous)
    val forward by rememberUpdatedState(next)
    DisposableEffect(model) {
        val handle: (Key) -> Boolean = { key ->
            when {
                key == Key.MediaPlayPause || (!model.isTv && key == Key.Spacebar) -> { toggle(); true }
                key == Key.MediaRewind || (!model.isTv && key == Key.DirectionLeft) -> { back(); true }
                key == Key.MediaFastForward || (!model.isTv && key == Key.DirectionRight) -> { forward(); true }
                else -> false
            }
        }
        model.playbackKey = handle
        onDispose { if (model.playbackKey === handle) model.playbackKey = null }
    }
}
