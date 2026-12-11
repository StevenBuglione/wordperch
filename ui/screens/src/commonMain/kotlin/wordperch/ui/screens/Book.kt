package wordperch.ui.screens

import androidx.compose.runtime.rememberCoroutineScope
import kotlinx.coroutines.launch
import androidx.compose.ui.unit.Dp
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.client.DisplayBookDetail
import wordperch.client.SectionInfo
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCard
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIconButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpProgressLine
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap

@Composable
fun BookScreen(model: AppModel, route: Route.Book) {
    val client = model.client ?: return
    val detail = rememberLoad(route.id, client) { if (model.isTv) client.displayDetail(route.id) else client.bookDetail(route.id) }
    Backdrop(model, route.id)
    when (val st = detail.state) {
        Load.Loading -> Column(Modifier.fillMaxSize().padding(top = pageTop())) { Skeletons(4) }
        is Load.Failed -> Column(Modifier.fillMaxSize()) {
            BackButton(model, Modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 8.dp))
            Failed(model, st, detail.retry, Modifier.fillMaxWidth())
        }
        is Load.Ready -> Box(Modifier.fillMaxSize()) {
            when {
                wp.isTv -> TvBook(model, st.value, detail.retry)
                wp.isPhone -> PhoneBook(model, st.value, detail.retry)
                else -> TabletBook(model, st.value, detail.retry)
            }
            if (model.bookMenu == route.id) BookMenu(model, route.id, st.value.book.title, { model.bookMenu = null }, detail.refresh)
        }
    }
}

/** The chapters around the reader's place: two before the current one, then onward. */
private fun window(detail: DisplayBookDetail): List<SectionInfo> {
    val chapters = detail.sections.filter { it.chapter != null }
    val current = detail.book.chapter ?: return chapters
    val at = chapters.indexOfFirst { it.chapter == current }.coerceAtLeast(0)
    return chapters.drop((at - 2).coerceAtLeast(0))
}

private fun byline(detail: DisplayBookDetail): String? {
    val author = detail.book.author ?: detail.about?.writers?.firstOrNull() ?: return null
    return listOfNotNull("By $author", seriesLine(detail)).joinToString(" · ")
}

/** "Science fiction, 1965. 48 chapters, about 14 hours." */
private fun facts(detail: DisplayBookDetail): String? {
    val about = detail.about
    val kind = listOfNotNull(about?.genres?.firstOrNull()?.replaceFirstChar(Char::uppercaseChar), about?.year?.toString()).joinToString(", ")
    val chapters = detail.book.chapters ?: detail.sections.count { it.chapter != null }.takeIf { it > 0 }
    val hours = detail.book.minutes?.let { m -> if (m < 90) "about $m minutes" else "about ${(m + 30) / 60} hours" }
    val length = listOfNotNull(chapters?.let { "$it chapters" }, hours).joinToString(", ")
    return listOf(kind, length).filter { it.isNotEmpty() }.joinToString(". ").takeIf { it.isNotEmpty() }?.plus(".")
}

/** Whether to show "Before you begin": a book the reader can open and hasn't started. */
private fun beforeYouBegin(detail: DisplayBookDetail) = detail.canRead && detail.book.progressPercent <= 0 && detail.sections.any { it.minutes > 0 }

