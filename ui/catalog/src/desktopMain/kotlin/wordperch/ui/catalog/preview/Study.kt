package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.LinearEasing
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.ui.kit.*

@OptIn(ExperimentalResourceApi::class)
private val illustrations by lazy {
    checkNotNull(Conversation::class.java.getResourceAsStream("/river-gate-study.jpg"))
        .use { it.readBytes() }.decodeToImageBitmap()
}

/** Six illustrations for the fixture book, in reading order by row. Crop inside the engraving edge. */
@Composable
internal fun Art(index: Int, modifier: Modifier) {
    Canvas(modifier) {
        val bitmap = illustrations
        val cell = bitmap.width / 3
        val scale = maxOf(size.width, size.height) / (cell - 10)
        val w = (size.width / scale).toInt()
        val h = (size.height / scale).toInt()
        val left = cell * (index % 3) + (cell - w) / 2
        val top = cell * (index / 3) + ((cell - h) * (if (index < 3) .20f else .49f)).toInt()
        drawImage(bitmap, IntOffset(left, top), IntSize(w, h), dstSize = IntSize(size.width.toInt(), size.height.toInt()),
            filterQuality = FilterQuality.Medium)
    }
}

private val broad @Composable get() = view.wide || view.short
internal val roomy @Composable get() = view.split
internal val small @Composable get() = view.w <= 402 || view.short
internal val gap @Composable get() = when { wp.isTv -> 30.dp; roomy -> 24.dp; else -> 16.dp }
internal val copy @Composable get() = when { wp.isTv -> 36f; roomy -> 23f; view.short -> 17f; else -> 18f }
internal val meta @Composable get() = when { wp.isTv -> 26f; roomy -> 17f; else -> 15f }

private val Stop.art get() = when (page) {
    StudyPage.RECAP -> 5
    StudyPage.MOMENTS -> 3 + index
    StudyPage.PERSON -> index
    StudyPage.PEOPLE -> 0
    else -> null
}

