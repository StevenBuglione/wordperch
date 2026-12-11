package wordperch.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.runtime.Composable
import wordperch.ui.kit.wpGlassSource
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap

/** What Listen reads: one chapter's paragraphs, and the paragraph to start at. [key] changes with the chapter. */
internal class ListenChapter(val key: String, val chapter: String?, val paras: List<String>, val start: Int)

internal val listenRates = listOf(0.8f, 1.0f, 1.2f, 1.5f, 1.8f)
private const val WORDS_A_MINUTE = 170.0

private fun rateLabel(r: Float) = (if (r % 1f == 0f) "${r.toInt()}.0" else r.toString()) + "×"
private fun sleepLabel(m: Int) = when (m) { 0 -> "Sleep timer off"; -1 -> "Sleep at the end of the chapter"; else -> "Sleep in $m minutes" }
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
    onAt: (Int) -> Unit, onNext: () -> Boolean, onFocus: (() -> Unit)?, onClose: () -> Unit,
    /** On a TV, what the reader's phone asks: "pause" and "play". */
    remote: kotlinx.coroutines.flow.Flow<String>? = null, onPlaying: (Boolean) -> Unit = {},
) {
    val c = wp.colors
    val speaker = model.platform.speaker
    val store = model.platform.store
    var rate by remember { mutableStateOf(store.get("listen.rate")?.toFloatOrNull()?.takeIf { it in listenRates } ?: 1.0f) }
    var voice by remember { mutableStateOf(store.get("listen.voice")) }
    var playing by remember { mutableStateOf(speaker != null) }
    var sleep by remember { mutableIntStateOf(0) }
    var voices by remember { mutableStateOf(false) }
    var sleeping by remember { mutableStateOf(model.tourSleep.also { model.tourSleep = false }) }
    // When a sleep timer of minutes runs out, in seconds since the epoch, to count down to.
    var sleepEnds by remember { mutableStateOf(0L) }
    var restart by remember { mutableIntStateOf(0) }
    val key = chapter?.key
    var p by remember(key) { mutableIntStateOf(chapter?.start ?: 0) }
    var s by remember(key) { mutableIntStateOf(0) }
    var word by remember(key) { mutableStateOf<IntRange?>(null) }
    var ended by remember { mutableStateOf(false) }

    // The reading itself: a sentence at a time, so back and ahead move by sentences.
    LaunchedEffect(key, playing, rate, voice, restart) {
        val ch = chapter ?: return@LaunchedEffect
        val sp = speaker ?: return@LaunchedEffect
        if (!playing) return@LaunchedEffect
        while (isActive) {
            val para = ch.paras.getOrNull(p)
            if (para == null) {
                word = null
                if (sleep == -1) { playing = false; sleep = 0; return@LaunchedEffect }
                if (!onNext()) { playing = false; ended = true }
                return@LaunchedEffect
            }
            val sentence = sentencesOf(para).getOrNull(s)
            if (sentence == null) { p += 1; s = 0; word = null; if (p < ch.paras.size) onAt(p); continue }
            val (at, text) = sentence
            if (!sp.say(text, rate, voice) { a, b -> word = (at + a) until (at + b) }) {
                if (sp.unavailable) playing = false
                return@LaunchedEffect
            }
            s += 1
        }
    }
    // A sleep timer of minutes pauses the voice when it runs out.
    LaunchedEffect(sleep) {
        if (sleep <= 0) { sleepEnds = 0; return@LaunchedEffect }
        sleepEnds = sleepNow() + sleep * 60L
        delay(sleep * 60_000L)
        playing = false; sleep = 0
    }

    val paras = chapter?.paras.orEmpty()
    val total = remember(key) { paras.sumOf(::wordCount).coerceAtLeast(1) }
    val done = remember(key, p, s) {
        paras.take(p).sumOf(::wordCount) + sentencesOf(paras.getOrElse(p) { "" }).take(s).sumOf { wordCount(it.second) }
    }
    val wpm = WORDS_A_MINUTE * rate
    val state = ListenState(
        title = title, chapter = chapter?.chapter, paras = paras, at = p, word = word.takeIf { model.followVoice }, playing = playing,
        fraction = done.toFloat() / total, elapsed = clock(done / wpm),
        left = ((total - done) / wpm).let { if (it < 1) "Less than a minute left in chapter" else "${it.toInt()} min left in chapter" },
        rate = rate, sleep = sleep, ended = ended,
        voiceName = speaker?.let { sp -> voice?.let { v -> sp.voices.firstOrNull { it.id == v }?.name } } ?: "your device's voice",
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
    val controls = ListenControls(
        toggle = { if (speaker != null && !speaker.unavailable) { if (ended) { ended = false; p = 0; s = 0 }; playing = !playing } },
        back = { if (s > 0) s -= 1 else if (p > 0) { p -= 1; s = 0 }; restart += 1 },
        ahead = { s += 1; restart += 1 },
        speed = { rate = listenRates.getOrElse(listenRates.indexOf(rate) + 1) { listenRates[0] }; store.put("listen.rate", rate.toString()) },
        setRate = { r -> rate = r; store.put("listen.rate", r.toString()) },
        sleep = { sleeping = true },
        voices = { voices = true; playing = false },
        focus = onFocus,
        close = { speaker?.stop(); onClose() },
    )
    Box(Modifier.fillMaxSize().background(c.canvas)) {
        when {
            wp.isTv -> TvListen(state, controls)
            else -> TouchListen(model, bookId, state, controls)
        }
        if (sleeping) {
            val chapterLeft = ((total - done) / wpm).toInt().coerceAtLeast(1)
            SleepSheet(sleep, sleepEnds, chapterLeft, onPick = { sleep = it; sleeping = false }, onClose = { sleeping = false })
        }
        if (voices && speaker != null) {
            VoiceSheet(speaker, voice, rate, title,
                onVoice = { voice = it; if (it == null) store.remove("listen.voice") else store.put("listen.voice", it) },
                onRate = { rate = it; store.put("listen.rate", it.toString()) },
                onClose = { voices = false; speaker.stop(); playing = true })
        }
    }
}

private class ListenState(
    val title: String, val chapter: String?, val paras: List<String>, val at: Int, val word: IntRange?, val playing: Boolean,
    val fraction: Float, val elapsed: String, val left: String, val rate: Float, val sleep: Int, val ended: Boolean,
    val voiceName: String, val canSpeak: Boolean,
)

private class ListenControls(
    val toggle: () -> Unit, val back: () -> Unit, val ahead: () -> Unit, val speed: () -> Unit, val setRate: (Float) -> Unit, val sleep: () -> Unit,
    val voices: () -> Unit, val focus: (() -> Unit)?, val close: () -> Unit,
)

private fun status(st: ListenState) = when {
    !st.canSpeak -> "This device has no text-to-speech voice. Add one in the system's settings."
    st.ended -> "The end of the book"
    else -> "Read by ${st.voiceName}"
}

/** A paragraph as Listen shows it: dim around the one being read, and that one's current word in gold. */
@Composable
private fun ListenText(text: String, current: Boolean, word: IntRange?, size: Float, lineHeight: Float, modifier: Modifier = Modifier) {
    val c = wp.colors
    val styled = buildAnnotatedString {
        append(text)
        if (current && word != null) {
            val a = word.first.coerceIn(0, text.length); val b = (word.last + 1).coerceIn(0, text.length)
            if (b > a) addStyle(SpanStyle(color = c.position, textDecoration = TextDecoration.Underline), a, b)
        }
    }
    BasicText(styled, modifier, style = TextStyle(color = if (current) c.reading else c.text4, fontSize = size.sp,
        fontFamily = wp.book, lineHeight = lineHeight.em))
}

@Composable
private fun TouchListen(model: AppModel, bookId: String?, st: ListenState, ctl: ListenControls) {
    val c = wp.colors
    val phone = wp.isPhone
    val list = rememberLazyListState()
    LaunchedEffect(st.at, st.paras.size) { if (st.paras.isNotEmpty()) list.animateScrollToItem((st.at - 1).coerceAtLeast(0)) }
    val glass = wordperch.ui.kit.rememberWpGlass()
    Box(Modifier.fillMaxSize()) {
        // The chapter, large like synced lyrics: the paragraph being read bright with its word in gold, the rest dim.
        Box(Modifier.fillMaxSize().wpGlassSource(glass).background(c.canvas), contentAlignment = Alignment.TopCenter) {
            LazyColumn(Modifier.widthIn(max = if (phone) 620.dp else 760.dp).fillMaxSize(), state = list,
                contentPadding = PaddingValues(start = if (phone) 28.dp else 48.dp, end = if (phone) 28.dp else 48.dp, top = 90.dp, bottom = 300.dp),
                verticalArrangement = Arrangement.spacedBy(26.dp)) {
                itemsIndexed(st.paras) { i, para ->
                    ListenText(para, i == st.at, st.word, if (phone) 24f else 28f, 1.5f, Modifier.fillMaxWidth())
                }
            }
        }
        androidx.compose.runtime.CompositionLocalProvider(wordperch.ui.kit.LocalGlass provides glass) {
            ReaderControlLayer(ReadMode.LISTEN, st.title, st.chapter, onBack = ctl.close,
                onMode = { m -> when (m) { ReadMode.FOCUS -> ctl.focus?.invoke(); ReadMode.PAGE -> ctl.close(); ReadMode.LISTEN -> Unit } },
                fraction = st.fraction, ticks = emptyList(), leftLabel = st.elapsed, rightLabel = if (st.sleep != 0) sleepLabel(st.sleep) else st.left,
                onScrub = null,
                settings = listOf(
                    MenuRow("Voice", st.voiceName, onClick = ctl.voices),
                    MenuRow("Speed", rateLabel(st.rate), choices = { listenRates.map { r -> MenuChoice(rateLabel(r), r == st.rate) { ctl.setRate(r) } } }),
                    MenuRow("Sleep timer", if (st.sleep == 0) "Off" else sleepLabel(st.sleep), onClick = ctl.sleep),
                ),
                transport = Transport(st.playing, ctl.toggle, ctl.back, ctl.ahead),
                speed = rateLabel(st.rate), onSpeed = ctl.speed,
                note = status(st).takeIf { !st.canSpeak || st.ended })
        }
    }
}

@Composable
private fun PhoneBar(st: ListenState, ctl: ListenControls) {
    val c = wp.colors
    Column(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 14.dp, bottom = 28.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(status(st), 13f, c.text3, maxLines = 2)
        Track(st.fraction)
        Row(Modifier.fillMaxWidth()) {
            WpText(st.elapsed, 12f, c.text4); Spacer(Modifier.weight(1f)); WpText(st.left, 12f, c.text4, maxLines = 1)
        }
        Row(Modifier.fillMaxWidth().padding(top = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
            SpeedText(st.rate, ctl.speed)
            RoundIcon(WpIcons.rotateCcw, "Back a sentence", 52, onClick = ctl.back)
            PlayButton(st.playing, 76, ctl.toggle)
            RoundIcon(WpIcons.rotateCw, "Ahead a sentence", 52, onClick = ctl.ahead)
            RoundIcon(WpIcons.moon, sleepLabel(st.sleep), 44, on = st.sleep != 0, onClick = ctl.sleep)
        }
        if (st.sleep != 0) WpText(sleepLabel(st.sleep), 12f, c.text3, Modifier.align(Alignment.End))
    }
}

@Composable
private fun TabletBar(model: AppModel, bookId: String?, st: ListenState, ctl: ListenControls) {
    val c = wp.colors
    Box(Modifier.fillMaxWidth().padding(start = 40.dp, end = 40.dp, bottom = 28.dp), contentAlignment = Alignment.Center) {
        Row(Modifier.widthIn(max = 1000.dp).fillMaxWidth().clip(RoundedCornerShape(24.dp)).background(c.raised)
            .border(1.dp, c.hairline, RoundedCornerShape(24.dp)).padding(horizontal = 20.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
            if (bookId != null) WpCover(st.title, dimensions = DpSize(48.dp, 72.dp), radius = 4.dp) { CoverArt(model, bookId) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpText(status(st), 15f, c.text1, weight = FontWeight.Medium, maxLines = 1)
                Track(st.fraction)
                Row(Modifier.fillMaxWidth()) {
                    WpText(st.elapsed, 12f, c.text4); Spacer(Modifier.weight(1f))
                    WpText(if (st.sleep != 0) sleepLabel(st.sleep) else st.left, 12f, c.text4, maxLines = 1)
                }
            }
            SpeedText(st.rate, ctl.speed)
            RoundIcon(WpIcons.rotateCcw, "Back a sentence", 44, onClick = ctl.back)
            PlayButton(st.playing, 60, ctl.toggle)
            RoundIcon(WpIcons.rotateCw, "Ahead a sentence", 44, onClick = ctl.ahead)
            RoundIcon(WpIcons.moon, sleepLabel(st.sleep), 40, on = st.sleep != 0, onClick = ctl.sleep)
        }
    }
}

/** TV: the sentence being read, large, the words already read bright and the current one gold; pills below. */
@Composable
private fun TvListen(st: ListenState, ctl: ListenControls) {
    val c = wp.colors
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    val para = st.paras.getOrNull(st.at).orEmpty()
    // The sentence holding the current word, shown whole.
    val sentence = remember(para, st.word?.first) {
        val all = sentencesOf(para)
        all.lastOrNull { it.first <= (st.word?.first ?: 0) } ?: all.firstOrNull() ?: (0 to para)
    }
    Box(Modifier.fillMaxSize().padding(horizontal = 90.dp, vertical = 52.dp)) {
        WpText(listOfNotNull(st.title, st.chapter).joinToString(", "), 24f, c.text3, Modifier.align(Alignment.TopStart), maxLines = 1)
        Row(Modifier.align(Alignment.TopEnd).clip(RoundedCornerShape(50)).background(c.fill2).padding(horizontal = 20.dp, vertical = 10.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.audioLines, 20f, c.text1)
            WpText(status(st), 22f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
        }
        Box(Modifier.align(Alignment.CenterStart).padding(start = 170.dp, bottom = 120.dp).widthIn(max = 1100.dp)) {
            if (!st.canSpeak) WpText("This TV has no voice to read aloud with.", 40f, c.text3, book = true)
            else {
                val (at, text) = sentence
                val styled = buildAnnotatedString {
                    append(text)
                    val w = st.word?.let { (it.first - at)..(it.last - at) }
                    val read = (w?.first ?: 0).coerceIn(0, text.length)
                    addStyle(SpanStyle(color = c.reading), 0, read)
                    if (w != null) {
                        val b = (w.last + 1).coerceIn(read, text.length)
                        addStyle(SpanStyle(color = c.position), read, b)
                        addStyle(SpanStyle(color = c.text4), b, text.length)
                    } else addStyle(SpanStyle(color = c.reading), 0, text.length)
                }
                BasicText(styled, style = TextStyle(fontSize = 64.sp, fontFamily = wp.book, lineHeight = 1.4.em), maxLines = 6)
            }
        }
        Column(Modifier.align(Alignment.BottomStart).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            Track(st.fraction)
            Row(Modifier.fillMaxWidth()) {
                WpText(st.elapsed, 24f, c.text3); Spacer(Modifier.weight(1f))
                WpText(if (st.sleep != 0) sleepLabel(st.sleep) else st.left, 24f, c.text3, maxLines = 1)
            }
            Row(Modifier.padding(top = 16.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                WpButton(if (st.playing) "Pause" else "Play", ctl.toggle, Modifier.focusRequester(first), kind = ButtonKind.SECONDARY,
                    icon = if (st.playing) WpIcons.pause else WpIcons.play)
                WpButton("Back", ctl.back, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw)
                WpButton("Speed ${rateLabel(st.rate)}", ctl.speed, kind = ButtonKind.SECONDARY, icon = WpIcons.skipForward)
                WpButton("Voice", ctl.voices, kind = ButtonKind.SECONDARY, icon = WpIcons.audioLines)
                WpButton(if (st.sleep == 0) "Sleep timer" else sleepLabel(st.sleep), ctl.sleep, kind = ButtonKind.SECONDARY, icon = WpIcons.moon)
                ctl.focus?.let { WpButton("One word at a time", it, kind = ButtonKind.SECONDARY, icon = WpIcons.scanText) }
            }
        }
    }
}

/** The device's voices, and the pace, with a sample read in each voice as it is picked. */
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
        chosen == -1 -> "Stops at the end of the chapter"
        chosen > 0 && endsAt > 0 -> "Stops in ${((endsAt - now + 59) / 60).coerceAtLeast(1)} min"
        else -> null
    }
    Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.88f)).wpTap(rememberInteraction(), onClose.takeUnless { tv }),
        contentAlignment = if (wp.isPhone) Alignment.BottomCenter else Alignment.Center) {
        Column(Modifier.widthIn(max = if (tv) 760.dp else 520.dp).fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(c.raised)
            .border(1.dp, c.hairline, RoundedCornerShape(28.dp)).pointerInput(Unit) { detectTapGestures { } }.padding(24.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                WpText("Sleep timer", if (tv) 40f else 22f, c.text1, weight = FontWeight.SemiBold)
                Spacer(Modifier.weight(1f))
                status?.let { WpText(it, if (tv) 20f else 13f, c.text3, maxLines = 1) }
            }
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill1)) {
                listOf(0 to "Off", -1 to "End of chapter", 15 to "15 minutes", 30 to "30 minutes", 60 to "1 hour").forEachIndexed { index, (m, label) ->
                    val on = m == chosen
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().then(if (index == 0) Modifier.focusRequester(first) else Modifier).wpTap(i, { onPick(m) })
                        .background(if (i.focused) c.selected else if (on) c.fill2 else c.fill1).padding(horizontal = 18.dp, vertical = if (tv) 18.dp else 14.dp)
                        .semantics { stateDescription = if (on) "Chosen" else "" },
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        WpText(label, if (tv) 26f else 17f, c.text1, Modifier.weight(1f), maxLines = 1)
                        if (m == -1) WpText("$chapterLeft min", if (tv) 20f else 13f, c.text3)
                        if (on) WpIconView(WpIcons.check, if (tv) 24f else 18f, c.text1)
                    }
                }
            }
            if (!tv) WpButton("Done", onClose, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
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
    Box(Modifier.fillMaxSize().background(c.canvas.copy(alpha = 0.88f)).wpTap(rememberInteraction(), onClose.takeUnless { tv }), contentAlignment = if (wp.isPhone) Alignment.BottomCenter else Alignment.Center) {
        Column(Modifier.widthIn(max = if (tv) 760.dp else 520.dp).fillMaxWidth().clip(RoundedCornerShape(28.dp)).background(c.raised).border(1.dp, c.hairline, RoundedCornerShape(28.dp))
            .pointerInput(Unit) { detectTapGestures { } }.padding(24.dp).heightIn(max = if (tv) 900.dp else 640.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                WpText("Voice", if (tv) 40f else 28f, c.text1, weight = FontWeight.SemiBold, book = true)
                Spacer(Modifier.weight(1f))
                WpButton("Done", onClose, Modifier.focusRequester(first), kind = ButtonKind.PRIMARY, compact = true)
            }
            WpText("Voices on this device", if (tv) 20f else 13f, c.text3)
            LazyColumn(Modifier.weight(1f, fill = false).clip(RoundedCornerShape(18.dp)).background(c.fill1)) {
                val rows = listOf<SpeechVoice?>(null) + all
                itemsIndexed(rows) { _, v ->
                    val on = v?.id == chosen
                    val i = rememberInteraction()
                    Row(Modifier.fillMaxWidth().wpTap(i, {
                        onVoice(v?.id)
                        speaker.speak("This is how I'll read $title.", rate, v?.id, { _, _ -> }, {})
                    }).background(if (i.focused) c.selected else if (on) c.fill2 else c.fill1).padding(horizontal = 18.dp, vertical = 14.dp)
                        .semantics { stateDescription = if (on) "Chosen" else "" },
                        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        WpIconView(WpIcons.play, if (tv) 22f else 16f, c.text2)
                        Column(Modifier.weight(1f)) {
                            WpText(v?.name ?: "The device's default", if (tv) 24f else 17f, c.text1, maxLines = 1)
                            WpText(v?.language ?: "Whatever voice the system is set to", if (tv) 18f else 13f, c.text3, maxLines = 1)
                        }
                        if (on) WpIconView(WpIcons.check, if (tv) 24f else 18f, c.text1)
                    }
                }
            }
            WpText("Speed", if (tv) 20f else 13f, c.text3)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for (r in listenRates) {
                    // One white focus on TV: the chosen pace shows a check there rather than a second white pill.
                    val chosen = r == rate
                    WpButton(rateLabel(r), { onRate(r) }, kind = if (chosen && !tv) ButtonKind.PRIMARY else ButtonKind.SECONDARY, compact = true,
                        icon = if (chosen && tv) WpIcons.check else null)
                }
            }
            WpText("Voices come from this device. Voices on your server and audiobook narrators are not available yet.", if (tv) 18f else 12f, c.text4)
        }
    }
}

