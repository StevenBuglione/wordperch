package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

internal val excerpts = listOf(PASSAGE, "At first light, the lighthouse was a thin white mark against a sea of blue.",
    "The last pomegranate hung above the wall, just out of reach.", "As the Moon pulls on the ocean, the level of the water changes.",
    "Inside the glasshouse, a single orchid opened.", "From the tram, the towers dissolved into violet rain.",
    "The brass dial turned to midnight, but the minute hand stayed still.")
internal val chapters = listOf("First light", "The harbour map", "Low water", "The promise", "Night watch", "At the gate", "The crossing")
private val chapterLines = listOf(
    "The harbour woke before the first bell.",
    moments[0].passage,
    "At low water the channel narrowed to a ribbon of light.",
    "She folded the map along its oldest crease.",
    "The ferry bell sounded twice in the fog.",
    moments[1].passage,
    PASSAGE
)
internal val Journey.sampleText get() = if (book==0) chapterLines[chapter-1] else excerpts[book]
private val rates = listOf("1×", "1.25×", "1.5×", "2×")
private val styles = listOf("Original", "Amber", "Sea glass", "Lilac", "Rose")

@Composable
private fun PlayerBar(c: Conversation, p: Place) {
    val j = c.journey
    val playing = j.playing
    val size = if (wp.isTv) 80 else if (view.short) 48 else 56
    val accent = if (j.pick("line") == 0) gold else hues[j.pick("line") - 1]
    val words = j.sampleText.split(" ")
    val progress = .36f + .46f * j.beat / words.size
    val chapter = p == PAGE
    val scale = if (wp.isTv) 1.5f else 1f
    Column(Modifier.widthIn(max = if (wp.isTv) 990.dp else 626.dp).fillMaxWidth().padding(vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        if (!chapter) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText("4:" + (18 + j.beat).toString(), meta - 1, dim)
            Box(Modifier.weight(1f).height((4 * scale).dp).background(ink.copy(.21f), pill)) {
                Spacer(Modifier.fillMaxHeight().fillMaxWidth(progress).background(accent, pill))
            }
            WpText("12:08", meta - 1, dim)
        }
        Spacer(Modifier.height(if (view.short) 4.dp else 12.dp))
        Row(Modifier.glass().padding(horizontal = if (small) 6.dp else 14.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(
                if (wp.isTv) 28.dp else if (small) 6.dp else 18.dp)) {
            @Composable fun control(icon: WpIcon, label: String, action: () -> Unit) {
                Button(icon, label, flat = true, size = (44 * scale).toInt(), glyph = (21 * scale).toInt(), click = action)
            }
            if (chapter) {
                control(WpIcons.list, "Chapters") { c.visit(QUEUE) }
                control(WpIcons.type, "Display") { c.visit(DISPLAY) }
                Button(WpIcons.headphones, "Listen", solid = true, size = size, glyph = size/2, initial = !j.selecting) { c.visit(LISTEN) }
                control(WpIcons.wholeWord, "Focus") { c.visit(FOCUS) }
                control(WpIcons.messageCircle, if (c.canResumeBookChat) "Resume chat" else "Chat") { c.askFromPage() }
            } else {
                control(WpIcons.list, "Chapters") { c.visit(QUEUE) }
                control(WpIcons.rotateCcw, "Back a phrase") { j.beat = (j.beat - 4).coerceAtLeast(0) }
                Button(if (playing) WpIcons.pause else WpIcons.play, if (playing) "Pause" else "Play",
                    solid = true, size = size, glyph = size / 2, initial = true) {
                    if (j.beat == words.lastIndex) j.beat = 0
                    j.playing = !playing
                    c.lab.pausedSuggestion = playing && j.book==0 && j.chapter==7 &&
                        c.lab.suggestionMode==2 && !c.lab.dismissed
                }
                control(WpIcons.rotateCw, "Next phrase") { j.beat = (j.beat + 4).coerceAtMost(words.lastIndex) }
                control(WpIcons.ellipsis, "Playback settings") { c.visit(if (p == FOCUS) DISPLAY else SOUND) }
            }
        }
    }
}

@Composable
internal fun ReadingPage(c: Conversation, p: Place) {
    val j = c.journey
    val text = j.sampleText
    val words = text.split(' ')
    val index = j.beat.coerceIn(words.indices)
    val active = words[index]
    val isPlayer = p == PLAYER || p == LISTEN
    val tv = wp.isTv
    val chatting = c.lab.visible && c.lab.reader
    val marked = chatting || j.selecting
    val accent = if (j.pick("pivot") == 0) gold else hues[j.pick("pivot") - 1]
    LaunchedEffect(j.playing, p) {
        while (j.playing && p != PAGE) {
            delay(if (p == FOCUS) listOf(200L,171L,150L)[j.pick("focusRate")] else 470L - j.pick("rate") * 70)
            if (j.beat >= words.lastIndex) { j.playing = false; break }
            j.beat++
        }
    }
    if (isPlayer) CoverLight(j.book,false)
    when (p) {
        WRIST, DRIVE -> RemotePlayer(c, p == WRIST, words.lastIndex)
        QUEUE -> Shell(c, "Contents", j.title, "Chapter " + j.chapter + " of " + chapters.size, WpIcons.list) {
            chapters.forEachIndexed { i, chapter ->
                Item((i + 1).toString() + "   " + chapter, checked = j.chapter == i + 1, first = i == 0) {
                    j.chapter = i + 1
                    j.beat = 0
                    c.visit(PAGE)
                }
            }
            c.to(BOOKMARKS,icon=WpIcons.bookmark)
            c.to(SEARCH_BOOK,icon=WpIcons.search)
            c.to(END, "Look back at this chapter")
        }
        DISPLAY -> Shell(c, "Display", "Make it yours", lead = {
            WpText("river", titleSize * 1.38f, ink, book = true, spans = listOf(2..2 to SpanStyle(color = accent)))
            Spacer(Modifier.fillMaxWidth(.5f).height(4.dp).background(if (j.pick("line")==0) gold else hues[j.pick("line") - 1], pill))
        }) {
            Item("Text size", listOf("Regular", "Large", "Extra large")[j.pick("font")], WpIcons.type, true) { j.cycle("font",3) }
            Item("Focus pivot", styles[j.pick("pivot")], WpIcons.wholeWord) { j.cycle("pivot",5) }
            Item("Progress line", styles[j.pick("line")], WpIcons.minus) { j.cycle("line",5) }
            j.switch("More line spacing")
            c.to(ACCESS, icon = WpIcons.accessibility)
            Action(WpIcons.check, "Done") { c.back() }
        }
        SOUND -> Shell(c, "Playback", "Make it sound right", "Sample narration · Audio off", WpIcons.headphones) {
            Item("Narrator", listOf("River · Warm", "Ash · Clear", "Original recording")[j.pick("narrator")], WpIcons.mic, true) { j.cycle("narrator",3) }
            Item("Speed", rates[j.pick("rate")], WpIcons.play) { j.cycle("rate",4) }
            Item("Soundtrack", listOf("Off","Night crossing · Spotify","Harbour · Apple Music")[j.pick("music")], WpIcons.audioLines) { j.cycle("music",3) }
            c.to(TIMER, icon = WpIcons.hourglass)
            c.to(ALONG, "Follow the words", WpIcons.bookOpen)
            c.to(PLUGINS, "Music and voice services", WpIcons.plug)
            c.to(WRIST, "Preview a smaller controller", WpIcons.smartphone)
            c.to(DRIVE, "Large playback controls", WpIcons.audioLines)
        }
        TIMER -> Shell(c, "Playback", "Sleep timer", "Playback fades out before it stops.", WpIcons.hourglass) {
            j.options("sleep", listOf("Off", "15 minutes", "30 minutes", "End of chapter"))
            Action(WpIcons.check, "Done") { c.back() }
        }
        else -> Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Top(c, if (p == PAGE) j.title else p.label) {
                if (p != PAGE) Button(WpIcons.messageCircle,
                    if (c.lab.parked) "Resume chat" else "Chat", size = if (tv) 62 else 44) { c.askFromPage() }
                Button(if (j.enabled("Bookmark")) WpIcons.check else WpIcons.bookmark, "Bookmark", flat = true,
                    size = if (tv) 62 else 44) { j.toggle("Bookmark") }
            }
            Box(Modifier.weight(1f).fillMaxWidth(), if (chatting && !ideaSplit) Alignment.TopCenter else Alignment.Center) {
                if (p == FOCUS) {
                    WpText(active, if (tv) 114f else if (small) 42f else 75f, ink,
                        spans = listOf(active.length/2..active.length/2 to SpanStyle(color = accent)), book = true)
                } else if (isPlayer) {
                    Column(Modifier.verticalScroll(rememberScrollState()).padding(vertical=6.dp),
                        horizontalAlignment=Alignment.CenterHorizontally) {
                        Jacket(j.book,when { tv -> 292;view.short -> 63;view.wide -> 201;view.split -> 253;else -> 170 })
                        WpText(j.title, titleSize, ink, Modifier.padding(top=gap*.64f),book = true,
                            align=androidx.compose.ui.text.style.TextAlign.Center)
                        WpText("Chapter " + j.chapter + " · " + chapters[j.chapter-1], meta + 2, wp.colors.text2, Modifier.padding(vertical = 8.dp))
                        if (tv) TvButton(WpIcons.bookOpen, "Read along") { c.visit(ALONG) }
                        else Link(WpIcons.bookOpen, "Read along") { c.visit(ALONG) }
                    }
                } else Column(Modifier.widthIn(max = if (tv) 1180.dp else 650.dp).verticalScroll(rememberScrollState()).padding(vertical = gap)) {
                    if (!chatting || ideaSplit) {
                        WpText("Chapter " + j.chapter, meta, gold)
                        WpText(if (j.book == 0) chapters[j.chapter-1] else "Preview", titleSize, ink, Modifier.padding(vertical = gap), book = true)
                    }
                    val size = copy * 1.13f + j.pick("font") * 3 + if (j.enabled("Larger type")) 4f else 0f
                    val height = if (j.enabled("More line spacing")) 1.84f else 1.52f
                    if ((!chatting || ideaSplit) && j.book == 0 && j.chapter == 7) WpText("Jory held the key up to the light.", size, ink, book = j.pick("face")==0, lineHeight = height)
                    if (j.selecting) SelectionMenu(c)
                    val start = words.take(index).sumOf { it.length + 1 }
                    WpText(text, size, ink, Modifier.action("Select passage", shape) { j.playing = false; j.selecting = !j.selecting }.padding(vertical = gap),
                        book = j.pick("face")==0, lineHeight = height, marks = if (marked) listOf(text.indices) else emptyList(),
                        mark = gold.copy(.23f), spans = if (p == ALONG) listOf(
                            (start until start + active.length) to SpanStyle(background = gold.copy(.32f), fontWeight = FontWeight.Bold)) else emptyList())
                    if (j.book == 0 && j.chapter == 7) WpText("The ferry bell sounded twice. She folded the paper along its old crease and pressed it into his hand.",
                        size, ink, book = j.pick("face")==0, lineHeight = height)
                }
            }
            if (!j.playing && p!=PAGE && c.lab.pausedSuggestion) {
                Row(verticalAlignment=Alignment.CenterVertically) {
                    Link(WpIcons.sparkles,"Compare tide charts") { c.brainstorm(CONTRAST) }
                    Button(WpIcons.x,"Dismiss connection",flat=true) {
                        c.lab.dismissed=true
                        c.lab.pausedSuggestion=false
                    }
                }
            }
            if (!chatting) PlayerBar(c, p)
        }
    }
}