/** What a reader wants to know before starting, as the prototype lays it out: its length, its chapters, and X-Ray. */
@Composable
private fun BeforeYouBegin(detail: DisplayBookDetail, modifier: Modifier = Modifier, compact: Boolean = false) {
    val c = wp.colors
    val tv = wp.isTv
    val total = detail.book.minutes ?: detail.sections.sumOf { it.minutes }
    val chapters = detail.sections.filter { it.chapter != null }
    val longest = chapters.maxOfOrNull { it.minutes } ?: 0
    fun span(m: Int) = if (m < 60) "$m min" else if (m < 90) "1 h" else "${(m + 30) / 60} h"
    val stats = listOfNotNull(
        span(total) to "at your pace",
        chapters.size.takeIf { it > 0 }?.let { "$it chapters" to (if (longest > 0) "the longest takes ${span(longest)}" else "") },
        ("X-Ray" to "spoiler-safe").takeIf { compact },
    )
    // Beside the cover on a tablet or TV, the facts sit in one quiet row so the buttons stay in view.
    if (compact) {
        Row(modifier, horizontalArrangement = Arrangement.spacedBy(if (tv) 48.dp else 28.dp)) {
            stats.forEach { (big, small) ->
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText(big, if (tv) 26f else 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    WpText(small, if (tv) 18f else 12f, c.text3, maxLines = 1)
                }
            }
        }
        return
    }
    Column(modifier.clip(RoundedCornerShape(if (tv) 22.dp else 16.dp)).background(c.fill2).padding(if (tv) 26.dp else 16.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 40.dp else 18.dp)) {
            stats.forEach { (big, small) ->
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    WpText(big, if (tv) 30f else 17f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                    if (small.isNotEmpty()) WpText(small, if (tv) 20f else 12f, c.text3, maxLines = 1)
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText("X-Ray stays spoiler-safe", if (tv) 24f else 15f, c.text1, weight = FontWeight.Medium)
            WpText("People and places show only up to where you are. Ask answers the same way.", if (tv) 20f else 13f, c.text3, maxLines = 2)
        }
    }
}

private fun progress(detail: DisplayBookDetail): String? {
    val b = detail.book
    if (b.progressPercent <= 0) return null
    val left = positionCaption(b)?.substringAfter(", ", "")?.takeIf { it.startsWith("about") }
    return listOfNotNull("${b.progressPercent}% read", left).joinToString(", ")
}

private fun resumeLabel(detail: DisplayBookDetail): String = when {
    !detail.canRead -> "Can't open"
    detail.book.progressPercent <= 0 -> "Start reading"
    detail.book.chapter != null -> "Resume Chapter ${detail.book.chapter}"
    else -> "Continue reading"
}

@Composable
private fun BackButton(model: AppModel, modifier: Modifier = Modifier, label: String? = null) {
    val c = wp.colors
    val i = rememberInteraction()
    if (label == null) {
        Box(
            modifier.semantics { contentDescription = "Back" }.wpTap(i, { model.back() }).size(40.dp).clip(CircleShape).background(c.control),
            contentAlignment = Alignment.Center,
        ) { WpIconView(WpIcons.chevronLeft, 22f, c.text1) }
    } else {
        Row(
            modifier.semantics { contentDescription = "Back to $label" }.wpTap(i, { model.back() }).clip(CircleShape)
                .background(if (i.focused) c.selected else Color.Transparent).padding(8.dp),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            WpIconView(WpIcons.chevronLeft, 20f, c.text1)
            WpText(label, 15f, c.text1, weight = FontWeight.Medium)
        }
    }
}

/** Notes in the whole book: the chapter counts cover all of them, the list only the latest. */
private fun noteCount(detail: DisplayBookDetail) = maxOf(detail.notes.size, detail.sections.sumOf { it.notes })

/** How many chapters the book has, or null before it has been opened: the server reads chapters from the prepared copy. */
private fun chapterCount(detail: DisplayBookDetail): Int? =
    detail.book.chapters ?: detail.sections.count { it.chapter != null }.takeIf { it > 0 }

@Composable
private fun NoChapters(modifier: Modifier = Modifier) {
    WpText("The chapters appear here after the book is first opened.", if (wp.isTv) 24f else 15f, wp.colors.text3, modifier)
}

/** "Book 2 of 13 in Discworld", when the book is one of a series on the reader's server. */
private fun seriesLine(detail: DisplayBookDetail): String? {
    val series = detail.series ?: return null
    val at = series.books.indexOfFirst { it.id == detail.book.id }.takeIf { it >= 0 } ?: return null
    val number = series.number?.let { formatNumber(it) } ?: "${at + 1}"
    return "Book $number of ${series.books.size} in ${series.name}"
}

/** The other books of the book's series, in order, with this one marked, and a way to the series' page. */
@Composable
private fun BookSeriesStrip(model: AppModel, detail: DisplayBookDetail, modifier: Modifier = Modifier, inset: Dp) {
    val series = detail.series ?: return
    val tv = wp.isTv
    Column(modifier, verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
        Row(Modifier.fillMaxWidth().padding(start = inset, end = inset), verticalAlignment = Alignment.CenterVertically) {
            WpText("${series.name}, ${series.books.size} books", if (tv) 26f else 15f, wp.colors.text2, Modifier.weight(1f), weight = FontWeight.SemiBold, maxLines = 1)
            WpButton("See series", { model.open(Route.Shelf("series", series.id, series.name)) }, kind = ButtonKind.SECONDARY, compact = true)
        }
        BookStrip(model, series.books, numbered = true, current = detail.book.id, inset = inset)
    }
}

/** The tabs under a book: its chapters, the reader's notebook and the details. */
@Composable
private fun BookTabs(detail: DisplayBookDetail, selected: Int, onSelect: (Int) -> Unit, details: Boolean) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpChip("Chapters", selected == 0, { onSelect(0) }, count = chapterCount(detail))
        WpChip("Notebook", selected == 1, { onSelect(1) }, count = noteCount(detail))
        if (details && detail.about != null) WpChip("Details", selected == 2, { onSelect(2) })
    }
}

