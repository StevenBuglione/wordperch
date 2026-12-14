package wordperch.ui.screens.reader

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalAccessibilityManager
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.pullToDismiss
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlassSource
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.KeepAwake
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Speaker
import wordperch.ui.screens.SpeechVoice
import wordperch.ui.screens.say
import wordperch.ui.screens.sentencesOf
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.common_off
import wordperch.ui.screens.resources.reader_listen_book_end
import wordperch.ui.screens.resources.reader_listen_chosen
import wordperch.ui.screens.resources.reader_listen_default_voice
import wordperch.ui.screens.resources.reader_listen_default_voice_detail
import wordperch.ui.screens.resources.reader_listen_device_voice
import wordperch.ui.screens.resources.reader_listen_end_of_book
import wordperch.ui.screens.resources.reader_listen_end_of_chapter
import wordperch.ui.screens.resources.reader_listen_hours
import wordperch.ui.screens.resources.reader_listen_min
import wordperch.ui.screens.resources.reader_listen_minutes
import wordperch.ui.screens.resources.reader_listen_no_voice
import wordperch.ui.screens.resources.reader_listen_read_by
import wordperch.ui.screens.resources.reader_listen_sample
import wordperch.ui.screens.resources.reader_listen_sleep_chapter_end
import wordperch.ui.screens.resources.reader_listen_sleep_in
import wordperch.ui.screens.resources.reader_listen_sleep_off
import wordperch.ui.screens.resources.reader_listen_sleep_timer
import wordperch.ui.screens.resources.reader_listen_speed
import wordperch.ui.screens.resources.reader_listen_stops_chapter_end
import wordperch.ui.screens.resources.reader_listen_stops_in
import wordperch.ui.screens.resources.reader_listen_tv_no_voice
import wordperch.ui.screens.resources.reader_listen_voice
import wordperch.ui.screens.resources.reader_listen_voices_here
import wordperch.ui.screens.resources.reader_listen_voices_note
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.tokens.Motion

/** What Listen reads: one chapter's paragraphs, and the paragraph to start at. [key] changes with the chapter. */
internal class ListenChapter(val key: String, val chapter: String?, val paras: List<String>, val start: Int, val offset: Int = 0)

internal val listenRates = listOf(0.8f, 1.0f, 1.2f, 1.5f, 1.8f)
private const val WORDS_A_MINUTE = 170.0

private fun rateLabel(r: Float) = (if (r % 1f == 0f) "${r.toInt()}.0" else r.toString()) + "×"
@Composable
private fun sleepLabel(m: Int) = when (m) {
    0 -> stringResource(Res.string.reader_listen_sleep_off)
    -1 -> stringResource(Res.string.reader_listen_sleep_chapter_end)
    else -> pluralStringResource(Res.plurals.reader_listen_sleep_in, m, number(m))
}
private fun wordCount(s: String) = s.split(Regex("\\s+")).count { it.isNotBlank() }
private fun clock(minutes: Double): String {
    val s = (minutes * 60).toInt().coerceAtLeast(0)
    return "${s / 60}:${(s % 60).toString().padStart(2, '0')}"
}

/**
 * Listen: the device's voice reads from where the reader is, the paragraph being read lit and its
 * current word in the reading-position gold. [onAt] follows the paragraph, for the reader's place;
 * [onNext] moves to the next chapter and returns false at the end of the book.
 */
