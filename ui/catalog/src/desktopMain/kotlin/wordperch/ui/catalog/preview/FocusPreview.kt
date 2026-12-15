package wordperch.ui.catalog.preview

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import kotlin.math.roundToInt
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode
import wordperch.ui.tokens.Tokens

internal val readingSpeeds = listOf(250, 300, 350, 400, 500, 600)

// Keep one word index across the three modes. The annotated selection remains the first sentence.
internal val Journey.readerText get() = sampleText + if (book == 0 && chapter == 7)
    " The ferry bell sounded twice. She folded the paper along its old crease and pressed it into his hand." +
    " Across the water a line of lamps appeared, one by one. Jory took the map and turned it toward the light." +
    " There, under the curve of the river, was a mark neither of them had seen before." else ""

private fun Journey.transport(last: Int) {
    adjustingSpeed = false
    if (!playing && beat >= last) beat = 0
    playing = !playing
}

private fun Journey.step(words: List<String>, direction: Int) {
    playing = false
    val starts = words.indices.filter { it == 0 || words[it - 1].last() in ".!?" }
    beat = if (direction < 0) starts.lastOrNull { it < beat } ?: 0
        else starts.firstOrNull { it > beat } ?: words.lastIndex
}

@Composable
internal fun ReaderHeader(c: Conversation) {
    val j = c.journey
    val tv = wp.isTv
    val side = if (tv) 66 else 44
    Row(Modifier.fillMaxWidth().height(if (tv) 90.dp else if (view.short) 54.dp else 68.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.SpaceBetween) {
        Button(if (j.current == FOCUS) WpIcons.x else WpIcons.chevronLeft, "Back", size = side, glyph = side / 2) { c.back() }
        if (j.current != FOCUS) Row(Modifier.weight(1f, fill = false).padding(horizontal = 4.dp)
            .heightIn(min = if (tv) 84.dp else 44.dp).action("Chapters") { c.visit(QUEUE) }
            .padding(horizontal = 10.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 9.dp)) {
            Column(Modifier.weight(1f, fill = false)) {
                if (view.h <= 640 && j.current in listOf(LISTEN, PLAYER))
                    ThreadTitle(j.title, if (tv) 26 else 15, FontWeight.SemiBold)
                ThreadTitle(if (j.book == 0) "Ch. " + j.chapter + "  ·  " + chapters[j.chapter - 1] else j.title,
                    if (tv) 23 else 14, color = wp.colors.text2)
            }
            WpIconView(WpIcons.chevronDown, if (tv) 22f else 16f, dim)
        }
        Button(if (j.enabled("Bookmark")) WpIcons.check else WpIcons.bookmark,
            "Bookmark", size = side, glyph = side / 2) { j.toggle("Bookmark") }
    }
}

private val Place.mode get() = if (this == ALONG || this == PLAYER) LISTEN else this

/** The same four targets, in the same positions, even when playback controls change. */
@Composable
internal fun ReaderDock(c: Conversation, p: Place) {
    val j = c.journey
    val tv = wp.isTv
    val side = if (tv) 66 else 44
    val tight = view.w <= 402
    val label = if (tv) 25f else 16f
    Row(Modifier.padding(bottom = if (view.short) 2.dp else if (tv) 20.dp else 10.dp)
        .glass().padding(horizontal = if (tv) 20.dp else if (tight) 6.dp else 12.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 24.dp else if (tight) 5.dp else 14.dp)) {
        Row(Modifier.width(if (tv) 167.dp else 95.dp).height(side.dp)
            .action("Reading mode", initial = p == PAGE && !j.selecting && !j.choosingMode) {
                j.pauseReader()
                j.selecting = false
                j.choosingMode = true
            }.background(ink.copy(.09f), pill), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally)) {
            WpText(p.mode.label, label, ink, weight = FontWeight.SemiBold)
            WpIconView(WpIcons.chevronDown, if (tv) 21f else 15f, wp.colors.text2)
        }
        Row(Modifier.height(side.dp).action("X-Ray") { c.visit(XRAY) }
            .padding(horizontal = if (tight) 6.dp else 10.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(7.dp)) {
            WpIconView(WpIcons.sparkles, if (tv) 26f else 18f, gold)
            WpText("X-Ray", label, ink, weight = FontWeight.Medium)
        }
        Spacer(Modifier.width(1.dp).height(if (tv) 29.dp else 18.dp).background(hairline))
        Button(WpIcons.type, "Display", flat = true, size = side, glyph = side / 2) { c.visit(DISPLAY) }
        Button(WpIcons.messageCircle, if (c.canResumeBookChat) "Resume chat" else "Chat",
            flat = true, size = side, glyph = side / 2) { c.askFromPage() }
    }
}

@Composable
internal fun ModeMenu(c: Conversation, p: Place) {
    val j = c.journey
    val tv = wp.isTv
    val corners = RoundedCornerShape(if (tv) 36.dp else 26.dp)
    Box(Modifier.fillMaxSize().background(Color.Black.copy(.38f)), Alignment.BottomCenter) {
        Spacer(Modifier.fillMaxSize().clickable(interactionSource = null, indication = null) { j.choosingMode = false })
        Column(Modifier.then(view.safe).padding(horizontal = 16.dp).padding(
            bottom = if (tv) 110.dp else if (view.short) 66.dp else 76.dp)
            .widthIn(max = if (tv) 570.dp else 332.dp).fillMaxWidth()
            .pullToDismiss { j.choosingMode = false }.glass(corners)
            .verticalScroll(rememberScrollState()).padding(8.dp)) {
            for (mode in listOf(PAGE, FOCUS, LISTEN)) {
                val chosen = mode == p.mode
                val (icon, detail) = when (mode) {
                    PAGE -> WpIcons.bookOpen to "Read at your own pace"
                    FOCUS -> WpIcons.wholeWord to "One word at a time"
                    else -> WpIcons.headphones to "Hear the narration"
                }
                Row(Modifier.fillMaxWidth().height(if (tv) 100.dp else 66.dp).semantics { selected = chosen }
                    .action(mode.label, shape, initial = chosen) {
                        j.choosingMode = false
                        if (!chosen) c.visit(mode)
                    }.background(if (chosen) ink.copy(.08f) else Color.Transparent, shape)
                    .padding(horizontal = if (tv) 24.dp else 14.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                    WpIconView(icon, if (tv) 32f else 22f, if (chosen) gold else ink)
                    Column(Modifier.weight(1f)) {
                        WpText(mode.label, if (tv) 28f else 17f, ink, weight = FontWeight.Medium)
                        WpText(detail, if (tv) 21f else 14f, wp.colors.text2)
                    }
                    if (chosen) WpIconView(WpIcons.check, if (tv) 30f else 20f, gold)
                }
            }
        }
    }
}

/** Tap or drag the full hit area. TV and keyboard controls can step a focused track. */
@Composable
private fun Track(label: String, value: Int, range: IntRange, color: Color, change: (Int) -> Unit) {
    val tv = wp.isTv
    val tint = ink
    val progress = (value - range.first).toFloat() / (range.last - range.first).coerceAtLeast(1)
    val latest by rememberUpdatedState(change)
    val thumb = if (tv) 10.dp else 6.dp
    var focused by remember { mutableStateOf(false) }
    Canvas(Modifier.fillMaxWidth().height(if (tv) 58.dp else 44.dp)
        .onFocusChanged { focused = it.isFocused }
        .then(if (focused) Modifier.border(2.dp, color, pill) else Modifier)
        .semantics {
            contentDescription = label
            progressBarRangeInfo = ProgressBarRangeInfo(value.toFloat(), range.first.toFloat()..range.last.toFloat())
            setProgress { latest(it.roundToInt().coerceIn(range)); true }
        }.onPreviewKeyEvent {
            if (it.type != KeyEventType.KeyDown || it.key !in listOf(Key.DirectionLeft, Key.DirectionRight)) false
            else { latest((value + if (it.key == Key.DirectionRight) 1 else -1).coerceIn(range)); true }
        }.focusable().pointerInput(range) {
            awaitEachGesture {
                val down = awaitFirstDown()
                fun update(x: Float) {
                    val t = ((x - thumb.toPx()) / (size.width - 2 * thumb.toPx()).coerceAtLeast(1f)).coerceIn(0f, 1f)
                    latest(range.first + ((range.last - range.first) * t).roundToInt())
                }
                down.consume()
                update(down.position.x)
                drag(down.id) { it.consume(); update(it.position.x) }
            }
        }) {
        val start = Offset(thumb.toPx(), center.y)
        val end = Offset(size.width - thumb.toPx(), center.y)
        val point = Offset(start.x + (end.x - start.x) * progress, center.y)
        val stroke = (if (tv) 6.dp else 4.dp).toPx()
        drawLine(tint.copy(.18f), start, end, stroke, StrokeCap.Round)
        drawLine(color, start, point, stroke, StrokeCap.Round)
        drawCircle(color, thumb.toPx(), point)
    }
}

@Composable
internal fun WordScrubber(j: Journey, total: Int, accent: Color) {
    val last = (total - 1).coerceAtLeast(0)
    val index = j.beat.coerceIn(0, last)
    val tv = wp.isTv
    Column(Modifier.widthIn(max = if (tv) 1000.dp else 660.dp).fillMaxWidth()) {
        Track("Reading position", index, 0..last, accent) { j.playing = false; j.beat = it }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            val size = if (tv) 22f else 13f
            WpText("Word " + (index + 1) + " of " + total, size, wp.colors.text2)
            val right = if (index == last) "End of sample" else "Chapter " + j.chapter
            WpText(right, size, wp.colors.text2)
        }
    }
}

@Composable
private fun WpmControl(j: Journey) {
    val tv = wp.isTv
    val size = if (tv) 64 else 44
    fun pace(delta: Int) { j.wordsPerMinute = (j.wordsPerMinute + delta).coerceIn(150, 900) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Button(WpIcons.minus, "Slower", flat = true, size = size, glyph = size / 2) { pace(-25) }
        Row(Modifier.height(size.dp).action("Reading speed") { j.adjustingSpeed = true }
            .padding(horizontal = if (tv) 16.dp else if (view.w <= 380) 2.dp else 8.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (view.w <= 380) 4.dp else 7.dp)) {
            WpText(j.wordsPerMinute.toString(), if (tv) 29f else 18f, ink, weight = FontWeight.SemiBold)
            WpText("WPM", if (tv) 20f else 12f, gold, weight = FontWeight.Medium)
            WpIconView(WpIcons.chevronDown, if (tv) 18f else 13f, dim)
        }
        Button(WpIcons.plus, "Faster", flat = true, size = size, glyph = size / 2) { pace(25) }
    }
}

@Composable
private fun SpeedSheet(j: Journey) {
    val tv = wp.isTv
    val short = view.short
    val rounded = RoundedCornerShape(if (tv) 40.dp else 28.dp)
    Box(Modifier.fillMaxSize().background(Color.Black.copy(.48f)),
        if (tv || short || view.split) Alignment.Center else Alignment.BottomCenter) {
        Spacer(Modifier.fillMaxSize().clickable(interactionSource = null, indication = null) { j.adjustingSpeed = false })
        Column(Modifier.then(view.safe).padding(12.dp).widthIn(max = if (tv) 780.dp else 480.dp).fillMaxWidth()
            .pullToDismiss { j.adjustingSpeed = false }.glass(rounded)
            .pointerInput(Unit) { detectTapGestures {} }
            .verticalScroll(rememberScrollState()).padding(if (tv) 36.dp else 18.dp)) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText("Reading speed", if (tv) 34f else 21f, ink, Modifier.weight(1f), FontWeight.SemiBold)
                Button(WpIcons.check, "Done", solid = true, size = if (tv) 58 else 44, initial = true) { j.adjustingSpeed = false }
            }
            WpText(j.wordsPerMinute.toString() + " WPM", if (tv) 45f else 27f, gold, book = true)
            Track("Adjust words per minute", j.wordsPerMinute / 25, 6..36, gold) { j.wordsPerMinute = it * 25 }
            readingSpeeds.chunked(3).forEach { choices ->
                Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    choices.forEach { speed ->
                        val chosen = j.wordsPerMinute == speed
                        Box(Modifier.weight(1f).height(if (tv) 65.dp else 46.dp).action("$speed WPM") {
                            j.wordsPerMinute = speed
                            j.adjustingSpeed = false
                        }.background(if (chosen) ink else tile, pill), Alignment.Center) {
                            WpText(speed.toString(), if (tv) 26f else 17f, if (chosen) canvas else ink)
                        }
                    }
                }
            }
        }
    }
}

