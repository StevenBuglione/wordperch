package wordperch.ui.catalog.preview

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.LocalBringIntoViewSpec
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalDensity
import kotlinx.coroutines.launch
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

internal val northLine by lazy { volumesIn("The North Line") }

/** Reading changes the recommendation. Looking inside a different book only moves the return target. */
internal class SeriesVisit(val name: String, val origin: Int) {
    val ids = volumesIn(name)
    // The fictional Glass House record supplies a count but no title or art for its last volume.
    val expected = if (name == "The Glass House") 7 else ids.size
    val scroll = ScrollState(0)
    val row = ScrollState(0)
    var selected: Int? = null
    var undo by mutableStateOf<Pair<Int,Int>?>(null)

    fun current(j: Journey) = listOfNotNull(j.lastRead).plus(j.alsoReading).firstOrNull { it in ids }
        ?: ids.firstOrNull { !j.finished(it) }
    fun next(j: Journey, active: Int) = ids.drop(ids.indexOf(active) + 1).firstOrNull { !j.finished(it) }

    fun complete(j: Journey, id: Int) {
        undo = id to j.markRead(id)
        selected = null
    }

    fun undoCompletion(j: Journey) {
        undo?.let { (book, position) -> j.undoRead(book, position) }
        undo = null
    }
}

internal fun Conversation.openSeries(name: String) {
    if (journey.current == AUTHOR) journey.authorVisit?.selected = name
    journey.book = volumesIn(name).first()
    visit(SERIES)
}