@Composable
internal fun ListenPlayer(
    model: AppModel, bookId: String?, title: String, chapter: ListenChapter?,
    onAt: (Int, Int, Int) -> Unit, hasNext: Boolean, onNext: suspend () -> Boolean, onFocus: (() -> Unit)?, onClose: () -> Unit,
    /** On a TV, what the reader's phone asks: "pause" and "play". */
    remote: kotlinx.coroutines.flow.Flow<String>? = null, onPlaying: (Boolean) -> Unit = {},
    /** The chapter is complete: Continue, or Up next's countdown run out, or the book's end (#181). */
    onChapterEnd: () -> Unit = {},
    /** The book's share and time left, for the right of the progress line. */
    bookLabel: String = "",
    /** How the text looks, under Display (#73). */
    display: List<MenuRow> = emptyList(),
) {
    val c = wp.colors
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    val speaker = model.platform.speaker
    // Back removes the reader immediately, even while a platform utterance is in progress.
    androidx.compose.runtime.DisposableEffect(speaker) {
        onDispose { speaker?.stop() }
    }
    val store = model.platform.store
    var rate by remember { mutableStateOf(store.get("listen.rate")?.toFloatOrNull()?.takeIf { it in listenRates } ?: 1.0f) }
    var voice by remember { mutableStateOf(store.get("listen.voice")) }
    var playing by remember(bookId) { mutableStateOf(false) }
    KeepAwake(model, playing)
    var sleep by remember { mutableIntStateOf(0) }
    var resumeAfterVoice by remember { mutableStateOf(false) }
    var voices by remember { mutableStateOf(false) }
    var sleeping by remember { mutableStateOf(model.tourSleep.also { model.tourSleep = false }) }
    // When a sleep timer of minutes runs out, in seconds since the epoch, to count down to.
    var sleepEnds by remember { mutableStateOf(0L) }
    var restart by remember { mutableIntStateOf(0) }
    val key = chapter?.key
    var preview by remember(key) { mutableStateOf<Pair<Int, Int>?>(null) }
    val scanning = preview != null
    var p by remember(key) { mutableIntStateOf(chapter?.start ?: 0) }
    var s by remember(key) {
        val here = chapter?.paras?.getOrNull(p).orEmpty()
        mutableIntStateOf(sentencesOf(here).indexOfLast { it.first <= (chapter?.offset ?: 0) }.coerceAtLeast(0))
    }
    var resumeAt by remember(key) { mutableIntStateOf(chapter?.offset ?: 0) }
    var countdown by remember(key) { mutableStateOf(false) }
    // Preview the saved word before Play. Finding it must not speak or record a read range.
    var word by remember(key) {
        val text = chapter?.paras?.getOrNull(p)
        val start = text?.let { FocusLine(it) }?.let { line ->
            val n = line.wordAt(resumeAt)
            if (line.words.isEmpty()) null else line.start(n) until line.end(n)
        }
        mutableStateOf(start)
    }
    var ended by remember { mutableStateOf(false) }

    val report by androidx.compose.runtime.rememberUpdatedState(onAt)
    val advance by androidx.compose.runtime.rememberUpdatedState(onNext)
    val chapterEnded by androidx.compose.runtime.rememberUpdatedState(onChapterEnd)
    val endAtChapter by androidx.compose.runtime.rememberUpdatedState(sleep == -1)
    // The reading itself: a sentence at a time, so back and ahead move by sentences.
    LaunchedEffect(key, playing, rate, voice, restart, scanning) {
        val ch = chapter ?: return@LaunchedEffect
        val sp = speaker ?: return@LaunchedEffect
        if (!playing || scanning) return@LaunchedEffect
        while (isActive) {
            val para = ch.paras.getOrNull(p)
            if (para == null) {
                word = null
                playing = false
                when {
                    !hasNext -> { ended = true; sleep = 0; chapterEnded() }
                    endAtChapter -> sleep = 0
                    ch.chapter == null -> playing = advance()
                    else -> countdown = true
                }
                return@LaunchedEffect
            }
            val sentence = sentencesOf(para).getOrNull(s)
            if (sentence == null) { p += 1; s = 0; word = null; resumeAt = 0; continue }
            val (at, text) = sentence
            val skip = (resumeAt - at).coerceIn(0, text.length)
            val base = at + skip
            if (skip < text.length) {
                report(p, base, base)
                if (!sp.say(text.drop(skip), rate, voice) { a, b ->
                    word = (base + a) until (base + b)
                    resumeAt = base + a
                    report(p, resumeAt, base + b)
                }) {
                    playing = false
                    return@LaunchedEffect
                }
            }
            s += 1
            resumeAt = 0
        }
    }
    // A sleep timer of minutes pauses the voice when it runs out.
    LaunchedEffect(sleep) {
        if (sleep <= 0) { sleepEnds = 0; return@LaunchedEffect }
        sleepEnds = sleepNow() + sleep * 60L
        delay(sleep * 60_000L)
        playing = false; countdown = false; sleep = 0
    }

    val paras = chapter?.paras.orEmpty()
    val axis = remember(key) { ReadingAxis(paras.map(::wordCount)) }
    val total = axis.total.coerceAtLeast(1)
    val prior = remember(key, p, s) {
        paras.take(p).sumOf(::wordCount) + sentencesOf(paras.getOrElse(p) { "" }).take(s).sumOf { wordCount(it.second) }
    }
    val active = remember(key, p, s) { sentencesOf(paras.getOrNull(p).orEmpty()).getOrNull(s) }
    val done = (prior + (active?.let { (start, text) -> wordCount(text.take((resumeAt - start).coerceIn(0, text.length))) } ?: 0)).coerceAtMost(total)
    val wpm = WORDS_A_MINUTE * rate
    // Preview changes the highlighted text only. Cancel resumes at the last spoken word.
    val sampleAt = preview?.first
    val sampleLine = remember(key, sampleAt) { sampleAt?.let { FocusLine(paras[it]) } }
    val sample = preview?.second?.let { n -> sampleLine?.let { it.start(n) until it.end(n) } }
    val state = ListenState(
        sentenceAt = sample?.first ?: active?.first ?: 0, title = title, chapter = chapter?.chapter, paras = paras,
        at = sampleAt ?: p, word = sample ?: word.takeIf { model.followVoice }, playing = playing, scanning = scanning,
        fraction = done.toFloat() / total, elapsed = clock(done / wpm),
        left = chapterLine(done.toFloat() / total, ((total - done) / wpm).toInt()), book = bookLabel,
        brief = chapterBrief(done.toFloat() / total, ((total - done) / wpm).toInt()),
        rate = rate, sleep = sleep, ended = ended,
        voiceName = speaker?.let { sp -> voice?.let { v -> sp.voices.firstOrNull { it.id == v }?.name } } ?: stringResource(Res.string.reader_listen_device_voice),
        canSpeak = speaker != null && !speaker.unavailable,
    )
    LaunchedEffect(playing) { onPlaying(playing) }
    LaunchedEffect(remote) {
        remote?.collect { a ->
            val can = speaker != null && !speaker.unavailable
            when (a) {
                "pause" -> playing = false
                "play" -> if (can && !playing) { if (ended) { ended = false; p = 0; s = 0 }; playing = true }
            }
        }
    }
    fun skip(forward: Boolean) {
        if (paras.isEmpty()) return
        val current = sentencesOf(paras.getOrNull(p).orEmpty())
        when {
            forward && s < current.lastIndex -> s++
            forward && p < paras.lastIndex -> { p++; s = 0 }
            forward -> return
            s > 0 -> s--
            p > 0 -> { p--; s = sentencesOf(paras[p]).lastIndex.coerceAtLeast(0) }
        }
        resumeAt = sentencesOf(paras[p]).getOrNull(s)?.first ?: 0
        word = resumeAt..resumeAt
        report(p, resumeAt, resumeAt)
        restart++
        ended = false
    }
    fun seek(fraction: Float) {
        val (i, n) = axis.locate(fraction) ?: return
        val line = FocusLine(paras[i])
        val start = line.start(n)
        p = i
        s = sentencesOf(paras[i]).indexOfLast { it.first <= start }.coerceAtLeast(0)
        resumeAt = start
        word = start until line.end(n)
        report(p, start, start)
        restart++
        ended = false
    }
    val controls = ListenControls(
        target = if (axis.total == 0) null else SeekTarget(
            label = { clock(total * it / wpm) + " / " + clock(total / wpm) }, move = ::seek,
            step = (wpm / (6.0 * total)).toFloat().coerceIn(1f / total, 1f),
            preview = { preview = it?.let(axis::locate) },
        ),
        toggle = { if (speaker != null && !speaker.unavailable) { if (ended) { ended = false; p = 0; s = 0 }; playing = !playing } },
        back = { skip(false) },
        ahead = { skip(true) },
        speed = { rate = listenRates.getOrElse(listenRates.indexOf(rate) + 1) { listenRates[0] }; store.put("listen.rate", rate.toString()) },
        setRate = { r -> rate = r; store.put("listen.rate", r.toString()) },
        sleep = { sleeping = true },
        voices = { if (speaker != null) { resumeAfterVoice = playing; voices = true; playing = false } },
        focus = onFocus,
        close = { speaker?.stop(); onClose() },
        display = display,
    )
    PlaybackKeys(model, controls.toggle, controls.back, controls.ahead)
    fun closeVoice() {
        voices = false
        speaker?.stop()
        playing = resumeAfterVoice
    }
    if (voices || sleeping) androidx.compose.runtime.DisposableEffect(voices, sleeping) {
        val back: () -> Boolean = { if (voices) closeVoice() else sleeping = false; true }
        model.closeOverlay = back
        onDispose { if (model.closeOverlay === back) model.closeOverlay = null }
    }
    // Listen covers the whole screen. Its controls stay inside the safe area; its sheets reach the edges.
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    Box(Modifier.fillMaxSize().readerKeyboard().background(c.canvas)) {
        Box(Modifier.fillMaxSize().windowInsetsPadding(safe)) {
        if (countdown) {
            NextChapter(model, bookId, title, chapter?.chapter?.let { Regex("\\d+").find(it)?.value?.toIntOrNull() }, // The number in "Chapter 7", in any language.
                onNext = { scope.launch { playing = advance(); countdown = false } },
                onStay = { countdown = false; skip(false) }, onComplete = { chapterEnded() })
            return@Box
        }
        when {
            wp.isTv -> if (!voices && !sleeping) TvListen(model, state, controls) else Unit
            else -> TouchListen(model, state, controls)
        }
        }
        if (sleeping) {
            val chapterLeft = ((total - done) / wpm).toInt().coerceAtLeast(1)
            SleepSheet(sleep, sleepEnds, chapterLeft, onPick = { sleep = it; sleeping = false }, onClose = { sleeping = false })
        }
        if (voices && speaker != null) {
            VoiceSheet(speaker, voice, rate, title,
                onVoice = { voice = it; if (it == null) store.remove("listen.voice") else store.put("listen.voice", it) },
                onRate = { rate = it; store.put("listen.rate", it.toString()) },
                onClose = ::closeVoice)
        }
    }
}