private fun lastChapter(detail: DisplayBookDetail, s: SectionInfo) = detail.book.chapter?.let { (s.chapter ?: 0) < it } ?: false
private fun isCurrent(detail: DisplayBookDetail, s: SectionInfo) = s.chapter != null && s.chapter == detail.book.chapter
private fun reached(detail: DisplayBookDetail, s: SectionInfo) = lastChapter(detail, s) || isCurrent(detail, s)

/** The share of the current chapter read, from the book's progress and the chapter lengths. */
private fun chapterFraction(detail: DisplayBookDetail): Float {
    val total = detail.sections.sumOf { it.length.toLong() }.takeIf { it > 0 } ?: return 0f
    var before = 0L
    val current = detail.sections.firstOrNull { isCurrent(detail, it) } ?: return 0f
    for (s in detail.sections) { if (s == current) break; before += s.length }
    val read = total * detail.book.progressPercent / 100 - before
    return (read.toFloat() / current.length.coerceAtLeast(1)).coerceIn(0f, 1f)
}

@Composable
private fun NotesCount(count: Int, color: Color) {
    if (count <= 0) return
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.notebookPen, 13f, color)
        WpText(count.toString(), 13f, color)
    }
}

@Composable
private fun PhoneBook(model: AppModel, detail: DisplayBookDetail, reload: () -> Unit) {
    val c = wp.colors
    val book = detail.book
    var tab by remember { mutableIntStateOf(0) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 48.dp)) {
        Box(Modifier.fillMaxWidth().height(232.dp)) {
            BackButton(model, Modifier.padding(start = 20.dp, top = 5.dp))
            WpCover(book.title, Modifier.align(Alignment.TopCenter).padding(top = 22.dp), dimensions = DpSize(140.dp, 210.dp), radius = 6.dp, lifted = true) {
                CoverArt(model, book.id)
            }
        }
        Column(Modifier.fillMaxWidth().padding(top = 18.dp, start = 20.dp, end = 20.dp), horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            if (beforeYouBegin(detail)) WpText("Before you begin", 13f, c.text3, weight = FontWeight.SemiBold)
            WpText(book.title, 40f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Medium, book = true, maxLines = 2, lineHeight = 1f,
                letterSpacing = -1f, align = TextAlign.Center)
            (book.author ?: detail.about?.writers?.firstOrNull())?.let { WpText(it, 15f, c.textOnArt, weight = FontWeight.Medium, maxLines = 1) }
            progress(detail)?.let { WpProgressLine(book.progressPercent / 100f, it, track = 80f, size = 13f, color = c.text3Soft) }
        }
        if (beforeYouBegin(detail)) BeforeYouBegin(detail, Modifier.fillMaxWidth().padding(top = 24.dp, start = 20.dp, end = 20.dp))
        Row(Modifier.fillMaxWidth().padding(top = if (beforeYouBegin(detail)) 16.dp else 35.dp, start = 20.dp, end = 20.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpButton(resumeLabel(detail), { model.open(Route.Reader(book.id, book.title)) }, Modifier.weight(1f), icon = WpIcons.play,
                lifted = true, enabled = detail.canRead)
            if (detail.canRead) WpIconButton(WpIcons.headphones, "Listen", { model.listen(book.id, book.title) })
            WpIconButton(WpIcons.ellipsis, "More", { model.bookMenu = book.id })
            if (book.progressPercent > 0 && detail.canRead) {
                WpIconButton(WpIcons.rotateCcw, "Start over", { model.startOver(book.id, book.title, firstHref(detail)) })
            }
        }
        BookSeriesStrip(model, detail, Modifier.padding(top = 24.dp), inset = 20.dp)
        Box(Modifier.padding(top = 20.dp, start = 20.dp)) { BookTabs(detail, tab, { tab = it }, details = true) }
        Column(Modifier.padding(top = 18.dp, start = 20.dp, end = 20.dp)) {
            when (tab) {
                0 -> window(detail).ifEmpty { NoChapters(); emptyList() }.forEach { s -> ChapterRow(model, detail, s) }
                1 -> BookNotes(detail)
                else -> AboutText(detail)
            }
        }
        PluginSlot(model, "book_detail", book.id, Modifier.padding(20.dp).widthIn(max = 720.dp))
    }
}