/** Keep the fixation letter on one vertical axis even when adjacent words have different widths. */
@Composable
private fun FocusWord(word: String, accent: Color, foreground: Color, larger: Int) {
    val tv = wp.isTv
    val short = view.short
    val density = LocalDensity.current
    val measure = rememberTextMeasurer()
    val index = when (word.length) { 0, 1 -> 0; in 2..5 -> 1; in 6..9 -> 2; in 10..13 -> 3; else -> 4 }
    val point = if (wp.isPhone && !short) .39f else .5f
    val family = wp.book
    val base = when { tv -> 108; short -> 46; view.split -> 76; else -> 52 } + larger * 5
    val type = TextStyle(fontSize = base.sp, fontFamily = family, fontWeight = FontWeight.Medium)
    BoxWithConstraints(Modifier.widthIn(max = if (tv) 1300.dp else 780.dp).fillMaxWidth()
        .heightIn(max = (base * 1.94f).dp).fillMaxHeight()) {
        val width = constraints.maxWidth.toFloat()
        val axis = width * point
        val initial = measure.measure(word, type, softWrap = false)
        val mid = initial.getBoundingBox(index).center.x
        val fit = minOf(1f, (axis - 3) / mid.coerceAtLeast(1f), (width - axis - 3) / (initial.size.width - mid).coerceAtLeast(1f))
        val size = base * fit.coerceIn(.1f, 1f)
        val actual = measure.measure(word, type.copy(fontSize = size.sp), softWrap = false)
        val shift = axis - actual.getBoundingBox(index).center.x
        WpText(word, size, foreground, Modifier.align(Alignment.CenterStart).offset(x = with(density) { shift.toDp() }),
            book = true, weight = FontWeight.Medium, lineHeight = 1.1f, maxLines = 1,
            spans = listOf(index..index to SpanStyle(color = accent)))
    }
}

