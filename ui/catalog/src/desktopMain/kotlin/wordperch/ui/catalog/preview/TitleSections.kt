package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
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
        people.forEachIndexed { i, person ->
            Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
            Row(Modifier.fillMaxWidth().action(person.name, shape) { c.study.show(StudyPage.BIO, i) }
                .heightIn(min = if (tv) 76.dp else 52.dp).padding(horizontal = 6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Column(Modifier.weight(1f)) {
                    WpText(person.name, bodySize, ink, weight = FontWeight.SemiBold)
                    WpText(person.role, meta, wp.colors.text2)
                }
                WpIconView(WpIcons.chevronRight, meta + 4, dim)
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
        val bound = when { spread -> 1620.dp; tv -> 1240.dp; else -> 836.dp }
        Column(Modifier.widthIn(max = bound).fillMaxWidth()
            .verticalScroll(scroll).padding(top = titleGap, bottom = titleGap + view.bottom.dp)) {
            if (!showingParts) BookDiscoveries(c, data)
            else data.parts.forEachIndexed { i, part ->
                val current = i == data.current
                val focus = current || (data.current == null && i == 0)
                Row(Modifier.fillMaxWidth().action(part.name, shape, initial = focus) { c.selectPart(data, i) }
                    .background(if (current) gold.copy(.095f) else Color.Transparent, shape)
                    .heightIn(min = if (tv) 95.dp else 64.dp).padding(horizontal = if (tv) 27.dp else 13.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
                    WpText((i + 1).toString().padStart(2, '0'), meta, if (current) gold else dim)
                    Column(Modifier.weight(1f).padding(vertical = 8.dp)) {
                        WpText(part.name, if (tv) 35f else 20f, if (current) gold else ink, book = true)
                        val noteCount = when (part.notes) { 0 -> null; 1 -> "1 note"; else -> "${part.notes} notes" }
                        val status = if (!current) null else if (data.audio) "Selected" else "Your place"
                        val context = listOfNotNull(status, noteCount)
                        if (context.isNotEmpty()) WpText(context.joinToString("  ·  "), meta, if (current) gold else wp.colors.text2)
                    }
                    WpText(durationText(part.minutes), meta, wp.colors.text2)
                    WpIconView(if (part.completed) WpIcons.circleCheck else WpIcons.chevronRight, meta + 4, dim)
                }
            }
        }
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
private fun PartsShelf(c: Conversation, data: TitleContent, target: Modifier) {
    val tv = wp.isTv
    val gap = if (tv) 24.dp else if (view.split) 18.dp else 12.dp
    val visible = when { view.wide -> 4; view.split || view.short -> 3; else -> 2 }
    val width = ((view.w.dp - titleInset * 2 - gap * (visible - 1)) / visible).coerceAtMost(415.dp)
    val scroll = rememberScrollState()
    val density = LocalDensity.current
    val stride = with(density) { (width + gap).roundToPx() }
    LaunchedEffect(data.current, stride) {
        scroll.scrollTo(stride * ((data.current ?: 0) - visible + 1).coerceAtLeast(0))
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = titleInset), verticalAlignment = Alignment.CenterVertically) {
        SectionName(data.contents, target) { c.journey.detailSection = 1 }
        Spacer(Modifier.weight(1f))
        ShelfArrows(data.contents, scroll, width + gap, 10.dp)
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = titleInset - 10.dp)
        .horizontalScroll(scroll).padding(horizontal = 10.dp, vertical = if (tv) 9.dp else gap * .78f),
        horizontalArrangement = Arrangement.spacedBy(gap)) {
        data.parts.forEachIndexed { i, part ->
            val selected = data.current == i
            val accent = if (selected) gold else wp.colors.text2
            val compact = width < 218.dp
            val corner = RoundedCornerShape(if (tv) 25.dp else 17.dp)
            val tint = if (selected) gold else ink
            val wash = Brush.linearGradient(listOf(tint.copy(if (selected) .22f else .103f), ink.copy(.043f)))
            Column(Modifier.width(width).action(part.name, corner) { c.selectPart(data, i) }
                .background(wash, corner).border(1.dp, if (selected) gold.copy(.42f) else hairline, corner)
                .padding(horizontal = if (tv) 25.dp else if (compact) 11.dp else 18.dp, vertical = if (tv) 18.dp else 16.dp),
                verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 7.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    val label = data.partName + " " + (i + 1) + if (tv) "   ·   " + durationText(part.minutes) else ""
                    WpText(label, if (tv) 25f else 14f, accent, Modifier.weight(1f), FontWeight.Medium)
                    when {
                        selected -> WpIconView(if (data.audio) WpIcons.audioLines else WpIcons.bookmark, if (tv) 27f else 17f, gold)
                        part.completed -> WpIconView(WpIcons.circleCheck, if (tv) 27f else 17f, dim)
                    }
                }
                WpText(part.name, if (tv) 37f else if (compact) 18f else if (view.split) 24f else 21f, ink, book = true, maxLines = 1)
                if (!tv) {
                    val note = when (part.notes) { 0 -> ""; 1 -> "  ·  1 note"; else -> "  ·  ${part.notes} notes" }
                    WpText(durationText(part.minutes) + note, if (compact) 13f else 14f, wp.colors.text2)
                }
            }
        }
    }
}

@Composable
internal fun TitleShelves(c: Conversation, data: TitleContent, below: FocusRequester, above: FocusRequester) {
    val j = c.journey
    val tv = wp.isTv
    val edge = Modifier.padding(horizontal = titleInset)
    val target = Modifier.focusRequester(below).then(if (tv) Modifier.focusProperties { up = above } else Modifier)
    Spacer(Modifier.height(if (tv) 19.dp else titleGap))
    if (data.parts.isNotEmpty()) PartsShelf(c, data, target)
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
