package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

/** Interpretations stay separate from the publisher's description and stop at the reader's place. */
@Composable
private fun BookDiscoveries(c: Conversation, data: TitleContent) {
    val tv = wp.isTv
    val wide = view.wide
    val j = c.journey
    @Composable fun interpretation() {
        val label = if (data.current == null) "Opening passage" else "Through chapter " + j.chapter
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
            WpIconView(WpIcons.sparkles, meta + 5, gold)
            WpText("AI preview   ·   $label", meta, gold, weight = FontWeight.Medium)
        }
        WpText(if (data.canRecap) "A promise and a map" else data.active?.name ?: "From the first page",
            if (tv) 63f else if (wide) 42f else 32f, ink, book = true, lineHeight = 1.08f)
        if (data.canRecap) {
            WpText("Mara trusts two things at the crossing. Her mother’s map tells her when to leave. Jory’s decision to stay tells her who can keep the key.",
                if (tv) 33f else if (view.split) 22f else 18f, ink, lineHeight = 1.46f)
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                ShelfLink("Chapter 2", WpIcons.textQuote) { c.study.show(StudyPage.PASSAGE, 0) }
                ShelfLink("Chapter 6", WpIcons.textQuote) { c.study.show(StudyPage.PASSAGE, 1) }
            }
            WpText("Trust   ·   Family ties   ·   A race against time", meta, wp.colors.text2)
        } else WpText("“" + j.sampleText + "”", bodySize * 1.23f, wp.colors.text2, book = true, lineHeight = 1.46f)
        ShelfLink("Brainstorm together", WpIcons.sparkles) { c.brainstorm() }
    }
    @Composable fun characters() {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            WpText("Characters", if (tv) 40f else if (small) 21f else 26f, ink, Modifier.weight(1f), book = true)
            ShelfLink("Relationships", WpIcons.users) { c.study.chooseBond(true) }
        }
        // A new library has only jacket art. Character links work before a portrait exists.
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 9.dp)) {
            people.forEachIndexed { i, person ->
                Column(Modifier.weight(1f).action(person.name, shape) { c.study.show(StudyPage.BIO, i) }
                    .padding(vertical = 12.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    val size = if (tv) 174.dp else if (view.split) 115.dp else 82.dp
                    Box(Modifier.size(size).clip(pill).border(1.dp, hairline, pill), Alignment.Center) {
                        JacketDetail(data, i + 3)
                        Spacer(Modifier.matchParentSize().background(Color.Black.copy(.62f)))
                        WpText(person.name.take(1), size.value * .53f, Color.White, book = true)
                    }
                    WpText(person.name, bodySize, ink, Modifier.padding(top = if (tv) 22.dp else 12.dp),
                        weight = FontWeight.SemiBold)
                    WpText(person.role, meta, wp.colors.text2, Modifier.padding(top = 4.dp), align = TextAlign.Center)
                }
            }
        }
        ShelfLink("Explore the story", WpIcons.bookOpen) { c.study.browse() }
        ShelfLink("Study this book", WpIcons.lightbulb) { c.visit(END) }
    }
    val rhythm = Arrangement.spacedBy(if (tv) 25.dp else 16.dp)
    if (wide && data.canRecap) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(titleGap * 2.8f)) {
            Column(Modifier.weight(1.15f), verticalArrangement = rhythm) { interpretation() }
            Column(Modifier.weight(1f), verticalArrangement = rhythm) { characters() }
        }
    } else Column(Modifier.fillMaxWidth(), verticalArrangement = rhythm) {
        interpretation()
        if (data.canRecap) characters()
    }
}

private fun Conversation.selectPart(data: TitleContent, index: Int) {
    val j = journey
    if (data.audio) {
        j.episode = index
        j.listening = false
        j.detailSection = 0
    } else {
        if (j.chapter != index + 1) j.beat = 0
        j.chapter = index + 1
        visit(PAGE)
    }
}

@Composable
internal fun TitlePanel(c: Conversation, data: TitleContent) {
    val j = c.journey
    val tv = wp.isTv
    val choices = listOfNotNull("Overview", data.contents.takeIf { data.parts.isNotEmpty() }, "Discover".takeUnless { data.audio })
    val showingParts = j.detailSection == 1
    val title = if (showingParts) data.contents else "Discover"
    val scroll = rememberScrollState()
    val spread = !showingParts && view.wide && data.canRecap
    Column(Modifier.fillMaxSize().padding(horizontal = titleInset), horizontalAlignment = Alignment.CenterHorizontally) {
        BrowseTabs(choices, choices.indexOf(title), focusSelection = !showingParts) {
            j.detailSection = when (choices[it]) {
                "Overview" -> 0
                "Discover" -> 2
                else -> 1
            }
        }
        val bound = when { showingParts -> view.w.dp; spread -> 1620.dp; tv -> 1240.dp; else -> 836.dp }
        Column(Modifier.widthIn(max = bound).fillMaxWidth()
            .verticalScroll(scroll).padding(top = titleGap, bottom = titleGap + view.bottom.dp)) {
            if (showingParts) ChapterIndex(c, data) else BookDiscoveries(c, data)
        }
    }
}