internal val solidPlay = WpIcon("Start playback", listOf(
    "M5.5 4.65C5.5 2.9 7.26 2.1 8.74 2.97L21 10.35Q23.45 12 21 13.65L8.74 21.03C7.26 21.9 5.5 21.1 5.5 19.35Z"
), filled = true)

/** Like a video player, put the chapter and pace just above the full-width timeline. */
@Composable
private fun PaceAndPosition(c: Conversation, index: Int, count: Int, line: Color) {
    val j = c.journey
    val tv = wp.isTv
    val last = count - 1
    val seconds = ((last - index) * 60 + j.wordsPerMinute - 1) / j.wordsPerMinute
    val size = if (tv) 23f else 13f
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).heightIn(min = if (tv) 70.dp else 44.dp)
            .action("Chapters", shape) { c.visit(QUEUE) }.padding(horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f, fill = false)) {
                if (!view.short) ThreadTitle(j.title, if (tv) 23 else 13, color = wp.colors.text2)
                val label = if (j.book == 0) chapters[j.chapter - 1] else "Chapter " + j.chapter
                ThreadTitle(label, when { tv -> 39; view.split -> 25; else -> 17 }, FontWeight.SemiBold)
            }
            WpIconView(WpIcons.chevronDown, size, dim, Modifier.padding(start = 6.dp))
        }
        WpmControl(j)
    }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 9.dp),
        verticalAlignment = Alignment.CenterVertically) {
        WpText("${(chapterProgress(index, count) * 100).roundToInt()}%", size, wp.colors.text2)
        Box(Modifier.weight(1f)) { Track("Reading position", index, 0..last, line) { j.beat = it } }
        WpText(if (seconds == 0) "End" else "${seconds}s left", size, wp.colors.text2)
    }
}