private fun firstHref(detail: DisplayBookDetail) = detail.sections.firstOrNull { it.chapter != null }?.href ?: detail.sections.firstOrNull()?.href

@Composable
private fun ChapterRow(model: AppModel, detail: DisplayBookDetail, s: SectionInfo) {
    val c = wp.colors
    val i = rememberInteraction()
    val current = isCurrent(detail, s)
    val ink = if (reached(detail, s)) c.text1 else c.text4
    Row(
        Modifier.fillMaxWidth().height(56.dp).wpTap(i, { model.open(Route.Reader(detail.book.id, detail.book.title, s.href)) }, role = Role.Button)
            .clip(RoundedCornerShape(12.dp)).background(if (current) c.glassControl else Color.Transparent).padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WpText("Chapter ${s.chapter}", 16f, ink, weight = FontWeight.SemiBold, maxLines = 1)
        Spacer(Modifier.weight(1f))
        NotesCount(s.notes, c.text3Soft)
        if (current) WpProgressLine(chapterFraction(detail), "", track = 44f, gap = 0f, size = 1f)
        WpText("${s.minutes} min", 13f, c.text4, maxLines = 1)
    }
}

@Composable
private fun BookNotes(detail: DisplayBookDetail) {
    if (detail.notes.isEmpty()) {
        WpText("Notes you keep while reading this book gather here.", if (wp.isTv) 24f else 15f, wp.colors.text3)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) { detail.notes.forEach { NoteQuote(it, Modifier.widthIn(max = 760.dp)) } }
}

@Composable
private fun AboutText(detail: DisplayBookDetail) {
    val tv = wp.isTv
    val about = detail.about
    val text = about?.summary ?: "Your library has no description of this book."
    Column(verticalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 16.dp)) {
        WpText(text, if (tv) 26f else 16f, wp.colors.textOnArt, Modifier.widthIn(max = 760.dp), lineHeight = 1.5f)
        // What Kavita read from the book's own file.
        val facts = listOfNotNull(
            about?.writers?.takeIf { it.isNotEmpty() }?.let { (if (it.size == 1) "Author" else "Authors") to it.joinToString(", ") },
            seriesLine(detail)?.let { "Series" to it.removePrefix("Book ") },
            about?.year?.let { "Published" to it.toString() },
            about?.genres?.takeIf { it.isNotEmpty() }?.let { "Genres" to it.joinToString(", ") },
            about?.language?.let { "Language" to languageName(it) },
            about?.pages?.let { "Pages" to it.toString() },
            about?.words?.let { "Words" to (if (it >= 1000) "${(it + 500) / 1000}k" else it.toString()) },
            about?.isbn?.let { "ISBN" to it },
        )
        Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp)) {
            for ((label, value) in facts) {
                Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    WpText(label, if (tv) 22f else 14f, wp.colors.text3, Modifier.width(if (tv) 200.dp else 110.dp))
                    WpText(value, if (tv) 22f else 14f, wp.colors.text1, Modifier.weight(1f), maxLines = 2)
                }
            }
        }
    }
}