private class ListenState(
    val sentenceAt: Int, val title: String, val chapter: String?, val paras: List<String>, val at: Int, val word: IntRange?, val playing: Boolean,
    val fraction: Float, val elapsed: String, val left: String, val book: String, val rate: Float, val sleep: Int, val ended: Boolean,
    val voiceName: String, val canSpeak: Boolean, val scanning: Boolean, val brief: String,
)

private class ListenControls(
    val target: SeekTarget?,
    val toggle: () -> Unit, val back: () -> Unit, val ahead: () -> Unit, val speed: () -> Unit, val setRate: (Float) -> Unit, val sleep: () -> Unit,
    val voices: () -> Unit, val focus: (() -> Unit)?, val close: () -> Unit,
    val display: List<MenuRow> = emptyList(),
)

@Composable
private fun status(st: ListenState) = when {
    !st.canSpeak -> stringResource(Res.string.reader_listen_no_voice)
    st.ended -> stringResource(Res.string.reader_listen_book_end)
    else -> stringResource(Res.string.reader_listen_read_by, st.voiceName)
}

/** A paragraph as Listen shows it: dim around the one being read, and that one's current word in gold. */
@Composable
private fun ListenText(text: String, current: Boolean, word: IntRange?, size: Float, lineHeight: Float, modifier: Modifier = Modifier, onLayout: (androidx.compose.ui.text.TextLayoutResult) -> Unit = {}) {
    val c = wp.colors
    val styled = buildAnnotatedString {
        append(text)
        if (current && word != null) {
            val a = word.first.coerceIn(0, text.length); val b = (word.last + 1).coerceIn(0, text.length)
            if (b > a) addStyle(SpanStyle(color = c.position, textDecoration = TextDecoration.Underline), a, b)
        }
    }
    BasicText(styled, modifier, onTextLayout = onLayout, style = TextStyle(color = if (current) c.reading else c.text4, fontSize = size.sp,
        fontFamily = wp.book, lineHeight = lineHeight.em, textAlign = if (wp.isTv) TextAlign.Center else TextAlign.Start))
}

