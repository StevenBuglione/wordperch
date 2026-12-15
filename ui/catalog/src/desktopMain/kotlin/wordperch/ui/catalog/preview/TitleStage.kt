package wordperch.ui.catalog.preview

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.*
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode

private val audioSummaries = listOf(
    "A lighthouse keeper sets out across the bay with an old chart and one night to reach the other shore.",
    "A pilot retraces the route of a forgotten expedition through the mountains.",
    "In a remote cabin, a winter spent recording birdsong becomes an unexpected lesson in stillness.",
    "Musicians revisit the overlooked tracks that changed how they listen.",
    "Stories from people whose working day starts after the city goes to sleep.",
    "A field guide to the night sky, one discovery at a time."
)

/** Blur a small crop of the actual selected cover before enlarging it to fill the device. */
@Composable
internal fun CoverLight(id: Int, audio: Boolean) {
    val bitmap=when { audio -> albums; id==0 -> cover; else -> bookAtlas(id) }
    val single=!audio && id==0
    val i=if (audio) id else (id-1) % 6
    val width=bitmap.width/(if (single) 1 else 3)
    val height=bitmap.height/(if (single) 1 else 2)
    val src=if (single) IntOffset.Zero else IntOffset(i%3*width,i/3*height)
    val base=canvas
    val dark=wp.mode==Mode.DARK
    Box(Modifier.fillMaxSize().clipToBounds().background(base),Alignment.Center) {
        Canvas(Modifier.fillMaxSize(.20f).graphicsLayer { scaleX=6.6f;scaleY=6.6f;alpha=if(dark) .95f else .43f }
            .blur(12.dp)) {
            drawImage(bitmap,src,IntSize(width,height),dstSize=IntSize(size.width.toInt(),size.height.toInt()),
                filterQuality=FilterQuality.Medium)
        }
        Spacer(Modifier.fillMaxSize().background(Brush.verticalGradient(
            0f to base.copy(.17f),.42f to Color.Transparent,.77f to base.copy(.78f),1f to base)))
        Spacer(Modifier.fillMaxSize().background(Brush.horizontalGradient(
            0f to base.copy(.42f),.44f to Color.Transparent,.56f to Color.Transparent,1f to base.copy(.42f))))
    }
}