/** Test the controls at watch and dash proportions, inside the selected review frame. */
@Composable
private fun RemotePlayer(c: Conversation, watch: Boolean, end: Int) {
    val j = c.journey
    val width = if (watch) 206 else 760
    val height = if (watch) 248 else 398
    val accent = Color(0xffffca83)
    val time = "4:" + (18+j.beat)
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter)) {
        Top(c, if (watch) "Watch" else "Car")
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth(),Alignment.Center) {
            val zoom = minOf(maxWidth.value/width, maxHeight.value/height, if (watch) 2.2f else 1.45f)
            val shape = RoundedCornerShape((if (watch) 48 else 28).dp * zoom)
            Box(Modifier.size(width.dp * zoom, height.dp * zoom).clip(shape).background(Color(0xff0c0d0f))
                .border((if (watch) 5 else 2).dp*zoom, Color(0xff45464a), shape)) {
                CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density*zoom)) {
                    val fraction = (18+j.beat) / 50f
                    val label = if (j.playing) "Pause" else "Play"
                    val button = @Composable {
                        Box(Modifier.size(if (watch) 60.dp else 86.dp).action(label,initial=true) {
                            if (j.beat >= end) j.beat = 0
                            j.playing = !j.playing
                        }.background(accent,pill), Alignment.Center) {
                            WpIconView(if (j.playing) WpIcons.pause else WpIcons.play, if (watch) 26f else 42f, Color.Black)
                        }
                    }
                    val controls = @Composable {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (watch) 6.dp else 24.dp)) {
                            fun shift(n: Int) { j.beat = (j.beat+n).coerceIn(0,end) }
                            @Composable fun skip(n: Int) {
                                Box(Modifier.size(if (watch) 44.dp else 72.dp).action(if (n < 0) "Previous phrase" else "Next phrase") { shift(n) },
                                    Alignment.Center) {
                                    WpIconView(if (n<0) WpIcons.rotateCcw else WpIcons.rotateCw,if (watch) 20f else 36f,Color.White)
                                }
                            }
                            skip(-4)
                            button()
                            skip(4)
                        }
                    }
                    if (watch) Column(Modifier.fillMaxSize(), verticalArrangement = Arrangement.Center,
                        horizontalAlignment = Alignment.CenterHorizontally) {
                        WpText("Chapter " + j.chapter, 14f, accent)
                        WpText(j.title, 17f, Color.White, Modifier.padding(vertical = 6.dp), FontWeight.Medium)
                        Box(contentAlignment = Alignment.Center) {
                            Canvas(Modifier.size(78.dp)) {
                                val stroke = Stroke(3.dp.toPx(),cap=StrokeCap.Round)
                                drawCircle(Color.DarkGray,style=stroke)
                                drawArc(accent,-90f,360*fraction,false,style=stroke)
                            }
                            controls()
                        }
                        WpText(time + "   /   12:08", 14f, Color.LightGray, Modifier.padding(top = 10.dp))
                    } else Row(Modifier.fillMaxSize().padding(44.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(38.dp)) {
                        Jacket(j.book,182)
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(18.dp)) {
                            WpText("Chapter " + j.chapter, 22f, accent)
                            WpText(j.title, 36f, Color.White, book = true)
                            Box(Modifier.fillMaxWidth().height(6.dp).background(Color.DarkGray,pill)) {
                                Spacer(Modifier.fillMaxWidth(fraction).fillMaxHeight().background(accent,pill))
                            }
                            WpText(time + "   /   12:08", 20f, Color.LightGray)
                            controls()
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SelectionMenu(c: Conversation) {
    val j = c.journey
    fun more(destination: Place? = null) {
        c.visit(MARK)
        if (destination != null) c.visit(destination)
    }
    Row(Modifier.padding(top = 10.dp).glass().horizontalScroll(rememberScrollState()).padding(horizontal = 7.dp),
        verticalAlignment = Alignment.CenterVertically) {
        if (wp.isTv) {
            ChoicePill("Explain", true, true) { c.askFromPage(true) }
            ChoicePill("Translate") { more(TRANSLATE) }
            ChoicePill("More") { more() }
        } else {
            WpText("Explain", 16f, gold, Modifier.action("Explain") { c.askFromPage(true) }
                .padding(horizontal=12.dp, vertical=14.dp), weight=FontWeight.Medium)
            WpText("Translate", 16f, ink, Modifier.action("Translate") { more(TRANSLATE) }
                .padding(horizontal=10.dp, vertical=14.dp))
            Button(WpIcons.penLine, "Add note", flat = true) { j.selectedPassage = true; more(EDITOR) }
            Button(WpIcons.ellipsis, "More", flat = true) { more() }
        }
    }
}