@Composable
private fun TouchListen(model: AppModel, st: ListenState, ctl: ListenControls) {
    val c = wp.colors
    val phone = wp.isPhone
    val list = rememberLazyListState()
    val glass = wordperch.ui.kit.rememberWpGlass()
    val still = wp.reduceMotion
    val timeout = LocalAccessibilityManager.current?.calculateRecommendedTimeoutMillis(
        Motion.IDLE_MS, containsIcons = true, containsText = true, containsControls = true,
    ) ?: Motion.IDLE_MS
    var visible by remember { mutableStateOf(true) }
    var holding by remember { mutableStateOf(false) }
    var activity by remember { mutableIntStateOf(0) }
    var keyboard by remember { mutableStateOf(false) }
    var hidden by remember(st.playing) { mutableStateOf(false) }
    val pinned = !st.playing || model.closeOverlay != null || model.platform.screenReaderOn || wp.a11y.fullDetail || keyboard
    LaunchedEffect(pinned, visible, holding, activity, timeout) {
        if (pinned) visible = true
        else if (visible && !holding) {
            delay(timeout)
            visible = false
        }
    }
    // Observe activity before children handle the gestures. A held scrub must never time out.
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxSize().onPreviewKeyEvent {
        keyboard = true
        hidden = false
        false
    }.pointerInput(Unit) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                holding = event.changes.any { it.pressed }
                if (event.type == PointerEventType.Press || event.type == PointerEventType.Release) {
                    keyboard = false
                    activity++
                } else if (event.type == PointerEventType.Move && !holding && event.changes.any { it.type == PointerType.Mouse }) {
                    visible = true
                    activity++
                }
            }
        }
    }) {
        val height = maxHeight
        val short = height < 560.dp
        val inset = if (short) 82.dp else (maxHeight * 0.28f).coerceAtMost(255.dp)
        var layout by remember(st.at, st.paras) { mutableStateOf<androidx.compose.ui.text.TextLayoutResult?>(null) }
        val lineTop = layout?.let {
            val line = it.getLineForOffset((st.word?.first ?: 0).coerceAtMost(it.layoutInput.text.length))
            it.getLineTop(line).toInt()
        } ?: 0
        LaunchedEffect(st.at, lineTop, inset) {
            if (st.at in st.paras.indices) {
                if (still || st.scanning || kotlin.math.abs(st.at - list.firstVisibleItemIndex) > 4) list.scrollToItem(st.at, lineTop)
                else list.animateScrollToItem(st.at, lineTop)
            }
        }
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(c.canvas)
            .pointerInput(st.playing) {
                detectTapGestures { if (hidden) { hidden = false; visible = true } else if (st.playing) visible = !visible }
            }, contentAlignment = Alignment.TopCenter) {
            LazyColumn(Modifier.widthIn(max = if (phone) 620.dp else 760.dp).fillMaxSize(), state = list,
                contentPadding = PaddingValues(start = if (phone) 28.dp else 48.dp, end = if (phone) 28.dp else 48.dp,
                    top = inset, bottom = height - inset),
                verticalArrangement = Arrangement.spacedBy(if (short) 16.dp else 26.dp)) {
                itemsIndexed(st.paras) { i, para ->
                    ListenText(para, i == st.at, st.word, if (short) 21f else if (phone) 24f else 28f, 1.5f, Modifier.fillMaxWidth()) {
                        if (i == st.at) layout = it
                    }
                }
            }
            // Soften text at the two crop edges when Listen is the only thing on screen.
            Box(Modifier.fillMaxSize().background(Brush.verticalGradient(
                0f to c.canvas, 0.10f to c.canvas.copy(alpha = 0f),
                0.86f to c.canvas.copy(alpha = 0f), 1f to c.canvas,
            )))
        }
        if (!visible && !pinned) Box(Modifier.align(Alignment.BottomStart).fillMaxWidth(st.fraction.coerceIn(0f, 1f))
            .height(2.dp).background(c.position))
        AnimatedVisibility((visible || pinned) && !hidden, enter = EnterTransition.None,
            exit = if (still) ExitTransition.None else fadeOut(tween(Motion.EXIT))) {
            androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass) {
                ReaderControlLayer(model, ReadMode.LISTEN, st.title, st.chapter, onBack = { model.back() }, onHide = { hidden = true; visible = false },
                    onMode = { m -> when (m) { ReadMode.FOCUS -> ctl.focus?.invoke(); ReadMode.PAGE -> ctl.close(); ReadMode.LISTEN -> Unit } },
                    fraction = st.fraction, ticks = emptyList(), leftLabel = st.left, rightLabel = st.book,
                    brief = st.brief, status = if (st.sleep != 0) sleepLabel(st.sleep) else null, target = ctl.target,
                    display = ctl.display, more = listenMenu(st, ctl),
                    transport = Transport(st.playing, ctl.toggle, ctl.back, ctl.ahead),
                    pace = PaceSteps(listenRates.map(::rateLabel), listenRates.indexOf(st.rate).coerceAtLeast(0)) { ctl.setRate(listenRates[it]) },
                    note = status(st).takeIf { !st.canSpeak || st.ended })
            }
        }
    }
}