@Composable
internal fun TitleStage(c: Conversation, audio: Boolean) {
    val j = c.journey
    val id = if (audio) j.volume else j.book
    val title = if (audio) names[id] else titles[id]
    val podcast = audio && id >= 3
    val story = !audio && id == 0
    val tv = wp.isTv
    val minimal = view.short || view.h <= 640
    val jacket = when {
        tv -> if (audio) 302 else 209
        view.short -> if (audio) 99 else 70
        minimal -> if (audio) 152 else 109
        view.portraitTablet -> if (audio) 285 else 216
        view.split -> if (audio) 214 else 151
        else -> if (audio) 193 else 145
    }
    val still = wp.reduceMotion
    val expand = remember(id) { Animatable(if (still) 1f else .88f) }
    LaunchedEffect(id) { if (!still) expand.animateTo(1f, spring(.86f,260f)) }
    val scroll = rememberScrollState()
    val toolbar = if (tv) 76.dp else 50.dp
    val padding = if (minimal) 6.dp else if (tv) 17.dp else 12.dp
    val actions = if (tv) 68 else 44
    val sections = when {
        podcast -> listOf("Overview", "Episodes")
        audio -> listOf("Overview", "Chapters")
        story -> listOf("Overview", "Chapters", "Discover")
        else -> listOf("Overview", "Discover")
    }
    val selected = j.detailSection.coerceIn(sections.indices)
    val saved = if (audio) "saved$id" else "savedBook$id"
    val started = !audio && j.started(id)
    val progress = when {
        !started -> null
        story -> "Chapter " + j.chapter + "   ·   " + chapters[j.chapter - 1]
        else -> "Chapter " + j.chapter
    }
    // Move the entire jacket out of the way. A fixed scroll distance can leave a sliver
    // of it above the title when the new section has less than one screen of content.
    val duration = if (still) 0 else 260
    LaunchedEffect(selected) {
        if (scroll.value > 0) scroll.animateScrollTo(0, tween(duration))
    }
    Box(Modifier.fillMaxSize()) {
        CoverLight(id, audio)
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter),
            horizontalAlignment = Alignment.CenterHorizontally) {
            Row(Modifier.fillMaxWidth().height(toolbar), verticalAlignment = Alignment.CenterVertically) {
                Button(WpIcons.chevronLeft, "Back", flat = true, size = actions, glyph = actions/2) { c.back() }
                Spacer(Modifier.weight(1f))
                Button(if (j.enabled(saved)) WpIcons.check else WpIcons.plus,
                    if (j.enabled(saved)) "Remove saved title" else if (podcast) "Follow" else "Save",
                    flat = true, size = actions, glyph = actions/2) { j.toggle(saved) }
                if (!audio) Button(WpIcons.ellipsis, "Book options", flat = true, size = actions,
                    glyph = actions/2) { c.visit(BOOK_MENU) }
            }
            Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(scroll).padding(bottom = gap),
                horizontalAlignment = Alignment.CenterHorizontally) {
                Spacer(Modifier.height(padding))
                AnimatedVisibility(
                    visible = selected == 0 || (audio && !minimal),
                    enter = expandVertically(tween(duration)) + fadeIn(tween(duration)),
                    exit = shrinkVertically(tween(duration)) + fadeOut(tween(duration / 2))
                ) {
                    Box(Modifier.semantics { contentDescription = "Selected cover" }.graphicsLayer {
                        scaleX = expand.value; scaleY = scaleX
                    }) {
                        if (audio) Album(id, jacket) else Jacket(id, jacket)
                    }
                }
                WpText(title, if (tv) 62f else if (minimal) 30f else titleSize, ink,
                    Modifier.padding(top = padding), book = true, lineHeight = 1.1f, align = TextAlign.Center)
                if (audio) WpText(bylines[id], bodySize, wp.colors.text2, Modifier.padding(top = 4.dp))
                else Row(Modifier.action("About " + authors[id]) { c.visit(AUTHOR) }
                    .heightIn(min = if (tv) 60.dp else 44.dp).padding(horizontal = 10.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                    WpText(authors[id], bodySize, wp.colors.text2)
                    WpIconView(WpIcons.chevronRight, meta, dim)
                }
                if (!view.short) WpText(when {
                    audio -> (if (podcast) "Episode " else "Chapter ") + (j.episode + 1) + "   ·   " + tracks[id][j.episode]
                    progress != null -> progress
                    else -> sampleBooks[id].genre + "   ·   " + sampleBooks[id].year + "   ·   EPUB"
                }, meta, gold, Modifier.padding(top = 6.dp), align = TextAlign.Center)
                Spacer(Modifier.height(padding * 1.25f))
                Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 24.dp else 10.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    if (audio) {
                        ChoicePill(if (j.listening) "Pause" else "Play", true, true,
                            if (j.listening) WpIcons.pause else WpIcons.play) { j.listening = !j.listening }
                        ShelfLink(listOf("1×","1.25×","1.5×","2×")[j.pick("audioRate")], WpIcons.audioLines) {
                            j.cycle("audioRate",4)
                        }
                    } else {
                        ChoicePill(if (started) "Resume" else "Read", true, true, WpIcons.bookOpen) { c.visit(PAGE) }
                        ChoicePill("Listen", icon = WpIcons.headphones) { c.visit(PLAYER) }
                        if (story && started && j.chapter == chapters.size) Button(WpIcons.history, "Catch me up", size = actions, glyph = actions/2) { c.open(Topic.RECAP) }
                    }
                }
                Spacer(Modifier.height(padding))
                BrowseTabs(sections, selected) { j.detailSection = it }
                Spacer(Modifier.height(padding))
                Column(Modifier.widthIn(max = if (tv) 1180.dp else 758.dp).fillMaxWidth(),
                    verticalArrangement = Arrangement.spacedBy(padding)) {
                    when (sections[selected]) {
                        "Overview" -> {
                            WpText(if (audio) audioSummaries[id] else sampleBooks[id].summary,
                                if (tv) 31f else if (view.split) 21f else 17f, ink, Modifier.fillMaxWidth(),
                                align = TextAlign.Center, lineHeight = 1.46f)
                            if (audio) {
                                WpText(if (podcast) "3 episodes" else "3 chapters", meta, wp.colors.text2,
                                    Modifier.fillMaxWidth(), align = TextAlign.Center)
                            } else {
                                if (started || view.short) WpText(sampleBooks[id].genre + "   ·   " + sampleBooks[id].year + "   ·   EPUB", meta, wp.colors.text2,
                                    Modifier.fillMaxWidth(), align = TextAlign.Center)
                                Row(Modifier.align(Alignment.CenterHorizontally).horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(padding)) {
                                    if (id < 2) ShelfLink("The Harbour novels", WpIcons.library) { c.visit(SERIES) }
                                }
                            }
                        }
                        "Discover" -> BookDiscoveries(c)
                        else -> {
                            val items = if (audio) tracks[id] else chapters
                            items.forEachIndexed { number, label ->
                                val active = if (audio) number == j.episode else started && number + 1 == j.chapter
                                Row(Modifier.fillMaxWidth().action(label, shape) {
                                    if (audio) { j.episode = number; j.listening = false }
                                    else {
                                        if (j.chapter != number + 1) j.beat = 0
                                        j.chapter = number + 1
                                        c.visit(PAGE)
                                    }
                                }.heightIn(min = if (tv) 78.dp else 48.dp).padding(horizontal = padding),
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(padding)) {
                                    WpText((number+1).toString().padStart(2,'0'), meta, if (active) gold else dim)
                                    WpText(label, bodySize, if (active) gold else ink, Modifier.weight(1f), book = true)
                                    if (active) WpText(if (audio) "Selected" else "Your place", meta, gold)
                                    else WpIconView(WpIcons.chevronRight,meta,dim)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Nothing here is part of the imported record. Only open this view on an explicit Discover action. */
@Composable
private fun BookDiscoveries(c: Conversation) {
    val j = c.journey
    val river = j.book == 0
    val caughtUp = river && j.chapter == chapters.size
    val book = sampleBooks[j.book]
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (wp.isTv) 22.dp else 12.dp)) {
        Row(Modifier.align(Alignment.CenterHorizontally), horizontalArrangement = Arrangement.spacedBy(9.dp),
            verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.sparkles, meta + 4, gold)
            WpText(if (river) "AI preview   ·   Through chapter " + j.chapter else "AI preview   ·   Opening passage", meta, gold)
        }
        if (caughtUp) {
            WpText("A promise and a map", if (wp.isTv) 44f else 26f, ink,
                Modifier.fillMaxWidth(), book = true, align = TextAlign.Center)
            WpText("Mara trusts two things at the crossing. Her mother’s map tells her when to leave. Jory’s decision to stay tells her who can keep the key.",
                bodySize, ink, Modifier.fillMaxWidth(), lineHeight = 1.45f, align = TextAlign.Center)
            Row(Modifier.align(Alignment.CenterHorizontally).horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                ShelfLink("Chapter 2", WpIcons.textQuote) { c.study.show(StudyPage.PASSAGE, 0) }
                ShelfLink("Chapter 6", WpIcons.textQuote) { c.study.show(StudyPage.PASSAGE, 1) }
            }
            WpText("Trust   ·   Family ties   ·   A race against time", meta, wp.colors.text2,
                Modifier.fillMaxWidth(), align = TextAlign.Center)
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                WpText("Characters", if (wp.isTv) 38f else 24f, ink, Modifier.weight(1f), book = true)
                ShelfLink("Relationships", WpIcons.users) { c.study.chooseBond(true) }
            }
            people.forEachIndexed { i, person ->
                Row(Modifier.fillMaxWidth().action(person.name, shape) { c.study.show(StudyPage.BIO, i) }
                    .heightIn(min = if (wp.isTv) 74.dp else 48.dp).padding(horizontal = 6.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpText(person.name, bodySize, ink, weight = FontWeight.Medium)
                    WpText(person.role, meta, wp.colors.text2, Modifier.weight(1f))
                    WpIconView(WpIcons.chevronRight, meta, dim)
                }
            }
            ShelfLink("Explore the story", WpIcons.bookOpen) { c.study.browse() }
            ShelfLink("Study this book", WpIcons.lightbulb) { c.visit(END) }
        } else {
            WpText(if (river) "Your current chapter" else "From the first page", bodySize, ink, weight = FontWeight.Medium)
            WpText("“" + (if (river) j.sampleText else book.excerpt) + "”",
                bodySize * 1.13f, wp.colors.text2, book = true, lineHeight = 1.45f)
        }
        ShelfLink("Brainstorm together", WpIcons.sparkles) { c.brainstorm() }
    }
}