@Composable
private fun Transport(j: Journey, words: List<String>) {
    val tv = wp.isTv
    val primary = when { tv -> 110; view.short -> 54; view.split -> 84; else -> 70 }
    val side = when { tv -> 78; view.short -> 44; view.split -> 58; else -> 48 }
    Row(horizontalArrangement = Arrangement.spacedBy(when { tv -> 42.dp; view.split -> 30.dp; else -> 19.dp }),
        verticalAlignment = Alignment.CenterVertically) {
        Button(WpIcons.rotateCcw, "Previous sentence", size = side, glyph = side / 2) { j.step(words, -1) }
        Button(solidPlay, "Play", size = primary, glyph = primary * 48 / 100,
            initial = !j.adjustingSpeed && !j.choosingMode) { j.transport(words.lastIndex) }
        Button(WpIcons.rotateCw, "Next sentence", size = side, glyph = side / 2) { j.step(words, 1) }
    }
}

private fun chapterProgress(index: Int, count: Int) = if (count < 2) 1f else index.toFloat() / (count - 1)

/** A playing chapter has a position, but no draggable thumb or visible control targets. */
@Composable
private fun ChapterLine(index: Int, count: Int, line: Color) {
    val fraction = chapterProgress(index, count)
    val tv = wp.isTv
    Canvas(Modifier.widthIn(max = if (tv) 1000.dp else 660.dp).fillMaxWidth()
        .height(if (tv) 4.dp else 2.dp).semantics {
            contentDescription = "Chapter progress"
            progressBarRangeInfo = ProgressBarRangeInfo(fraction, 0f..1f)
        }) {
        val end = Offset(size.width, center.y)
        val start = Offset(0f, center.y)
        drawLine(Color.White.copy(.19f), start, end, size.height, StrokeCap.Round)
        drawLine(line, start, Offset(size.width * fraction, center.y), size.height, StrokeCap.Round)
    }
}