@Composable
private fun listenMenu(st: ListenState, ctl: ListenControls) = listOfNotNull(
    if (st.canSpeak) MenuRow(stringResource(Res.string.reader_listen_voice), st.voiceName, onClick = ctl.voices) else null,
    MenuRow(stringResource(Res.string.reader_listen_speed), rateLabel(st.rate), choices = { listenRates.map { r -> MenuChoice(rateLabel(r), r == st.rate) { ctl.setRate(r) } } }),
    MenuRow(stringResource(Res.string.reader_listen_sleep_timer), if (st.sleep == 0) stringResource(Res.string.common_off) else sleepLabel(st.sleep), onClick = ctl.sleep),
)

@Composable
private fun TvListen(model: AppModel, st: ListenState, ctl: ListenControls) {
    val c = wp.colors
    val glass = wordperch.ui.kit.rememberWpGlass()
    val still = wp.reduceMotion
    val idle = remember { FocusRequester() }
    var visible by remember { mutableStateOf(true) }
    var transportFocused by remember { mutableStateOf(false) }
    var activity by remember { mutableIntStateOf(0) }
    val pinned = !st.playing || !st.canSpeak || model.closeOverlay != null || model.platform.screenReaderOn || wp.a11y.fullDetail
    val show = visible || pinned
    LaunchedEffect(pinned, visible, transportFocused, activity) {
        if (pinned) visible = true
        else if (visible && transportFocused) {
            delay(Motion.IDLE_MS)
            visible = false
        }
    }
    LaunchedEffect(show) { if (!show) idle.requestFocus() }
    val para = st.paras.getOrNull(st.at).orEmpty()
    val sentences = remember(para) { sentencesOf(para) }
    val (at, text) = sentences.lastOrNull { it.first <= st.sentenceAt } ?: (0 to para)
    // Use the same line breaks when controls appear, so the spoken word stays on its own line.
    val shift by animateDpAsState(if (show || still) 0.dp else 85.dp, if (still) snap() else tween(Motion.TOOLS_IN))
    Box(Modifier.fillMaxSize().wpGlassSource(glass).background(c.canvas)
        .padding(horizontal = 240.dp).padding(top = 170.dp, bottom = 340.dp)
        .graphicsLayer { translationY = shift.toPx() }, contentAlignment = Alignment.Center) {
        when {
            !st.canSpeak -> WpText(stringResource(Res.string.reader_listen_tv_no_voice), 44f, c.text2, book = true)
            st.ended -> WpText(stringResource(Res.string.reader_listen_end_of_book), 54f, c.text1, book = true)
            else -> ListenText(text, true, st.word?.let { (it.first - at)..(it.last - at) },
                when { text.length > 360 -> 36f; text.length > 190 -> 46f; else -> 58f }, 1.35f)
        }
    }
    // Let directional input reveal controls without also stepping out of the current sentence.
    Box(Modifier.fillMaxSize().onPreviewKeyEvent { event ->
        if (event.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
        activity++
        if (show) return@onPreviewKeyEvent false
        when (event.key) {
            Key.DirectionCenter, Key.Enter, Key.NumPadEnter, Key.Spacebar -> { ctl.toggle(); true }
            // The same remote in every mode (#73): Left and Right step a sentence, Down brings the bar.
            Key.DirectionLeft, Key.MediaRewind -> { ctl.back(); true }
            Key.DirectionRight, Key.MediaFastForward -> { ctl.ahead(); true }
            Key.DirectionUp, Key.DirectionDown, Key.Menu -> { visible = true; true }
            else -> false
        }
    }) {
        if (!show) Box(Modifier.align(Alignment.BottomStart).focusRequester(idle).focusable()
            .fillMaxWidth(st.fraction.coerceIn(0f, 1f)).height(4.dp).background(c.position))
        AnimatedVisibility(show, enter = EnterTransition.None,
            exit = if (still) ExitTransition.None else fadeOut(tween(Motion.EXIT))) {
            androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass) {
                RemotePlayer(model, ReadMode.LISTEN, st.title, st.chapter,
                    { when (it) { ReadMode.PAGE -> ctl.close(); ReadMode.FOCUS -> ctl.focus?.invoke(); ReadMode.LISTEN -> Unit } },
                    st.fraction, st.left, st.book, ctl.display,
                    Transport(st.playing, ctl.toggle, ctl.back, ctl.ahead), rateLabel(st.rate), ctl.speed,
                    more = listenMenu(st, ctl), target = ctl.target, onTransportFocus = { transportFocused = it },
                    brief = st.brief, status = if (st.sleep != 0) sleepLabel(st.sleep) else null)
            }
        }
    }
}