/** "en" as "English"; a code this list doesn't know stays as it is. */
private fun languageName(code: String): String = mapOf(
    "en" to "English", "fr" to "French", "de" to "German", "es" to "Spanish", "it" to "Italian", "pt" to "Portuguese", "nl" to "Dutch",
    "ja" to "Japanese", "zh" to "Chinese", "ru" to "Russian", "la" to "Latin", "el" to "Greek", "sv" to "Swedish", "pl" to "Polish",
)[code.lowercase().substringBefore('-')] ?: code

@Composable
private fun TabletBook(model: AppModel, detail: DisplayBookDetail, reload: () -> Unit) {
    val c = wp.colors
    val book = detail.book
    var tab by remember { mutableIntStateOf(0) }
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 48.dp)) {
        Box(Modifier.fillMaxWidth().height(466.dp)) {
            BackButton(model, Modifier.padding(start = 40.dp, top = 16.dp), label = model.backLabel)
            WpCover(book.title, Modifier.align(Alignment.TopEnd).padding(top = 48.dp, end = 40.dp), dimensions = DpSize(250.dp, 375.dp), radius = 11.dp,
                lifted = true) { CoverArt(model, book.id) }
            Column(Modifier.padding(start = 40.dp, top = 78.dp).width(600.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (beforeYouBegin(detail)) WpText("Before you begin", 14f, c.text3, weight = FontWeight.SemiBold)
                WpText(book.title, 66f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Medium, book = true, maxLines = 2, lineHeight = 1f,
                    letterSpacing = -2f)
                byline(detail)?.let { WpText(it, 19f, c.text1, weight = FontWeight.Medium, maxLines = 1) }
                facts(detail)?.let { WpText(it, 15f, c.text3Soft, maxLines = 1) }
                detail.about?.summary?.let { WpText(it, 16f, c.textOnArt, Modifier.width(520.dp), maxLines = if (beforeYouBegin(detail)) 3 else 4, lineHeight = 1.5f) }
                if (beforeYouBegin(detail)) BeforeYouBegin(detail, Modifier.padding(top = 4.dp), compact = true)
                Row(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(resumeLabel(detail), { model.open(Route.Reader(book.id, book.title)) }, icon = WpIcons.play, lifted = true, enabled = detail.canRead)
                    if (detail.canRead) WpButton("Listen", { model.listen(book.id, book.title) }, kind = ButtonKind.SECONDARY, icon = WpIcons.headphones)
                    if (book.progressPercent > 0 && detail.canRead) {
                        WpButton("Start over", { model.startOver(book.id, book.title, firstHref(detail)) }, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw)
                    }
                    WpIconButton(WpIcons.ellipsis, "More", { model.bookMenu = book.id })
                }
                progress(detail)?.let { WpProgressLine(book.progressPercent / 100f, it, track = 110f, gap = 12f, size = 13f, color = c.text3Soft) }
            }
        }
        BookSeriesStrip(model, detail, Modifier.padding(top = 28.dp), inset = 40.dp)
        Box(Modifier.padding(top = 32.dp, start = 40.dp)) { BookTabs(detail, tab, { tab = it }, details = true) }
        Box(Modifier.padding(top = 22.dp)) {
            when (tab) {
                0 -> ChapterCards(model, detail)
                1 -> Box(Modifier.padding(horizontal = 40.dp)) { BookNotes(detail) }
                else -> Box(Modifier.padding(horizontal = 40.dp)) { AboutText(detail) }
            }
        }
        PluginSlot(model, "book_detail", book.id, Modifier.padding(40.dp).widthIn(max = 720.dp))
    }
}