@Composable
internal fun FocusReader(c: Conversation, words: List<String>, index: Int, pivot: Color, chatting: Boolean) {
    val j = c.journey
    val tv = wp.isTv
    val short = view.short
    val playing = j.playing && !chatting
    val chrome by animateFloatAsState(if (playing) 0f else 1f, tween(if (wp.reduceMotion) 0 else 155))
    val darkStage = chrome < .5f
    val highlight = if (darkStage) Color(Tokens.colors(Mode.DARK).position) else gold
    val line = if (j.pick("line") == 0) highlight else hues[j.pick("line") - 1]
    val accent = if (j.pick("pivot") == 0) highlight else pivot
    val inset = if (wp.isPhone) 16.dp else gutter
    val gap = when { short -> 3.dp; view.h <= 640 -> 8.dp; tv -> 28.dp; else -> 16.dp }
    // A keyboard needs a continuous target even after the invisible Pause action leaves.
    // TV instead returns to the visible transport for directional navigation.
    val stage = remember { FocusRequester() }
    val stageKeys = !chatting && !j.choosingMode && !j.adjustingSpeed && (playing || !tv)
    LaunchedEffect(playing, stageKeys) { if (stageKeys) stage.requestFocus() }

    Box(Modifier.fillMaxSize()
        .then(if (j.adjustingSpeed) Modifier.clearAndSetSemantics { } else Modifier)
        .onPreviewKeyEvent {
            if (it.type != KeyEventType.KeyDown || j.adjustingSpeed || j.choosingMode || chatting) false
            else when (it.key) {
                Key.Spacebar, Key.MediaPlayPause -> { j.transport(words.lastIndex); true }
                Key.DirectionCenter, Key.Enter, Key.NumPadEnter -> if (playing) { j.playing = false; true } else false
                Key.DirectionLeft, Key.DirectionRight -> if (tv && !playing) false else {
                    j.step(words, if (it.key == Key.DirectionLeft) -1 else 1)
                    true
                }
                Key.DirectionUp, Key.DirectionDown -> if (tv && !playing) false else {
                    j.wordsPerMinute = (j.wordsPerMinute + if (it.key == Key.DirectionUp) 25 else -25).coerceIn(150,900)
                    true
                }
                else -> false
            }
        }) {
        // This layer stays mounted so a scrub that pauses playback can finish the same gesture.
        Box(Modifier.fillMaxSize().background(Color.Black.copy(1f - chrome))
            .then(if (stageKeys) Modifier.focusRequester(stage).focusable() else Modifier)
            .then(if (playing) Modifier.semantics {
                contentDescription = "Pause"
                role = Role.Button
                onClick { j.playing = false; true }
            } else Modifier)
            .pointerInput(j, words) {
                detectTapGestures { j.transport(words.lastIndex) }
            }.pointerInput(j, words) {
                var origin = 0
                var delta = 0f
                detectVerticalDragGestures(onDragStart = { origin = j.wordsPerMinute; delta = 0f }) { change, dy ->
                    change.consume()
                    delta -= dy
                    j.wordsPerMinute = (origin + (delta / 28.dp.toPx()).roundToInt() * 25).coerceIn(150, 900)
                }
            }.pointerInput(j, words) {
                var start = 0
                var distance = 0f
                detectHorizontalDragGestures(onDragStart = { start = j.beat; distance = 0f }) { change, dx ->
                    change.consume()
                    distance -= dx
                    j.playing = false
                    j.beat = (start + (distance / 25.dp.toPx()).roundToInt()).coerceIn(words.indices)
                }
            }) {
            // Like the shipping reader, the gaze point stays fixed when the controls disappear.
            val center = when { short -> .26f; view.h <= 640 -> .31f; else -> .345f }
            Box(Modifier.fillMaxWidth().fillMaxHeight(center * 2).padding(horizontal = inset + view.side.dp),
                Alignment.Center) {
                FocusWord(words[index], accent, if (darkStage) Color.White else ink, j.pick("font"))
            }
        }
        if (playing) {
            Box(Modifier.fillMaxSize().then(view.safe).padding(horizontal = inset, vertical = gap + 8.dp),
                Alignment.BottomCenter) { ChapterLine(index, words.size, line) }
        }
        if (!chatting && !playing) {
            Box(Modifier.fillMaxSize().graphicsLayer { alpha = chrome }) {
                Box(Modifier.align(Alignment.Center)) { Transport(j, words) }
                Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = inset),
                    horizontalAlignment = Alignment.CenterHorizontally) {
                    ReaderHeader(c)
                    Spacer(Modifier.weight(1f))
                    PaceAndPosition(c, index, words.size, line)
                    if (!short) Spacer(Modifier.height(gap * .45f))
                    ReaderDock(c, FOCUS)
                }
            }
        }
    }
    if (j.adjustingSpeed && !chatting) SpeedSheet(j)
}