@Composable
private fun ChapterIndex(c: Conversation, data: TitleContent) {
    val tv = wp.isTv
    val across = when { tv -> 4; view.wide -> 3; view.split || view.short -> 2; else -> 1 }
    val spacing = if (tv) 28.dp else if (across == 1) 8.dp else 18.dp
    Column(verticalArrangement = Arrangement.spacedBy(spacing)) {
        data.parts.indices.chunked(across).forEach { indices ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(spacing)) {
                indices.forEach { i ->
                    val part = data.parts[i]
                    val current = i == data.current
                    val first = i == (data.current ?: 0)
                    val tap = Modifier.weight(1f).action(part.name, shape, initial = first) { c.selectPart(data, i) }
                    if (across > 1) {
                        Column(tap) { ChapterTile(data, i) }
                    } else {
                        Row(tap.padding(vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(14.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.width(if (small) 104.dp else 146.dp)) { PartStill(data, i, simple = true) }
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                WpText(data.partName + " " + (i + 1) + if (current) "   ·   Your place" else "",
                                    14f, if (current) gold else wp.colors.text2)
                                WpText(part.name, 18f, ink, weight = FontWeight.SemiBold)
                                WpText(durationText(part.minutes) + notesCaption(part.notes), 14f, wp.colors.text2)
                            }
                        }
                    }
                }
                repeat(across - indices.size) { Spacer(Modifier.weight(1f)) }
            }
        }
    }
}

private fun notesCaption(count: Int) = when (count) { 0 -> ""; 1 -> "  ·  1 note"; else -> "  ·  $count notes" }

@Composable
private fun ChapterTile(data: TitleContent, i: Int) {
    val tv = wp.isTv
    val part = data.parts[i]
    PartStill(data, i)
    Column(Modifier.padding(start = 4.dp, top = if (tv) 18.dp else 10.dp, bottom = 8.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 7.dp else 4.dp)) {
        WpText(data.partName + " " + (i + 1) + notesCaption(part.notes), if (tv) 25f else 14f,
            if (data.current == i) gold else wp.colors.text2, weight = FontWeight.Medium)
        WpText(part.name, if (tv) 34f else if (view.split) 21f else 18f, ink, weight = FontWeight.SemiBold)
    }
}

@Composable
private fun SectionName(label: String, modifier: Modifier = Modifier, open: (() -> Unit)? = null) {
    val tv = wp.isTv
    Row(modifier.heightIn(min = if (tv) 76.dp else 46.dp)
        .then(if (open == null) Modifier else Modifier.action(label, click = open))
        .padding(end = 12.dp), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 6.dp)) {
        WpText(label, if (tv) 41f else if (view.split) 28f else 23f,
            ink, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        if (open != null) WpIconView(WpIcons.chevronRight, if (tv) 29f else 20f, wp.colors.text2)
    }
}

@Composable
private fun PartStill(data: TitleContent, index: Int, simple: Boolean = false) {
    val tv = wp.isTv
    val part = data.parts[index]
    val current = index == data.current
    val corners = RoundedCornerShape(if (tv) 18.dp else 12.dp)
    val left = data.partMinutesLeft(index)
    val tint = Color.White
    val icon = when {
        part.completed -> WpIcons.circleCheck
        data.audio -> WpIcons.play
        current -> WpIcons.bookmark
        else -> WpIcons.bookOpen
    }
    Box(Modifier.fillMaxWidth().aspectRatio(16f / 9).clip(corners)
        .border(1.dp, tint.copy(.16f), corners), Alignment.BottomStart) {
        JacketDetail(data, index)
        Spacer(Modifier.matchParentSize().background(Brush.verticalGradient(
            .30f to Color.Transparent, 1f to Color.Black.copy(.87f))))
        Row(Modifier.padding(if (tv) 21.dp else 12.dp),
            horizontalArrangement = Arrangement.spacedBy(if (tv) 11.dp else 6.dp), verticalAlignment = Alignment.CenterVertically) {
            WpIconView(icon, if (tv) 26f else 17f, tint)
            if (left != null && !simple) {
                val portion = 1f - left.toFloat() / part.minutes
                Box(Modifier.width(if (tv) 82.dp else 41.dp).height(if (tv) 7.dp else 4.dp)
                    .background(tint.copy(.4f), pill).semantics { progressBarRangeInfo = ProgressBarRangeInfo(portion, 0f..1f) }) {
                    Spacer(Modifier.fillMaxWidth(portion).fillMaxHeight().background(tint, pill))
                }
            }
            if (!simple) WpText(durationText(left ?: part.minutes), if (tv) 25f else 14f, tint, weight = FontWeight.Medium)
        }
    }
}