@Composable
private fun Track(fraction: Float) {
    val c = wp.colors
    Box(Modifier.fillMaxWidth().height(if (wp.isTv) 5.dp else 4.dp).clip(RoundedCornerShape(3.dp)).background(c.fill2)
        .semantics { contentDescription = "Place in chapter"; stateDescription = "${(fraction * 100).toInt()} percent" }) {
        Box(Modifier.fillMaxWidth(fraction.coerceIn(0f, 1f)).height(if (wp.isTv) 5.dp else 4.dp).clip(RoundedCornerShape(3.dp)).background(c.position))
    }
}

@Composable
private fun SpeedText(rate: Float, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.semantics { contentDescription = "Speed ${rateLabel(rate)}" }.clip(RoundedCornerShape(12.dp)).wpTap(i, onClick)
        .padding(horizontal = 8.dp, vertical = 10.dp)) {
        WpText(rateLabel(rate), 16f, c.text1, weight = FontWeight.SemiBold)
    }
}

@Composable
private fun PlayButton(playing: Boolean, size: Int, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).clip(CircleShape).background(c.text1).semantics { contentDescription = if (playing) "Pause" else "Play" }
        .wpTap(i, onClick), contentAlignment = Alignment.Center) {
        WpIconView(if (playing) WpIcons.pause else WpIcons.play, size * 0.38f, c.canvas)
    }
}

@Composable
private fun RoundIcon(icon: WpIcon, label: String, size: Int, on: Boolean = false, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(size.dp).clip(CircleShape).background(if (on) c.fill2 else androidx.compose.ui.graphics.Color.Transparent)
        .semantics { contentDescription = label }.wpTap(i, onClick), contentAlignment = Alignment.Center) {
        WpIconView(icon, size * 0.5f, c.text1)
    }
}