/** Chapters as cards: a large number, notes, the time it takes, and the place in the current one. */
@Composable
private fun ChapterCards(model: AppModel, detail: DisplayBookDetail, first: FocusRequester? = null) {
    val tv = wp.isTv
    val margin = wp.sizes.spaceMarginX.dp
    if (window(detail).isEmpty()) return NoChapters(Modifier.padding(horizontal = margin))
    val list = rememberLazyListState()
    LazyRow(state = list, contentPadding = PaddingValues(horizontal = margin),
        horizontalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 14.dp)) {
        items(window(detail), key = { it.href }) { s ->
            val focus = if (first != null && isCurrent(detail, s)) Modifier.focusRequester(first) else Modifier
            ChapterCard(model, detail, s, focus)
        }
    }
}

@Composable
private fun ChapterCard(model: AppModel, detail: DisplayBookDetail, s: SectionInfo, modifier: Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val current = isCurrent(detail, s)
    val read = lastChapter(detail, s)
    val lit = tv && i.focused
    val fill = when { lit -> c.primary; current -> c.selected; read -> c.fill2; else -> c.fill1.copy(alpha = 0.03f) }
    val ink = if (lit) c.textOnPrimary else if (current || read) c.text1 else c.text4
    Column(
        modifier.wpTap(i, { model.open(Route.Reader(detail.book.id, detail.book.title, s.href)) })
            .width(if (tv) 360.dp else 180.dp).height(if (tv) 200.dp else 140.dp)
            .clip(RoundedCornerShape(14.dp)).background(fill).padding(if (tv) 22.dp else 16.dp),
        verticalArrangement = Arrangement.SpaceBetween,
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = if (tv) Alignment.Top else Alignment.CenterVertically) {
            WpText("${s.chapter}", if (tv) 72f else 38f, ink, weight = if (tv) FontWeight.Bold else FontWeight.SemiBold, lineHeight = if (tv) 1f else null,
                letterSpacing = if (tv) -2f else 0f)
            if (s.notes > 0) {
                val chip = if (lit) c.textOnPrimary.copy(alpha = 0.12f) else if (current || !tv) c.control else Color.Black.copy(alpha = 0.35f)
                Box(Modifier.clip(RoundedCornerShape(if (tv) 18.dp else 10.dp)).background(chip)
                    .padding(horizontal = if (tv) 12.dp else 8.dp, vertical = if (tv) 3.dp else 3.dp)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
                        if (tv) WpIconView(WpIcons.notebookPen, 20f, if (lit) c.textOnPrimary else c.text1)
                        WpText(if (s.notes == 1) "1 note" else "${s.notes} notes", if (tv) 24f else 12f, if (lit) c.textOnPrimary else c.text1, weight = FontWeight.SemiBold)
                    }
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 8.dp)) {
            WpText("${s.minutes} min", if (tv) 24f else 13f, ink, weight = FontWeight.SemiBold)
            if (current) {
                Box(Modifier.fillMaxWidth().height(if (tv) 6.dp else 4.dp).clip(RoundedCornerShape(3.dp)).background(c.trackOnArt)) {
                    Box(Modifier.fillMaxWidth(chapterFraction(detail)).height(if (tv) 6.dp else 4.dp).clip(RoundedCornerShape(3.dp)).background(c.position))
                }
            }
        }
    }
}