@OptIn(kotlin.time.ExperimentalTime::class)
private fun sleepNow(): Long = kotlin.time.Clock.System.now().epochSeconds

/** The sleep timer: off, the end of the chapter, or a number of minutes, as the prototype's sheet. */
@Composable
private fun SleepSheet(chosen: Int, endsAt: Long, chapterLeft: Int, onPick: (Int) -> Unit, onClose: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (tv) runCatching { first.requestFocus() } }
    // A countdown to when the voice stops, for a timer of minutes.
    var now by remember { mutableStateOf(sleepNow()) }
    LaunchedEffect(endsAt) { while (endsAt > 0) { now = sleepNow(); delay(15_000) } }
    val status = when {
        chosen == -1 -> stringResource(Res.string.reader_listen_stops_chapter_end)
        chosen > 0 && endsAt > 0 -> ((endsAt - now + 59) / 60).coerceAtLeast(1).toInt().let {
            pluralStringResource(Res.plurals.reader_listen_stops_in, it, number(it))
        }
        else -> null
    }
    // The Listen screen's Back step closes it (closeOverlay), so the modal adds no layer of its own.
    WpModal(null) {
        WpSheet(stringResource(Res.string.reader_listen_sleep_timer), sheetFrame()) {
            status?.let { WpText(it, if (tv) 20f else 13f, c.text3, Modifier.fillMaxWidth(), maxLines = 1) }
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill1)) {
                val chosenLabel = stringResource(Res.string.reader_listen_chosen)
                listOf(0 to stringResource(Res.string.common_off), -1 to stringResource(Res.string.reader_listen_end_of_chapter),
                    15 to pluralStringResource(Res.plurals.reader_listen_minutes, 15, number(15)),
                    30 to pluralStringResource(Res.plurals.reader_listen_minutes, 30, number(30)),
                    60 to pluralStringResource(Res.plurals.reader_listen_hours, 1, number(1))).forEachIndexed { index, (m, label) ->
                    val on = m == chosen
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().then(if (index == 0) Modifier.focusRequester(first) else Modifier).wpTap(i, { onPick(m) })
                        .background(if (i.focused) c.selected else if (on) c.fill2 else c.fill1).padding(horizontal = 18.dp, vertical = if (tv) 18.dp else 14.dp)
                        .semantics { stateDescription = if (on) chosenLabel else "" },
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        WpText(label, if (tv) 26f else 17f, c.text1, Modifier.weight(1f), maxLines = 1)
                        if (m == -1) WpText(pluralStringResource(Res.plurals.reader_listen_min, chapterLeft, number(chapterLeft)), if (tv) 20f else 13f, c.text3)
                        if (on) WpIconView(WpIcons.check, if (tv) 24f else 18f, c.text1)
                    }
                }
            }
            if (!tv) WpButton(stringResource(Res.string.common_done), onClose, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
        }
    }
}