internal fun Conversation.inspectVolume(id: Int) {
    journey.motion.open("volume/$id", SERIES, id)
    journey.seriesVisit?.selected = id
    journey.book = id
    visit(DETAIL)
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
internal fun SeriesPage(c: Conversation) {
    val j = c.journey
    val series = checkNotNull(j.seriesVisit)
    val active = series.current(j)
    val face = active ?: series.ids.last()
    val tv = wp.isTv
    val edge = titleInset - view.side.dp
    val margin = with(LocalDensity.current) { 24.dp.toPx() }
    val insets = if (tv) remember(margin) { ShelfInsets(margin, margin) } else LocalBringIntoViewSpec.current
    val scope = rememberCoroutineScope()
    val info = remember { FocusRequester() }
    val primary = remember { FocusRequester() }
    val target = remember { FocusRequester() }
    val returning = remember { series.selected }
    val ms = if (wp.reduceMotion) 0 else 310
    Box(Modifier.fillMaxSize()) {
        Crossfade(face, modifier = Modifier.fillMaxSize().graphicsLayer { alpha = .84f },
            animationSpec = tween(ms)) { CoverLight(it, false) }
        Column(Modifier.fillMaxSize().then(view.safe)) {
            Box(Modifier.padding(horizontal = edge)) {
                Top(c, "") {
                    if (series.undo != null) ShelfLink("Undo", WpIcons.history) { series.undoCompletion(j) }
                    Button(WpIcons.info, "Series information", size = if (tv) 64 else 44) {
                        if (tv) info.requestFocus()
                        scope.launch {
                            if (ms == 0) series.scroll.scrollTo(series.scroll.maxValue)
                            else series.scroll.animateScrollTo(series.scroll.maxValue, tween(ms))
                        }
                    }
                }
            }
            CompositionLocalProvider(LocalBringIntoViewSpec provides insets) {
                Column(Modifier.fillMaxSize().verticalScroll(series.scroll).padding(bottom = titleGap)) {
                    val compact = view.w < 600
                    val size = when { tv -> 208; view.short -> 123; compact -> if (view.w < 380) 114 else 138
                        view.h <= 660 -> 144; view.portraitTablet -> 185; else -> 172 }
                    val space = when { tv -> 48.dp; compact -> 12.dp; else -> 28.dp }
                    @Composable fun artwork() {
                        Crossfade(face, animationSpec = tween(ms)) { id -> ShelfJacket(id, size) }
                    }
                    @Composable fun description() {
                        val count = series.ids.count(j::finished)
                        val done = active == null
                        val reading = j.started(face)
                        val missing = series.expected > series.ids.size
                        val state = when {
                            done && missing -> "Book ${series.expected} isn’t in your library"
                            done -> "Series complete"
                            else -> "Book " + sampleBooks[face].volume + "  ·  " + titles[face]
                        }
                        val align = if (compact) TextAlign.Center else TextAlign.Start
                        val gap = when { tv -> 10.dp; view.short -> 3.dp; else -> 8.dp }
                        Column(Modifier.widthIn(max = if (tv) 900.dp else 575.dp),
                            horizontalAlignment = if (compact) Alignment.CenterHorizontally else Alignment.Start) {
                            WpText(series.name, when { tv -> 68f; view.short -> 31f; compact -> 34f; else -> 46f },
                                ink, book = true, lineHeight = 1.07f, align = align)
                            Row(Modifier.heightIn(min = if (tv) 61.dp else 44.dp), verticalAlignment = Alignment.CenterVertically) {
                                Row(Modifier.heightIn(min = if (tv) 58.dp else 44.dp).action("About " + authors[face]) {
                                    j.book = face
                                    c.visit(AUTHOR)
                                }, verticalAlignment = Alignment.CenterVertically) {
                                    WpText(authors[face], meta, wp.colors.text2)
                                    WpIconView(WpIcons.chevronRight, meta * .91f, dim)
                                }
                                WpText("   ·   $count of ${series.expected} read", meta, wp.colors.text2)
                            }
                            WpText(state + if (reading && j.progress(face) > 0) "  ·  ${j.progress(face)}%" else "",
                                when { tv -> 33f; view.split -> 22f; else -> 17f }, ink,
                                weight = FontWeight.Medium, align = align)
                            Spacer(Modifier.height(gap * 1.6f))
                            Row(Modifier.then(if (tv) Modifier.focusProperties { down = target } else Modifier),
                                verticalAlignment = Alignment.CenterVertically,
                                horizontalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 13.dp)) {
                                val action = when {
                                    done -> "Read again"
                                    reading -> "Resume"
                                    count == 0 -> "Start series"
                                    else -> "Read book " + sampleBooks[face].volume
                                }
                                Box(Modifier.focusRequester(primary)) {
                                    ChoicePill(action, returning == null, true, WpIcons.bookOpen) {
                                        j.book = if (done) series.ids.first() else face
                                        c.visit(PAGE)
                                    }
                                }
                                if (!done) ShelfLink("Mark as read", WpIcons.check) { series.complete(j, face) }
                            }
                            val next = if (reading) series.next(j, face) else null
                            if (next != null) {
                                Row(Modifier.heightIn(min = if (tv) 66.dp else 44.dp).action("Up next · " + titles[next]) {
                                    c.inspectVolume(next)
                                }, verticalAlignment = Alignment.CenterVertically) {
                                    WpText("Up next   ", meta, wp.colors.text2)
                                    WpText(titles[next], meta, ink, weight = FontWeight.Medium)
                                    WpIconView(WpIcons.chevronRight, meta, dim, Modifier.padding(start = 4.dp))
                                }
                            }
                        }
                    }
                    if (compact) Column(Modifier.fillMaxWidth().padding(horizontal = edge),
                        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(space)) {
                        artwork()
                        description()
                    } else Row(Modifier.fillMaxWidth().padding(horizontal = edge),
                        horizontalArrangement = Arrangement.spacedBy(space, Alignment.CenterHorizontally),
                        verticalAlignment = Alignment.CenterVertically) {
                        artwork()
                        description()
                    }
                    Spacer(Modifier.height(if (compact || tv) 10.dp else titleGap * .7f))
                    SeriesRow(c, series, face, target, primary, returning, edge)
                    val first = sampleBooks[series.ids.first()]
                    val last = sampleBooks[series.ids.last()]
                    Column(Modifier.padding(horizontal = edge).padding(top = titleGap).widthIn(max = if (tv) 1200.dp else 720.dp),
                        verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 8.dp)) {
                        SectionName("About the series")
                        WpText(first.summary, bodySize, ink, lineHeight = 1.42f)
                        WpText("${first.genre}   ·   ${first.year}–${last.year}   ·   ${series.ids.size} in your library", meta, wp.colors.text2)
                        if (series.expected > series.ids.size) WpText("Book ${series.expected} is missing.", meta, wp.colors.text2)
                        Box(Modifier.focusRequester(info)) {
                            ShelfLink("More by " + first.author, WpIcons.userRound) { j.book = face; c.visit(AUTHOR) }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun SeriesRow(c: Conversation, series: SeriesVisit, face: Int, target: FocusRequester,
                      primary: FocusRequester, returning: Int?, edge: Dp) {
    val tv = wp.isTv
    val j = c.journey
    val width = when { tv -> 222; view.short -> 106; view.wide -> ((view.w - 225) / 6).coerceAtMost(188)
        view.split -> 146; view.w < 380 -> 104; else -> 120 }
    val space = when { tv -> 40.dp; view.split -> 20.dp; else -> 14.dp }
    val radius = RoundedCornerShape(if (tv) 14.dp else 8.dp)
    val stride = width.dp + space
    val density = LocalDensity.current
    val center = series.ids.indexOf(returning ?: face)
    val available = view.w.dp - titleInset * 2
    LaunchedEffect(center, view, density) {
        val before = ((available + space) / stride / 2).toInt()
        val start = with(density) { (stride * (center - before)).roundToPx() }
        series.row.scrollTo(start.coerceAtLeast(0))
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = edge), verticalAlignment = Alignment.CenterVertically) {
        SectionName("In reading order")
        Spacer(Modifier.weight(1f))
        ShelfArrows("volumes", series.row, stride, edge)
    }
    Row(Modifier.fillMaxWidth().horizontalScroll(series.row).padding(horizontal = edge, vertical = if (tv) 16.dp else space * .65f),
        horizontalArrangement = Arrangement.spacedBy(space)) {
        for (id in series.ids) {
            val read = j.finished(id)
            val current = j.started(id)
            val next = j.started(face) && series.next(j, face) == id
            val status = when {
                read -> "Read"
                current && j.progress(id) == 0 -> "Started"
                current -> "Reading · ${j.progress(id)}%"
                next -> "Up next"
                id == face -> if (id == series.ids.first()) "Start here" else "Up next"
                else -> "Unread"
            }
            val label = "Book " + sampleBooks[id].volume
            val emphasis = current || !read && id == face
            Column(Modifier.width(width.dp).then(if (id == face) Modifier.focusRequester(target) else Modifier)
                .then(if (tv) Modifier.focusProperties { up = primary } else Modifier)
                .semantics { stateDescription = "$label, $status" }
                .action(titles[id], radius, initial = returning == id) { c.inspectVolume(id) }
                .padding(bottom = 6.dp)) {
                Box(if (emphasis) Modifier.border(2.dp, gold, radius) else Modifier) {
                    Box(Modifier.coverStop("volume/$id")) { ShelfJacket(id, width) }
                    if (current) Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(if (tv) 7.dp else 4.dp)
                        .background(ink.copy(.23f))) {
                        Spacer(Modifier.fillMaxHeight().fillMaxWidth(j.progress(id) / 100f).background(gold))
                    }
                }
                WpText(label, bodySize, ink, Modifier.padding(top = if (tv) 8.dp else space * .46f), weight = FontWeight.Medium)
                Row(Modifier.padding(top = 3.dp), verticalAlignment = Alignment.CenterVertically) {
                    if (read) WpIconView(WpIcons.check, if (tv) 24f else 14f, wp.colors.text2, Modifier.padding(end = 3.dp))
                    WpText(status, if (tv) 25f else if (view.split) 16f else 13f,
                        if (emphasis || next) gold else wp.colors.text2)
                }
            }
        }
        if (series.expected > series.ids.size) Column(Modifier.width(width.dp)) {
            Box(Modifier.fillMaxWidth().aspectRatio(.68f).frost(radius), Alignment.Center) {
                WpText(series.expected.toString(), width * .34f, dim, book = true)
            }
            WpText("Book " + series.expected, bodySize, ink, Modifier.padding(top = if (tv) 8.dp else space * .46f))
            WpText("Missing", meta, wp.colors.text2)
        }
    }
}