@Composable
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
private fun TvBook(model: AppModel, detail: DisplayBookDetail, reload: () -> Unit) {
    val c = wp.colors
    val book = detail.book
    val focus = remember { FocusRequester() }
    var tab by remember { mutableIntStateOf(0) }
    LaunchedEffect(Unit) { runCatching { focus.requestFocus() } }
    // Android TV's own scrolling pulls focus to a third of the way down, which pushed the title off the top; scroll only as
    // far as the focused control needs, so the page opens on its hero.
    val density = androidx.compose.ui.platform.LocalDensity.current
    val spec = remember(density) { with(density) { TvScrollSpec(60.dp.toPx(), 60.dp.toPx()) } }
    androidx.compose.runtime.CompositionLocalProvider(androidx.compose.foundation.gestures.LocalBringIntoViewSpec provides spec) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(bottom = 60.dp)) {
        Box(Modifier.fillMaxWidth().height(690.dp)) {
            WpCover(book.title, Modifier.align(Alignment.TopEnd).padding(top = 96.dp, end = 210.dp), dimensions = DpSize(360.dp, 512.dp), radius = 10.dp,
                lifted = true) { CoverArt(model, book.id) }
            Column(Modifier.padding(start = 90.dp, top = 96.dp).width(1100.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
                WpText(book.title, 120f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, book = true, maxLines = 1, lineHeight = 1f,
                    letterSpacing = -2f)
                byline(detail)?.let { WpText(it, 30f, c.textOnArt, weight = FontWeight.Medium, maxLines = 1) }
                facts(detail)?.let { WpText(it, 24f, c.text3, maxLines = 1) }
                detail.about?.summary?.let { WpText(it, 26f, c.text2, Modifier.width(760.dp), maxLines = if (beforeYouBegin(detail)) 3 else 4, lineHeight = 36f / 26f) }
                if (beforeYouBegin(detail)) BeforeYouBegin(detail, Modifier.padding(top = 4.dp), compact = true)
                Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    if (detail.canRead) {
                        WpButton(resumeLabel(detail), { model.open(Route.Reader(book.id, book.title)) }, Modifier.focusRequester(focus), icon = WpIcons.play, lifted = true)
                        WpButton("Listen", { model.listen(book.id, book.title) }, kind = ButtonKind.SECONDARY, icon = WpIcons.headphones)
                        if (book.progressPercent > 0) WpButton("Start over", { model.startOver(book.id, book.title, firstHref(detail)) }, kind = ButtonKind.SECONDARY,
                            icon = WpIcons.rotateCcw)
                        WpButton("More", { model.bookMenu = book.id }, kind = ButtonKind.SECONDARY, icon = WpIcons.ellipsis)
                    } else {
                        WpText("Your library account can't open books for reading. Ask the owner to allow downloads.", 24f, c.text3)
                    }
                }
                progress(detail)?.let { WpProgressLine(book.progressPercent / 100f, it, track = 220f, gap = 16f, size = 24f, color = c.text3) }
            }
        }
        Column(Modifier.padding(top = 22.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
            BookSeriesStrip(model, detail, inset = 90.dp)
            Row(Modifier.padding(start = 90.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                TvSection("Chapters", chapterCount(detail), tab == 0) { tab = 0 }
                TvSection("Notebook", noteCount(detail), tab == 1) { tab = 1 }
                if (detail.enrichments.isNotEmpty()) TvSection("Book guide", detail.enrichments.size, tab == 2) { tab = 2 }
            }
            when (tab) {
                0 -> ChapterCards(model, detail)
                1 -> Box(Modifier.padding(horizontal = 90.dp)) { BookNotes(detail) }
                else -> LazyRow(contentPadding = PaddingValues(horizontal = 90.dp), horizontalArrangement = Arrangement.spacedBy(28.dp)) {
                    items(detail.enrichments) { item ->
                        WpCard(Modifier.width(520.dp), label = item.category) {
                            WpText(item.title, 26f, c.text1, weight = FontWeight.SemiBold, maxLines = 2)
                            WpText(item.valueText, 26f, c.text2, book = true, maxLines = 6, lineHeight = 1.4f)
                        }
                    }
                }
            }
        }
        PluginSlot(model, "book_detail", book.id, Modifier.padding(90.dp).width(880.dp))
    }
    }
}

/** A section switch on TV: a pill that is lit when chosen and white when focused. */
@Composable
private fun TvSection(label: String, count: Int?, selected: Boolean, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val lit = i.focused
    Row(
        Modifier.wpTap(i, onClick, role = Role.Tab).height(56.dp).clip(RoundedCornerShape(28.dp))
            .background(if (lit) c.primary else if (selected) c.selected else Color.Transparent).padding(horizontal = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WpText(label, 26f, if (lit) c.textOnPrimary else if (selected) c.text1 else c.text3, weight = if (selected || lit) FontWeight.SemiBold else FontWeight.Medium)
        count?.let { WpText("$it", 24f, if (lit) c.textOnPrimary.copy(alpha = 0.6f) else c.text3, weight = FontWeight.SemiBold) }
    }
}

/** Opens the reader at the reader's place with Listen already playing. */
private fun AppModel.listen(id: String, title: String) {
    tourPanel = "listen"
    open(Route.Reader(id, title))
}