@Composable
private fun VoiceSheet(speaker: Speaker, chosen: String?, rate: Float, title: String, onVoice: (String?) -> Unit, onRate: (Float) -> Unit, onClose: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val all = remember { speaker.voices }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (tv) runCatching { first.requestFocus() } }
    WpModal(null) {
        WpSheet(stringResource(Res.string.reader_listen_voice), sheetFrame().heightIn(max = if (tv) 900.dp else 640.dp)) {
            val chosenLabel = stringResource(Res.string.reader_listen_chosen)
            WpText(stringResource(Res.string.reader_listen_voices_here), if (tv) 20f else 13f, c.text3)
            LazyColumn(Modifier.weight(1f, fill = false).clip(RoundedCornerShape(18.dp)).background(c.fill1)) {
                val rows = listOf<SpeechVoice?>(null) + all
                itemsIndexed(rows) { index, v ->
                    val on = v?.id == chosen
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().then(if (index == 0) Modifier.focusRequester(first) else Modifier).wpTap(i, {
                        onVoice(v?.id)
                        speaker.speak(tr(Res.string.reader_listen_sample, title), rate, v?.id, deviceOnly = false, onWord = { _, _ -> }, onDone = {})
                    }).background(if (i.focused) c.selected else if (on) c.fill2 else c.fill1).padding(horizontal = 18.dp, vertical = 14.dp)
                        .semantics { stateDescription = if (on) chosenLabel else "" },
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        WpIconView(WpIcons.play, if (tv) 22f else 16f, c.text2)
                        Column(Modifier.weight(1f)) {
                            WpText(v?.name ?: stringResource(Res.string.reader_listen_default_voice), if (tv) 24f else 17f, c.text1, maxLines = 1)
                            WpText(v?.language ?: stringResource(Res.string.reader_listen_default_voice_detail), if (tv) 18f else 13f, c.text3, maxLines = 1)
                        }
                        if (on) WpIconView(WpIcons.check, if (tv) 24f else 18f, c.text1)
                    }
                }
            }
            WpText(stringResource(Res.string.reader_listen_speed), if (tv) 20f else 13f, c.text3)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (r in listenRates) {
                    // One white focus on TV: the chosen pace shows a check there rather than a second white pill.
                    val chosen = r == rate
                    WpButton(rateLabel(r), { onRate(r) }, kind = if (chosen && !tv) ButtonKind.PRIMARY else ButtonKind.SECONDARY, compact = true,
                        icon = if (chosen && tv) WpIcons.check else null)
                }
            }
            WpText(stringResource(Res.string.reader_listen_voices_note), if (tv) 18f else 12f, c.text4)
            WpButton(stringResource(Res.string.common_done), onClose, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
        }
    }
}

/** The width a Listen sheet takes: the phone's full width, the TV's side panel, a centred panel elsewhere. */
@Composable
private fun sheetFrame(): Modifier = when {
    wp.isPhone -> Modifier.fillMaxWidth()
    wp.isTv -> Modifier.width(720.dp).fillMaxHeight()
    else -> Modifier.width(460.dp)
}