@Composable
private fun PartsShelf(c: Conversation, data: TitleContent, target: Modifier, heading: FocusRequester) {
    val tv = wp.isTv
    val gap = if (tv) 24.dp else if (view.split) 18.dp else 12.dp
    val visible = when { view.wide -> 4; view.split || view.short -> 3; else -> 2 }
    // Allow for the focus spring at either clipped edge of the shelf.
    val overscan = if (tv) 22.dp else 10.dp
    val available = view.w.dp - titleInset * 2
    val width = if (view.w < 500) available * .69f else ((available - gap * (visible - 1)) / visible).coerceAtMost(415.dp)
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    val end = with(density) { ((width + gap) * ((data.current ?: 0) + 1) - gap - available).roundToPx() }
    LaunchedEffect(end) { scroll.scrollTo(end.coerceAtLeast(0)) }
    val first = remember { FocusRequester() }
    val anchor = if (tv) target.focusProperties { down = first } else target
    Column(Modifier.padding(bottom = if (tv) 38.dp else 12.dp)) {
        Row(Modifier.fillMaxWidth().padding(horizontal = titleInset), verticalAlignment = Alignment.CenterVertically) {
            SectionName(data.contents, anchor) { c.journey.detailSection = 1 }
            Spacer(Modifier.weight(1f))
            ShelfArrows(data.contents, scroll, width + gap, overscan)
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = titleInset - overscan)
            .horizontalScroll(scroll).padding(horizontal = overscan, vertical = if (tv) 17.dp else gap * .78f),
            horizontalArrangement = Arrangement.spacedBy(gap)) {
            data.parts.forEachIndexed { i, part ->
                val route = if (!tv) Modifier else Modifier.focusProperties { up = heading }
                    .then(if (i == (data.current ?: 0)) Modifier.focusRequester(first) else Modifier)
                val radius = RoundedCornerShape(if (tv) 18.dp else 12.dp)
                Column(Modifier.width(width).then(route).action(part.name, radius) { c.selectPart(data, i) }) {
                    ChapterTile(data, i)
                }
            }
        }
    }
}

@Composable
internal fun TitleShelves(c: Conversation, data: TitleContent, target: Modifier, below: FocusRequester) {
    val j = c.journey
    val tv = wp.isTv
    val edge = Modifier.padding(horizontal = titleInset)
    Spacer(Modifier.height(if (tv) 19.dp else titleGap))
    if (data.parts.isNotEmpty()) PartsShelf(c, data, target, below)
    val detail = data.edition ?: return
    val record = detail.about
    val series = detail.series
    Column(Modifier.fillMaxWidth().then(edge), verticalArrangement = Arrangement.spacedBy(titleGap * .62f)) {
        if (data.canRecap) {
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(gap)) {
                ShelfLink("Catch me up", WpIcons.history) { c.open(Topic.RECAP) }
                ShelfLink("Notes & highlights", WpIcons.notebookPen) { c.visit(BOOKMARKS) }
            }
        }
        Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
        if (series != null) {
            SectionName(series.name, if (data.parts.isEmpty()) target else Modifier) { c.visit(SERIES) }
            series.books.filter { it.id != detail.book.id }.forEach { other ->
                Row(Modifier.action(other.title, shape) {
                    j.book = other.id.toInt()
                    j.detailSection = 0
                    c.visit(DETAIL)
                }.padding(6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
                    Jacket(other.id.toInt(), if (tv) 138 else 86)
                    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        WpText("Book " + other.number?.toInt(), meta, gold)
                        WpText(other.title, if (tv) 43f else 25f, ink, book = true)
                        WpText(listOfNotNull(other.author,other.year).joinToString("   ·   "), meta, wp.colors.text2)
                    }
                }
            }
        }
        SectionName("Information")
        val items = listOfNotNull(
            record?.writers?.joinToString()?.takeIf { it.isNotBlank() }?.let { "Author" to it },
            record?.genres?.joinToString()?.takeIf { it.isNotBlank() }?.let { "Genre" to it },
            record?.year?.let { "Published" to it.toString() },
            record?.language?.let { "Language" to if (it == "en") "English" else it },
            record?.pages?.let { "Pages" to it.toString() },
            record?.words?.let { "Words" to it.toString().reversed().chunked(3).joinToString(",").reversed() },
            record?.isbn?.let { "ISBN" to it },
            "Format" to "EPUB", "Library" to detail.book.library
        )
        val columns = when { view.wide -> 4; view.split -> 3; else -> 2 }
        items.chunked(columns).forEach { row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                row.forEach { (field, value) ->
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        WpText(field, meta, wp.colors.text2)
                        WpText(value, bodySize, ink, weight = FontWeight.Medium)
                    }
                }
                repeat(columns - row.size) { Spacer(Modifier.weight(1f)) }
            }
        }
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(gap)) {
            val author = data.subtitle
            if (author != null) Box(if (series == null && data.parts.isEmpty()) target else Modifier) {
                ShelfLink("About " + author, WpIcons.userRound) { c.visit(AUTHOR) }
            }
            ShelfLink("Editions", WpIcons.library) { c.visit(COPIES) }
        }
    }
}