@Composable
internal fun Study(c: Conversation, illustrated: Boolean) {
    val session = c.study
    val stop = session.current ?: return
    if (stop.page in explorerPages) { BookExplorer(c,stop,illustrated); return }
    val ms = if (wp.reduceMotion) 0 else 230
    val paper = wp.mode == wordperch.ui.tokens.Mode.PAPER
    val pad = when { wp.isTv -> 22; view.wide -> 56; view.portraitTablet -> 60; view.short -> 10; else -> 20 }
    val art = stop.art.takeIf { illustrated && (broad || stop.page != StudyPage.PEOPLE) }
    val tint = canvas
    val swipe = if (stop.page == StudyPage.MOMENTS) Modifier.pointerInput(stop) {
        var distance = 0f
        detectHorizontalDragGestures(
            onDragStart = { distance = 0f },
            onDragEnd = {
                if (distance < -54.dp.toPx() && stop.index < moments.lastIndex) session.show(StudyPage.MOMENTS, stop.index + 1)
                if (distance > 54.dp.toPx() && stop.index > 0) session.show(StudyPage.MOMENTS, stop.index - 1)
            },
        ) { _, amount -> distance += amount }
    } else Modifier
    Box(Modifier.fillMaxSize().then(swipe)) {
        val ambientAlpha = if (broad && art != null) .34f else .56f
        if (!paper) WpAmbientBackdrop(rememberAmbient(cover), Modifier.fillMaxSize()
            .graphicsLayer { alpha = ambientAlpha })
        if (broad && art != null) {
            Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
                0f to Color.Transparent, .49f to tint, 1f to tint)))
            Box(Modifier.align(Alignment.CenterEnd).fillMaxHeight().fillMaxWidth(if (view.short) .44f else .51f)) {
                StoryArt(art)
                Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
                    0f to tint, .22f to tint.copy(.60f), .57f to Color.Transparent)))
                Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(0f to tint.copy(.65f),
                    .22f to Color.Transparent, .70f to Color.Transparent, 1f to tint)))
            }
        }
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = pad.dp)) {
            Row(Modifier.fillMaxWidth().padding(top = if (view.device == wordperch.ui.tokens.Device.WEB) 30.dp else 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
                if (wp.isTv) TvButton(WpIcons.chevronLeft, "Back") { c.back() }
                else Button(WpIcons.chevronLeft, "Back") { c.back() }
                if (!small) Cover(if (wp.isTv) 48 else 32)
                Column(Modifier.weight(1f)) {
                    WpText(BOOK, meta + 2, ink, weight = FontWeight.SemiBold)
                    WpText("Through Chapter 7", meta - 1, wp.colors.text2)
                }
                if (wp.isTv) {
                    val linked = c.link == PhoneLink.CONNECTED
                    TvButton(WpIcons.smartphone, if (linked) "Disconnect phone" else "Use phone") {
                        c.link = if (linked) PhoneLink.OFF else PhoneLink.CONNECTED
                        session.privatePassage = null
                    }
                } else if (session.nested) {
                    Button(WpIcons.x, "Close study") { session.close() }
                }
            }
            if (stop.page == StudyPage.HELP && view.wide && !wp.isTv) {
                SideBySide(c, illustrated)
                return@Column
            }
            Box(Modifier.fillMaxWidth().weight(1f), if (broad && art != null) Alignment.CenterStart else Alignment.Center) {
                val width = when {
                    view.short -> if (art != null) 435 else 726
                    wp.isTv -> if (art != null) 890 else 1240
                    view.wide && art != null -> (view.w * .47f).toInt()
                    roomy -> 692
                    else -> 524
                }
                // Keep the image, title and controls in a single scroll region at compact heights.
                val position = remember(stop, session.step) { ScrollState(0) }
                Column(Modifier.widthIn(max = width.dp).fillMaxWidth().verticalScroll(position)
                    .padding(vertical = if (view.short) 8.dp else gap)) {
                    if (art != null && !broad) {
                        val height = when { roomy -> 364; view.h < 840 -> 174; else -> 228 }
                        Box(Modifier.fillMaxWidth().height(height.dp).clip(RoundedCornerShape(22.dp))) {
                            StoryArt(art)
                            Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
                                0f to Color.Transparent, .55f to Color.Transparent, 1f to tint.copy(.4f))))
                        }
                        Spacer(Modifier.height(gap))
                    }
                    key(stop) {
                        val motion = remember(stop) { androidx.compose.animation.core.Animatable(if (ms == 0) 1f else 0f) }
                        LaunchedEffect(stop) { if (ms != 0) motion.animateTo(1f, tween(ms)) }
                        Column(Modifier.fillMaxWidth().graphicsLayer {
                            alpha = motion.value
                            translationY = (1f - motion.value) * 10.dp.toPx()
                        }) {
                            when (stop.page) {
                                StudyPage.RECAP -> Recap(session)
                                StudyPage.MOMENTS -> MomentDetail(session, stop.index)
                                StudyPage.PEOPLE -> Cast(session, illustrated)
                                StudyPage.PERSON -> Character(session, stop.index, illustrated)
                                StudyPage.PASSAGE -> Passage(stop.index, c::back)
                                StudyPage.QUIZ -> Quiz(session, illustrated)
                                StudyPage.HELP -> Coach(c)
                                StudyPage.CONNECTIONS -> Connections(session, stop.index, illustrated)
                                StudyPage.LIFE -> Timeline(session, stop.index)
                                StudyPage.LORE -> Lore(session, stop.index)
                                StudyPage.RESULT -> Result(session)
                                StudyPage.REVIEW -> Recall(session)
                                else -> error("Explorer route")
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun Heading(label: String, title: String, body: String? = null) {
    val size = when { wp.isTv -> 73f; roomy -> 49f; view.short -> 30f; view.w < 380 -> 32f; else -> 36f }
    WpText(label, meta, gold, weight = FontWeight.Medium)
    WpText(title, size, ink, Modifier.padding(top = gap * .45f), book = true, lineHeight = 1.1f)
    if (body != null) WpText(body, copy, wp.colors.text2, Modifier.padding(top = gap * .74f), lineHeight = 1.44f)
}

@Composable
internal fun Action(icon: WpIcon, label: String, first: Boolean = false, click: () -> Unit) {
    if (wp.isTv) TvButton(icon, label, first, click)
    else WpButton(label, click, Modifier.semantics { contentDescription = label },
        if (first) ButtonKind.PRIMARY else ButtonKind.SECONDARY, icon, compact = small)
}

@Composable
internal fun Cite(s: StudySession, id: Int, first: Boolean = false) {
    val label = "Read Chapter " + moments[id].chapter + " passage"
    if (wp.isTv) TvButton(WpIcons.bookOpen, label, first) { s.show(StudyPage.PASSAGE, id) }
    else Link(WpIcons.bookOpen, label) { s.show(StudyPage.PASSAGE, id) }
}

@Composable
private fun Recap(s: StudySession) {
    Heading("Catch me up", "The story so far",
        "Jory stayed at the river gate long after his watch ended. Mara trusted him with the key.\n\nNow the river is rising. The lines on her mother’s map tell Mara how much time they have left.")
    Spacer(Modifier.height(gap * .55f))
    Cite(s, 2)
    Spacer(Modifier.height(gap))
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wrap = !wp.isTv && maxWidth < 540.dp
        Column(verticalArrangement=Arrangement.spacedBy(8.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(gap * .58f)) {
                Action(WpIcons.history, "Key moments", true) { s.show(StudyPage.MOMENTS) }
                Action(WpIcons.users, "Who’s who") { s.show(StudyPage.PEOPLE) }
                if (!wrap) Action(WpIcons.lightbulb, "Quiz me") { s.show(StudyPage.QUIZ) }
            }
            if (wrap) Link(WpIcons.lightbulb, "Quiz me", false) { s.show(StudyPage.QUIZ) }
        }
    }
}

@Composable
internal fun Steps(count: Int, step: Int) {
    Row(Modifier.fillMaxWidth().padding(bottom = gap), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        repeat(count) { n ->
            Spacer(Modifier.weight(1f).height(if (wp.isTv) 6.dp else 3.dp)
                .background(if (n <= step) gold else ink.copy(.16f), pill))
        }
    }
}

@Composable
private fun MomentDetail(s: StudySession, id: Int) {
    val moment = moments[id]
    val progress = remember { Animatable(0f) }
    LaunchedEffect(s.playing) {
        if (s.playing) {
            progress.animateTo(1f, tween((8500 * (1 - progress.value)).toInt(), easing = LinearEasing))
            s.advance()
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
        repeat(moments.size) { n ->
            Box(Modifier.weight(1f).height(if (wp.isTv) 6.dp else 4.dp).background(ink.copy(.18f), pill)) {
                if (n <= id) {
                    val fraction = if (n == id && (s.playing || progress.value > 0f)) progress.value else 1f
                    Spacer(Modifier.fillMaxHeight().fillMaxWidth(fraction).background(gold, pill))
                }
            }
        }
        val toggle = when {
            s.playing -> "Pause"
            id == moments.lastIndex -> "Replay"
            else -> "Play recap"
        }
        val icon = if (s.playing) WpIcons.pause else WpIcons.play
        if (wp.isTv) TvButton(icon, toggle) { s.togglePlayback() }
        else Button(icon, toggle, flat = true, glyph = 19) { s.togglePlayback() }
    }
    Heading("Chapter " + moment.chapter + "   ·   " + (id + 1) + " of " + moments.size, moment.title, moment.detail)
    Spacer(Modifier.height(gap * .65f))
    Cite(s, id)
    Spacer(Modifier.height(gap))
    Row(horizontalArrangement = Arrangement.spacedBy(gap * .6f)) {
        if (id > 0) Action(WpIcons.chevronLeft, "Previous") { s.show(StudyPage.MOMENTS, id - 1) }
        if (id < moments.lastIndex) Action(WpIcons.arrowRight, "Next moment", true) { s.show(StudyPage.MOMENTS, id + 1) }
        else Action(WpIcons.lightbulb, "Quiz me", true) { s.show(StudyPage.QUIZ) }
    }
    Spacer(Modifier.height(gap * .65f))
    Row(horizontalArrangement = Arrangement.spacedBy(gap * .60f)) {
        if (wp.isTv) {
            TvButton(WpIcons.list, "Short recap") { s.show(StudyPage.RECAP) }
            TvButton(WpIcons.users, "Who’s who") { s.show(StudyPage.PEOPLE) }
        } else {
            Link(WpIcons.list, "Short recap", false) { s.show(StudyPage.RECAP) }
            Link(WpIcons.users, "Who’s who", false) { s.show(StudyPage.PEOPLE) }
        }
    }
}

@Composable
private fun Profile(index: Int, caption: String, illustrated: Boolean, first: Boolean, action: () -> Unit) {
    val character = people[index]
    val edge = when { wp.isTv -> 100; roomy -> 78; view.short -> 48; else -> 64 }
    val shape = RoundedCornerShape(18.dp)
    CompositionLocalProvider(LocalTarget provides wp.isTv) {
        Row(Modifier.fillMaxWidth().action(character.name, shape, initial = first, click = action)
            .padding(vertical = gap * .5f, horizontal = 6.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap * .8f)) {
            Box(Modifier.size(edge.dp).clip(pill).background(tile), Alignment.Center) {
                if (illustrated) Art(index, Modifier.fillMaxSize())
                else WpText(character.name.take(1), copy + 6, gold, book = true)
            }
            Column(Modifier.weight(1f)) {
                WpText(character.name, copy + 2, ink, weight = FontWeight.Medium)
                WpText(caption, meta, wp.colors.text2)
            }
            WpIconView(WpIcons.chevronRight, meta + 2, dim)
        }
    }
}

@Composable
private fun Cast(s: StudySession, illustrated: Boolean) {
    Heading("In this book", "Who’s who")
    Spacer(Modifier.height(gap))
    people.forEachIndexed { index, person ->
        Profile(index, person.role, illustrated, index == 0) { s.show(StudyPage.PERSON, index) }
    }
}

@Composable
private fun Character(s: StudySession, index: Int, illustrated: Boolean) {
    val person = people[index]
    Heading(person.role, person.name, person.detail)
    Link(WpIcons.bookOpen,"Full biography") { s.show(StudyPage.BIO,index) }
    Spacer(Modifier.height(gap * .6f))
    Cite(s, person.source, first = true)
    Spacer(Modifier.height(gap))
    Row(horizontalArrangement = Arrangement.spacedBy(gap * .5f)) {
        Action(WpIcons.users, "Connections") { s.show(StudyPage.CONNECTIONS, index) }
        Action(WpIcons.history, "Timeline") { s.show(StudyPage.LIFE, index) }
    }
    Spacer(Modifier.height(gap))
    val read = index in s.unlocked
    val icon = if (read) WpIcons.history else WpIcons.sparkles
    if (wp.isTv) TvButton(icon, curiosities[index]) { s.unlock(index) }
    else Link(icon, curiosities[index]) { s.unlock(index) }
    Profile(person.relation, person.connection, illustrated, false) { s.show(StudyPage.PERSON, person.relation) }
}

@Composable
internal fun Passage(index: Int, back: () -> Unit) {
    val moment = moments[index]
    Heading("Chapter " + moment.chapter + "   ·   " + BOOK, moment.title)
    Row(Modifier.padding(vertical = gap).height(IntrinsicSize.Min)) {
        Spacer(Modifier.fillMaxHeight().width(3.dp).background(gold, pill))
        WpText(moment.passage, copy * 1.22f, ink, Modifier.padding(start = gap), book = true, lineHeight = 1.47f)
    }
    Action(WpIcons.chevronLeft, "Return", true, back)
}

@Composable
private fun StoryArt(index: Int) {
    // The page can be left open indefinitely. The drift settles even without advancing the slide.
    val still = wp.reduceMotion
    Crossfade(index, animationSpec = tween(if (still) 0 else 480), modifier = Modifier.clipToBounds()) { id ->
        val zoom = remember(id, still) { Animatable(1f) }
        LaunchedEffect(id, still) {
            if (id >= 3 && !still) zoom.animateTo(1.055f, tween(8500))
        }
        Art(id, Modifier.fillMaxSize().graphicsLayer { scaleX = zoom.value; scaleY = zoom.value })
    }
}
