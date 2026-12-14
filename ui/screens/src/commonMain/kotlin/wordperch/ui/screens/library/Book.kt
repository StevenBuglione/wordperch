package wordperch.ui.screens.library

import kotlinx.coroutines.launch
import wordperch.ui.screens.reader.minutesAt
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.client.DisplayBookDetail
import wordperch.client.SectionInfo
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.LocalGlass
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
import wordperch.ui.kit.rememberWpGlass
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlassSource
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.sizeLabel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.notebook.passageOf
import wordperch.ui.screens.reader.GlassCircle
import wordperch.ui.screens.reader.headingSize
import wordperch.ui.screens.phoneContentInsets
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.PluginSlot
import wordperch.ui.screens.setup.ReadingWay
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_back
import wordperch.ui.screens.resources.library_back_to
import wordperch.ui.screens.resources.library_book_about_hours
import wordperch.ui.screens.resources.library_book_about_minutes
import wordperch.ui.screens.resources.library_book_at_your_pace
import wordperch.ui.screens.resources.library_book_before_you_begin
import wordperch.ui.screens.resources.library_book_borrowed_until
import wordperch.ui.screens.resources.library_book_by
import wordperch.ui.screens.resources.library_book_cant_open
import wordperch.ui.screens.resources.library_book_cant_read
import wordperch.ui.screens.resources.library_book_chapters
import wordperch.ui.screens.resources.library_book_completed
import wordperch.ui.screens.resources.library_book_download_failed
import wordperch.ui.screens.resources.library_book_download_original
import wordperch.ui.screens.resources.library_book_fact_authors
import wordperch.ui.screens.resources.library_book_fact_genres
import wordperch.ui.screens.resources.library_book_fact_language
import wordperch.ui.screens.resources.library_book_fact_pages
import wordperch.ui.screens.resources.library_book_fact_published
import wordperch.ui.screens.resources.library_book_fact_series
import wordperch.ui.screens.resources.library_book_fact_words
import wordperch.ui.screens.resources.library_book_guide
import wordperch.ui.screens.resources.library_book_in_series
import wordperch.ui.screens.resources.library_book_in_series_short
import wordperch.ui.screens.resources.library_book_longest
import wordperch.ui.screens.resources.library_book_no_chapters
import wordperch.ui.screens.resources.library_book_no_description
import wordperch.ui.screens.resources.library_book_notebook
import wordperch.ui.screens.resources.library_book_notes_empty
import wordperch.ui.screens.resources.library_book_offline_size
import wordperch.ui.screens.resources.library_book_original_downloading
import wordperch.ui.screens.resources.library_book_original_file
import wordperch.ui.screens.resources.library_book_original_note
import wordperch.ui.screens.resources.library_book_read_without_server
import wordperch.ui.screens.resources.library_book_resume
import wordperch.ui.screens.resources.library_book_saving_percent
import wordperch.ui.screens.resources.library_book_series_books
import wordperch.ui.screens.resources.library_book_spoiler_safe
import wordperch.ui.screens.resources.library_book_words_thousands
import wordperch.ui.screens.resources.library_book_xray_note
import wordperch.ui.screens.resources.library_book_xray_safe
import wordperch.ui.screens.resources.library_chapter
import wordperch.ui.screens.resources.library_chapter_count
import wordperch.ui.screens.resources.library_details
import wordperch.ui.screens.resources.library_hours_short
import wordperch.ui.screens.resources.library_keep_on_device
import wordperch.ui.screens.resources.library_language_de
import wordperch.ui.screens.resources.library_language_el
import wordperch.ui.screens.resources.library_language_en
import wordperch.ui.screens.resources.library_language_es
import wordperch.ui.screens.resources.library_language_fr
import wordperch.ui.screens.resources.library_language_it
import wordperch.ui.screens.resources.library_language_ja
import wordperch.ui.screens.resources.library_language_la
import wordperch.ui.screens.resources.library_language_nl
import wordperch.ui.screens.resources.library_language_pl
import wordperch.ui.screens.resources.library_language_pt
import wordperch.ui.screens.resources.library_language_ru
import wordperch.ui.screens.resources.library_language_sv
import wordperch.ui.screens.resources.library_language_zh
import wordperch.ui.screens.resources.library_listen
import wordperch.ui.screens.resources.library_minutes_short
import wordperch.ui.screens.resources.library_more
import wordperch.ui.screens.resources.library_note_count
import wordperch.ui.screens.resources.library_percent_read
import wordperch.ui.screens.resources.library_removed_from_device
import wordperch.ui.screens.resources.library_see_series
import wordperch.ui.screens.resources.library_start
import wordperch.ui.screens.resources.library_unsent_place
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

@Composable
fun BookScreen(model: AppModel, route: Route.Book) {
    val client = model.client ?: return
    val detail = rememberLoad(route.id, client) { if (model.isTv) client.displayDetail(route.id) else client.bookDetail(route.id) }
    Backdrop(model, route.id)
    val st = detail.state
    Box(Modifier.fillMaxSize()) {
        Box(Modifier.fillMaxSize().phoneContentInsets()) {
            when (st) {
                Load.Loading -> LoadingBook(model, route)
                is Load.Failed -> Column(Modifier.fillMaxSize()) {
                    Box(Modifier.padding(start = wp.sizes.spaceMarginX.dp, top = 8.dp)) {
                        GlassCircle(WpIcons.chevronLeft, stringResource(Res.string.common_back), { model.back() })
                    }
                    Failed(model, st, detail.retry, Modifier.fillMaxWidth())
                }
                is Load.Ready -> when {
                    wp.isTv -> TvBook(model, st.value, detail.retry)
                    wp.isPhone -> PhoneBook(model, st.value, detail.retry)
                    else -> TabletBook(model, st.value, detail.retry)
                }
            }
        }
        if (st is Load.Ready && model.bookMenu == route.id) {
            BookMenu(model, route.id, st.value.book.title, { model.bookMenu = null }, detail.refresh)
        }
    }
}

private val phoneArt = DpSize(148.dp, 210.dp)
private val phoneWideArt = DpSize(136.dp, 194.dp)
private val tvArt = DpSize(360.dp, 512.dp)
private fun tabletArt(narrow: Boolean) = if (narrow) DpSize(180.dp, 256.dp) else DpSize(264.dp, 375.dp)

/** Give the moving artwork a target on the very first layout, even when the detail request
 * takes longer than the transition. Only metadata needs to wait for the network. */
@Composable
private fun LoadingBook(model: AppModel, route: Route.Book) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val phone = wp.isPhone
    val wide = phone && maxHeight < 540.dp && maxWidth > 520.dp
    val narrow = maxWidth < 900.dp
    val tv = wp.isTv
    val art = when {
        tv -> tvArt
        wide -> phoneWideArt
        phone -> phoneArt
        else -> tabletArt(narrow)
    }
    val wideStart = maxOf(78.dp, (maxWidth - art.width - 354.dp) / 2)
    val position = when {
        tv -> Modifier.align(Alignment.TopEnd).padding(top = 96.dp, end = 210.dp)
        wide -> Modifier.padding(start = wideStart, top = 16.dp)
        phone -> Modifier.align(Alignment.TopCenter).padding(top = 22.dp)
        else -> Modifier.align(Alignment.TopEnd).padding(top = 48.dp, end = 40.dp)
    }
    WpCover(route.title, position.bookMotion(model, route.id), dimensions = art,
        radius = if (phone) 6.dp else 11.dp, lifted = true) { CoverArt(model, route.id) }
    val text = when {
        tv -> Modifier.padding(start = 90.dp, end = art.width + 272.dp, top = 96.dp)
        wide -> Modifier.padding(start = wideStart + art.width + 24.dp, end = 28.dp, top = 28.dp)
        phone -> Modifier.padding(horizontal = 20.dp).padding(top = art.height + 40.dp)
        else -> Modifier.padding(start = 40.dp, end = art.width + 74.dp, top = 86.dp)
    }
    Column(text.fillMaxWidth(), horizontalAlignment = if (phone && !wide) Alignment.CenterHorizontally else Alignment.Start) {
        if (route.title.isNotBlank()) WpText(route.title, when { tv -> 86f; wide -> 34f; phone -> 40f; else -> if (narrow) 43f else 66f },
            wp.colors.text1, weight = FontWeight.Medium, book = true, maxLines = 2, lineHeight = 1f,
            align = if (phone && !wide) TextAlign.Center else TextAlign.Start)
        Spacer(Modifier.height(16.dp))
        Skeletons(2)
    }
    if (!tv) Box(Modifier.padding(horizontal = if (phone) 16.dp else 40.dp, vertical = if (phone) 6.dp else 16.dp)) {
        GlassCircle(WpIcons.chevronLeft, stringResource(Res.string.library_back_to, model.backLabel), { model.back() })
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
    return listOfNotNull(tr(Res.string.library_book_by, author), seriesLine(detail)).joinToString(" · ")
}

/** "Science fiction, 1965. 48 chapters, about 14 hours." */
@Composable
private fun facts(detail: DisplayBookDetail): String? {
    val about = detail.about
    val kind = listOfNotNull(about?.genres?.firstOrNull()?.replaceFirstChar(Char::uppercaseChar), about?.year?.toString()).joinToString(", ")
    val chapters = detail.book.chapters ?: detail.sections.count { it.chapter != null }.takeIf { it > 0 }
    val hours = detail.book.minutesAt()?.let { m ->
        if (m < 90) pluralStringResource(Res.plurals.library_book_about_minutes, m, m)
        else ((m + 30) / 60).let { pluralStringResource(Res.plurals.library_book_about_hours, it, it) }
    }
    val length = listOfNotNull(chapters?.let { pluralStringResource(Res.plurals.library_chapter_count, it, number(it)) }, hours).joinToString(", ")
    return listOf(kind, length).filter { it.isNotEmpty() }.joinToString(". ").takeIf { it.isNotEmpty() }?.plus(".")
}

/** Whether to show "Before you begin": a book the reader can open and hasn't started. */
private fun beforeYouBegin(detail: DisplayBookDetail) = detail.canRead && detail.book.progressPercent <= 0 && detail.sections.any { it.minutes > 0 }

/** What a reader wants to know before starting, as the prototype lays it out: its length, its chapters, and X-Ray. */
@Composable
private fun BeforeYouBegin(detail: DisplayBookDetail, modifier: Modifier = Modifier, compact: Boolean = false) {
    val c = wp.colors
    val tv = wp.isTv
    val total = detail.book.minutesAt() ?: detail.sections.sumOf { it.minutesAt() }
    val chapters = detail.sections.filter { it.chapter != null }
    val longest = chapters.maxOfOrNull { it.minutesAt() } ?: 0
    val minutes = Res.string.library_minutes_short
    val hours = Res.string.library_hours_short
    @Composable
    fun span(m: Int) = if (m < 60) stringResource(minutes, m) else if (m < 90) stringResource(hours, 1) else stringResource(hours, (m + 30) / 60)
    val stats = listOfNotNull(
        span(total) to stringResource(Res.string.library_book_at_your_pace),
        chapters.size.takeIf { it > 0 }?.let {
            pluralStringResource(Res.plurals.library_chapter_count, it, number(it)) to
                (if (longest > 0) stringResource(Res.string.library_book_longest, span(longest)) else "")
        },
        ("X-Ray" to stringResource(Res.string.library_book_spoiler_safe)).takeIf { compact },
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
            WpText(stringResource(Res.string.library_book_xray_safe), if (tv) 24f else 15f, c.text1, weight = FontWeight.Medium)
            WpText(stringResource(Res.string.library_book_xray_note), if (tv) 20f else 13f, c.text3, maxLines = 2)
        }
    }
}

private fun progress(detail: DisplayBookDetail): String? {
    val b = detail.book
    if (b.progressPercent <= 0) return null
    // The time left shows beside the share read when the reader's chapter is known, as on Home.
    val left = if (b.chapter != null) timeLeft(b) else null
    return listOfNotNull(tr(Res.string.library_percent_read, b.progressPercent), left).joinToString(", ")
}

private fun resumeLabel(model: AppModel, detail: DisplayBookDetail): String = when {
    !detail.canRead -> tr(Res.string.library_book_cant_open)
    detail.book.progressPercent <= 0 -> if (model.isTv) readLabel(model, detail.book) else tr(Res.string.library_start)
    else -> if (model.isTv) readLabel(model, detail.book) else tr(Res.string.library_book_resume)
}

/** Notes in the whole book: the chapter counts cover all of them, the list only the latest. */
private fun noteCount(detail: DisplayBookDetail) = maxOf(detail.notes.size, detail.sections.sumOf { it.notes })

/** How many chapters the book has, or null before it has been opened: the server reads chapters from the prepared copy. */
private fun chapterCount(detail: DisplayBookDetail): Int? =
    detail.book.chapters ?: detail.sections.count { it.chapter != null }.takeIf { it > 0 }

@Composable
private fun NoChapters(modifier: Modifier = Modifier) {
    WpText(stringResource(Res.string.library_book_no_chapters), if (wp.isTv) 24f else 15f, wp.colors.text3, modifier)
}

/** "Book 2 of 13 in Discworld", when the book is one of a series on the reader's server; [short] leaves out "Book". */
private fun seriesLine(detail: DisplayBookDetail, short: Boolean = false): String? {
    val series = detail.series ?: return null
    val at = series.books.indexOfFirst { it.id == detail.book.id }.takeIf { it >= 0 } ?: return null
    val number = series.number?.let { formatNumber(it) } ?: "${at + 1}"
    return tr(if (short) Res.string.library_book_in_series_short else Res.string.library_book_in_series, number, series.books.size, series.name)
}

/** The other books of the book's series, in order, with this one marked, and a way to the series' page. */
@Composable
private fun BookSeriesStrip(model: AppModel, detail: DisplayBookDetail, modifier: Modifier = Modifier, inset: Dp) {
    val series = detail.series ?: return
    val tv = wp.isTv
    Column(modifier, verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
        Row(Modifier.fillMaxWidth().padding(start = inset, end = inset), verticalAlignment = Alignment.CenterVertically) {
            WpText(pluralStringResource(Res.plurals.library_book_series_books, series.books.size, series.name, number(series.books.size)), if (tv) 26f else 15f, wp.colors.text2, Modifier.weight(1f), weight = FontWeight.SemiBold, maxLines = 1)
            WpButton(stringResource(Res.string.library_see_series), { model.open(Route.Shelf("series", series.id, series.name)) }, kind = ButtonKind.SECONDARY, compact = true)
        }
        BookStrip(model, series.books, numbered = true, current = detail.book.id, inset = inset)
    }
}

/** The tabs under a book: its chapters, the reader's notebook and the details. */
@Composable
private fun BookTabs(detail: DisplayBookDetail, selected: Int, onSelect: (Int) -> Unit, details: Boolean) {
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpChip(stringResource(Res.string.library_book_chapters), selected == 0, { onSelect(0) }, count = chapterCount(detail))
        WpChip(stringResource(Res.string.library_book_notebook), selected == 1, { onSelect(1) }, count = noteCount(detail))
        // Details also holds the original file to download, on every device but a TV (#124).
        if (details && (detail.about != null || !wp.isTv)) WpChip(stringResource(Res.string.library_details), selected == 2, { onSelect(2) })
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

/** Let the cover recede and hand off to a single-line title. Scroll never moves the back target. */
@Composable
private fun BookScroll(
    model: AppModel, detail: DisplayBookDetail,
    content: @Composable ColumnScope.(cover: Modifier, heading: Modifier, landscape: Boolean) -> Unit,
) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val landscape = wp.isPhone && maxHeight < 540.dp && maxWidth > 520.dp
    val scroll = rememberScrollState()
    val phone = wp.isPhone
    val still = wp.reduceMotion
    val c = wp.colors
    val glass = rememberWpGlass()
    val density = LocalDensity.current
    val titleY = with(density) { (when { landscape -> 32.dp; phone -> 250.dp; else -> 86.dp }).toPx() }
    val fade = with(density) { 48.dp.toPx() }
    var titleHeight by remember { mutableIntStateOf(0) }
    val titleThreshold = (titleY + titleHeight - fade * 1.4f).coerceAtLeast(fade / 3)
    val pastTitle by remember(scroll, titleThreshold) {
        derivedStateOf { scroll.value > titleThreshold }
    }
    val cover = if (still) Modifier else Modifier.graphicsLayer {
        val amount = (scroll.value / size.height.coerceAtLeast(1f)).coerceIn(0f, 1f)
        translationY = amount * size.height * 0.09f
        scaleX = 1f - amount * 0.09f
        scaleY = scaleX
        alpha = 1f - amount * amount
    }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().wpGlassSource(glass).verticalScroll(scroll)
            .padding(bottom = if (wp.isPhone) 30.dp else 48.dp)) {
            content(cover, Modifier.onSizeChanged { titleHeight = it.height }, landscape)
        }
        CompositionLocalProvider(LocalGlass provides glass) {
            Canvas(Modifier.fillMaxWidth().height(if (phone) 88.dp else 110.dp)) {
                // Continue into the safe insets so the top edge doesn't stop at a camera cutout.
                val bleed = 100.dp.toPx()
                val opacity = (scroll.value / fade).coerceIn(0f, 1f)
                if (opacity > 0f) drawRect(
                    Brush.verticalGradient(0f to c.canvas, 0.47f to c.canvas.copy(alpha = 0.94f),
                        1f to c.canvas.copy(alpha = 0f), endY = size.height),
                    topLeft = androidx.compose.ui.geometry.Offset(-bleed, -bleed),
                    size = androidx.compose.ui.geometry.Size(size.width + 2 * bleed, size.height + bleed),
                    alpha = opacity,
                )
            }
            Row(Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 40.dp, vertical = if (phone) 6.dp else 16.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                GlassCircle(WpIcons.chevronLeft, stringResource(Res.string.library_back_to, model.backLabel), { model.back() })
                WpText(detail.book.title, if (phone) 17f else 21f, c.text1,
                    Modifier.weight(1f).clearAndSetSemantics { }.graphicsLayer {
                        val shown = ((scroll.value - titleThreshold) / fade).coerceIn(0f, 1f)
                        alpha = shown
                        if (!still) translationY = (1f - shown) * 10.dp.toPx()
                    }, weight = FontWeight.SemiBold, maxLines = 1, align = TextAlign.Center)
                if (pastTitle) GlassCircle(WpIcons.ellipsis, stringResource(Res.string.library_more), { model.bookMenu = detail.book.id })
                else Spacer(Modifier.size(44.dp))
            }
        }
    }
}

@Composable
private fun PhoneBook(model: AppModel, detail: DisplayBookDetail, reload: () -> Unit) {
    val c = wp.colors
    val book = detail.book
    var tab by remember { mutableIntStateOf(0) }
    BookScroll(model, detail) { artwork, headingSize, landscape ->
        val first = beforeYouBegin(detail)
        val metadata: @Composable () -> Unit = {
            Column(horizontalAlignment = if (landscape) Alignment.Start else Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                if (first) WpText(stringResource(Res.string.library_book_before_you_begin), 13f, c.text3, weight = FontWeight.SemiBold)
                WpText(book.title, if (landscape) 34f else 40f, c.text1, headingSize.semantics { heading() },
                    weight = FontWeight.Medium, book = true, maxLines = 2, lineHeight = 1f,
                    letterSpacing = -1f, align = if (landscape) TextAlign.Start else TextAlign.Center)
                (book.author ?: detail.about?.writers?.firstOrNull())?.let { WpText(it, 15f, c.textOnArt, weight = FontWeight.Medium, maxLines = 1) }
                progress(detail)?.let { WpProgressLine(book.progressPercent / 100f, it, track = 80f, size = 13f, color = c.text3Soft) }
                LoanLine(detail, 13f)
            }
        }
        val actions: @Composable (Modifier) -> Unit = { modifier ->
            Row(modifier, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton(resumeLabel(model, detail), { model.open(Route.Reader(book.id, book.title)) },
                    Modifier.weight(1f), icon = wayIcon(model, book), lifted = true, enabled = detail.canRead)
                if (detail.canRead && ReadingWay.forBook(model, book.id) != "listen") {
                    WpIconButton(WpIcons.headphones, stringResource(Res.string.library_listen), { model.listen(book.id, book.title) })
                }
                WpIconButton(WpIcons.ellipsis, stringResource(Res.string.library_more), { model.bookMenu = book.id })
            }
        }
        if (tab != 0) {
            Row(Modifier.fillMaxWidth().padding(start = 76.dp, top = 10.dp, end = 18.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                WpCover(book.title, artwork.bookMotion(model, book.id), dimensions = DpSize(38.dp, 54.dp),
                    radius = 4.dp, onClick = { tab = 0 }) { CoverArt(model, book.id) }
                WpText(book.title, 20f, c.text1, headingSize.weight(1f), book = true, maxLines = 2)
                WpIconButton(WpIcons.ellipsis, stringResource(Res.string.library_more), { model.bookMenu = book.id })
            }
        } else if (landscape) {
            Row(Modifier.fillMaxWidth().padding(start = 78.dp, end = 28.dp, top = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(24.dp, Alignment.CenterHorizontally)) {
                WpCover(book.title, artwork.bookMotion(model, book.id), dimensions = phoneWideArt,
                    radius = 6.dp, lifted = true) { CoverArt(model, book.id) }
                Column(Modifier.widthIn(max = 430.dp).padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                    metadata()
                    actions(Modifier.widthIn(max = 380.dp).fillMaxWidth())
                }
            }
        } else {
            Column(Modifier.fillMaxWidth().padding(top = 22.dp, start = 20.dp, end = 20.dp),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(18.dp)) {
                WpCover(book.title, artwork.bookMotion(model, book.id), dimensions = phoneArt,
                    radius = 6.dp, lifted = true) { CoverArt(model, book.id) }
                metadata()
            }
        }
        if (first && tab == 0) BeforeYouBegin(detail, Modifier.fillMaxWidth().padding(top = 24.dp, start = 20.dp, end = 20.dp))
        if (!landscape && tab == 0) actions(Modifier.fillMaxWidth().padding(top = if (first) 16.dp else 24.dp, start = 20.dp, end = 20.dp))
        model.coverPositions.Sections(book.id) {
            if (tab == 0) BookSeriesStrip(model, detail, Modifier.padding(top = 24.dp), inset = 20.dp)
            Box(Modifier.padding(top = 20.dp, start = 20.dp)) { BookTabs(detail, tab, { tab = it }, details = true) }
            Column(Modifier.padding(top = 18.dp, start = 20.dp, end = 20.dp)) {
                when (tab) {
                    0 -> window(detail).ifEmpty { NoChapters(); emptyList() }.forEach { s -> ChapterRow(model, detail, s) }
                    1 -> BookNotes(model, detail)
                    else -> Column(verticalArrangement = Arrangement.spacedBy(28.dp)) { if (book.loan == null) KeepOnDevice(model, book.id, book.title); AboutText(detail); OriginalDownload(model, detail) }
                }
            }
            PluginSlot(model, "book_detail", book.id, Modifier.padding(20.dp).widthIn(max = 720.dp))
        }
    }
}


@Composable
private fun ChapterRow(model: AppModel, detail: DisplayBookDetail, s: SectionInfo) {
    val c = wp.colors
    val i = rememberInteraction()
    val current = isCurrent(detail, s)
    val ink = if (reached(detail, s)) c.text1 else c.text4
    val completed = stringResource(Res.string.library_book_completed)
    Row(
        Modifier.fillMaxWidth().height(56.dp).wpTap(i, { model.open(Route.Reader(detail.book.id, detail.book.title, s.href)) }, role = Role.Button)
            .clip(RoundedCornerShape(12.dp)).background(if (current) c.glassControl else Color.Transparent).padding(horizontal = 12.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        WpText(stringResource(Res.string.library_chapter, s.chapter ?: 0), 16f, ink, weight = FontWeight.SemiBold, maxLines = 1)
        Spacer(Modifier.weight(1f))
        NotesCount(s.notes, c.text3Soft)
        if (current) WpProgressLine(chapterFraction(detail), "", track = 44f, gap = 0f, size = 1f)
        // A completed chapter has a check (#181).
        if (s.completed) WpIconView(WpIcons.check, 16f, c.text3, Modifier.semantics { contentDescription = completed })
        WpText(stringResource(Res.string.library_minutes_short, s.minutesAt()), 13f, c.text4, maxLines = 1)
    }
}

@Composable
private fun BookNotes(model: AppModel, detail: DisplayBookDetail) {
    if (detail.notes.isEmpty()) {
        WpText(stringResource(Res.string.library_book_notes_empty), if (wp.isTv) 24f else 15f, wp.colors.text3)
        return
    }
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) { detail.notes.forEach { NoteQuote(it, Modifier.widthIn(max = 760.dp), passageOf(model, it)) } }
}

/** The book's file as the library keeps it, an EPUB or a PDF, to open in another app (#124). Not on a TV. */
/** Whose a borrowed book is, and until when (#100). The book menu renews it or gives it back. */
@Composable
private fun LoanLine(detail: DisplayBookDetail, size: Float) {
    val loan = detail.book.loan ?: return
    Row(horizontalArrangement = Arrangement.spacedBy((size * 0.5f).dp), verticalAlignment = Alignment.CenterVertically) {
        WpIconView(WpIcons.users, size + 2f, wp.colors.text3)
        WpText(stringResource(Res.string.library_book_borrowed_until, loan.lender, wordperch.ui.screens.setup.dayOf(loan.dueAt)), size, wp.colors.text2,
            weight = FontWeight.Medium, maxLines = 1)
    }
}

@Composable
private fun OriginalDownload(model: AppModel, detail: DisplayBookDetail) {
    val client = model.client ?: return
    // A borrowed book is read here and never downloaded (#100).
    if (model.isTv || !model.platform.canExport || detail.book.loan != null) return
    val scope = androidx.compose.runtime.rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText(stringResource(Res.string.library_book_original_file), 13f, wp.colors.text3, weight = FontWeight.SemiBold)
        WpText(stringResource(Res.string.library_book_original_note), 15f, wp.colors.text2, lineHeight = 1.45f)
        WpButton(stringResource(Res.string.library_book_download_original), {
            busy = true
            scope.launch {
                try {
                    // The device's own browser downloads it with a one-time link, as for an export.
                    val copy = client.prepare(detail.book.id)
                    model.platform.openUrl(client.originalLink(copy.editionId))
                    model.notice = tr(Res.string.library_book_original_downloading)
                } catch (e: kotlinx.coroutines.CancellationException) {
                    throw e
                } catch (e: Throwable) {
                    model.notice = tr(Res.string.library_book_download_failed, wordperch.ui.screens.failure(e).message)
                } finally {
                    busy = false
                }
            }
        }, kind = ButtonKind.SECONDARY, icon = WpIcons.download, enabled = !busy, compact = true)
    }
}

internal val unsentPlace: String get() = tr(Res.string.library_unsent_place)

/**
 * Details → Keep on this device (#93): the whole book on this phone, tablet or browser, to read without the server.
 * Turning it off keeps a place read here that hasn't reached the server yet, until it's sent.
 */
@Composable
private fun KeepOnDevice(model: AppModel, id: String, title: String) {
    if (wp.isTv) return
    val saved = model.saved
    val saving = saved.saving[id]
    val kept = saved.has(id)
    if (!kept && !model.permissions.download) return
    var note by remember(id) { mutableStateOf<String?>(null) }
    val entry = saved.entries.firstOrNull { it.bookId == id && !it.automatic }
    val description = when {
        saving != null -> stringResource(Res.string.library_book_saving_percent, (saving * 100).toInt())
        kept -> stringResource(Res.string.library_book_offline_size, sizeLabel(entry?.bytes ?: 0))
        else -> stringResource(Res.string.library_book_read_without_server)
    }
    val screen = wordperch.ui.screens.screenPixels()
    Column(Modifier.widthIn(max = 760.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        wordperch.ui.kit.WpSettingsRow(stringResource(Res.string.library_keep_on_device), wordperch.ui.kit.SettingTrailing.Switch(kept || saving != null),
            description = description, onClick = {
                when {
                    saving != null -> Unit
                    kept -> note = if (saved.remove(id)) tr(Res.string.library_removed_from_device) else unsentPlace
                    else -> { note = null; model.saveBook(id, title, screen) { why -> note = why } }
                }
            })
        note?.let { WpText(it, 13f, wp.colors.text3, lineHeight = 18f / 13f) }
    }
}

@Composable
private fun AboutText(detail: DisplayBookDetail) {
    val tv = wp.isTv
    val about = detail.about
    val text = about?.summary ?: stringResource(Res.string.library_book_no_description)
    Column(verticalArrangement = Arrangement.spacedBy(if (tv) 22.dp else 16.dp)) {
        WpText(text, if (tv) 26f else 16f, wp.colors.textOnArt, Modifier.widthIn(max = 760.dp), lineHeight = 1.5f)
        // What Kavita read from the book's own file.
        val facts = listOfNotNull(
            about?.writers?.takeIf { it.isNotEmpty() }?.let { pluralStringResource(Res.plurals.library_book_fact_authors, it.size) to it.joinToString(", ") },
            seriesLine(detail, short = true)?.let { stringResource(Res.string.library_book_fact_series) to it },
            about?.year?.let { stringResource(Res.string.library_book_fact_published) to it.toString() },
            about?.genres?.takeIf { it.isNotEmpty() }?.let { stringResource(Res.string.library_book_fact_genres) to it.joinToString(", ") },
            about?.language?.let { stringResource(Res.string.library_book_fact_language) to languageName(it) },
            about?.pages?.let { stringResource(Res.string.library_book_fact_pages) to it.toString() },
            about?.words?.let { stringResource(Res.string.library_book_fact_words) to (if (it >= 1000) stringResource(Res.string.library_book_words_thousands, (it + 500) / 1000) else it.toString()) },
            about?.isbn?.let { "ISBN" to it }, // i18n-ignore: a standard name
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

/** "en" as "English" in the interface's language; a code this list doesn't know stays as it is. */
@Composable
private fun languageName(code: String): String = mapOf(
    "en" to Res.string.library_language_en, "fr" to Res.string.library_language_fr, "de" to Res.string.library_language_de,
    "es" to Res.string.library_language_es, "it" to Res.string.library_language_it, "pt" to Res.string.library_language_pt,
    "nl" to Res.string.library_language_nl, "ja" to Res.string.library_language_ja, "zh" to Res.string.library_language_zh,
    "ru" to Res.string.library_language_ru, "la" to Res.string.library_language_la, "el" to Res.string.library_language_el,
    "sv" to Res.string.library_language_sv, "pl" to Res.string.library_language_pl,
)[code.lowercase().substringBefore('-')]?.let { stringResource(it) } ?: code

@Composable
private fun TabletBook(model: AppModel, detail: DisplayBookDetail, reload: () -> Unit) {
    val c = wp.colors
    val book = detail.book
    var tab by remember { mutableIntStateOf(0) }
    BookScroll(model, detail) { artwork, headingSize, _ ->
        BoxWithConstraints(Modifier.fillMaxWidth().heightIn(min = 432.dp)) {
            val narrow = maxWidth < 900.dp
            val cover = tabletArt(narrow)
            WpCover(book.title, Modifier.align(Alignment.TopEnd).padding(top = 48.dp, end = 40.dp).then(artwork).bookMotion(model, book.id), dimensions = cover, radius = 11.dp,
                lifted = true) { CoverArt(model, book.id) }
            Column(Modifier.padding(start = 40.dp, top = 86.dp, end = cover.width + 74.dp).widthIn(max = 670.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                if (beforeYouBegin(detail)) WpText(stringResource(Res.string.library_book_before_you_begin), 14f, c.text3, weight = FontWeight.SemiBold)
                WpText(book.title, if (narrow) 43f else 66f, c.text1, headingSize.semantics { heading() }, weight = FontWeight.Medium, book = true, maxLines = 2, lineHeight = 1f,
                    letterSpacing = -2f)
                byline(detail)?.let { WpText(it, 19f, c.text1, weight = FontWeight.Medium, maxLines = 1) }
                facts(detail)?.let { WpText(it, 15f, c.text3Soft, maxLines = 1) }
                if (tab != 2) detail.about?.summary?.let { WpText(it, 16f, c.textOnArt, Modifier.width(520.dp), maxLines = if (beforeYouBegin(detail)) 3 else 4, lineHeight = 1.5f) }
                if (beforeYouBegin(detail)) BeforeYouBegin(detail, Modifier.padding(top = 4.dp), compact = true)
                androidx.compose.foundation.layout.FlowRow(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpButton(if (narrow || !detail.canRead) resumeLabel(model, detail) else readLabel(model, book),
                        { model.open(Route.Reader(book.id, book.title)) }, icon = wayIcon(model, book), lifted = true, enabled = detail.canRead)
                    if (detail.canRead && ReadingWay.forBook(model, book.id) != "listen")
                        WpIconButton(WpIcons.headphones, stringResource(Res.string.library_listen), { model.listen(book.id, book.title) })
                    WpIconButton(WpIcons.ellipsis, stringResource(Res.string.library_more), { model.bookMenu = book.id })
                }
                progress(detail)?.let { WpProgressLine(book.progressPercent / 100f, it, track = 110f, gap = 12f, size = 13f, color = c.text3Soft) }
                LoanLine(detail, 14f)
            }
        }
        model.coverPositions.Sections(book.id) {
            if (tab == 0) BookSeriesStrip(model, detail, Modifier.padding(top = 28.dp), inset = 40.dp)
            Box(Modifier.padding(top = 32.dp, start = 40.dp)) { BookTabs(detail, tab, { tab = it }, details = true) }
            Box(Modifier.padding(top = 22.dp)) {
                when (tab) {
                    0 -> ChapterCards(model, detail)
                    1 -> Box(Modifier.padding(horizontal = 40.dp)) { BookNotes(model, detail) }
                    else -> Column(Modifier.padding(horizontal = 40.dp), verticalArrangement = Arrangement.spacedBy(28.dp)) { if (detail.book.loan == null) KeepOnDevice(model, detail.book.id, detail.book.title); AboutText(detail); OriginalDownload(model, detail) }
                }
            }
            PluginSlot(model, "book_detail", book.id, Modifier.padding(40.dp).widthIn(max = 720.dp))
        }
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
    val completed = stringResource(Res.string.library_book_completed)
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
                        WpText(pluralStringResource(Res.plurals.library_note_count, s.notes, number(s.notes)), if (tv) 24f else 12f, if (lit) c.textOnPrimary else c.text1, weight = FontWeight.SemiBold)
                    }
                }
            }
        }
        Column(verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 8.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 6.dp), verticalAlignment = Alignment.CenterVertically) {
                if (s.completed) WpIconView(WpIcons.check, if (tv) 26f else 15f, ink, Modifier.semantics { contentDescription = completed })
                WpText(stringResource(Res.string.library_minutes_short, s.minutesAt()), if (tv) 24f else 13f, ink, weight = FontWeight.SemiBold)
            }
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
        Box(Modifier.fillMaxWidth().heightIn(min = 690.dp)) {
            WpCover(book.title, Modifier.align(Alignment.TopEnd).padding(top = 96.dp, end = 210.dp).bookMotion(model, book.id), dimensions = tvArt, radius = 10.dp,
                lifted = true) { CoverArt(model, book.id) }
            Column(Modifier.padding(start = 90.dp, top = 96.dp).width(1100.dp), verticalArrangement = Arrangement.spacedBy(22.dp)) {
                WpText(book.title, if (book.title.length > 20) 86f else 112f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold, book = true, maxLines = 2, lineHeight = 1f,
                    letterSpacing = -2f)
                byline(detail)?.let { WpText(it, 30f, c.textOnArt, weight = FontWeight.Medium, maxLines = 1) }
                facts(detail)?.let { WpText(it, 24f, c.text3, maxLines = 1) }
                detail.about?.summary?.let { WpText(it, 26f, c.text2, Modifier.width(760.dp), maxLines = if (beforeYouBegin(detail)) 3 else 4, lineHeight = 36f / 26f) }
                if (beforeYouBegin(detail)) BeforeYouBegin(detail, Modifier.padding(top = 4.dp), compact = true)
                Row(Modifier.padding(top = 8.dp), horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    if (detail.canRead) {
                        WpButton(resumeLabel(model, detail), { model.open(Route.Reader(book.id, book.title)) }, Modifier.focusRequester(focus), icon = wayIcon(model, book), lifted = true)
                        if (ReadingWay.forBook(model, book.id) != "listen")
                            WpButton(stringResource(Res.string.library_listen), { model.listen(book.id, book.title) }, kind = ButtonKind.SECONDARY, icon = WpIcons.headphones)
                        WpButton(stringResource(Res.string.library_more), { model.bookMenu = book.id }, kind = ButtonKind.SECONDARY, icon = WpIcons.ellipsis)
                    } else {
                        WpText(stringResource(Res.string.library_book_cant_read), 24f, c.text3)
                    }
                }
                progress(detail)?.let { WpProgressLine(book.progressPercent / 100f, it, track = 220f, gap = 16f, size = 24f, color = c.text3) }
                LoanLine(detail, 22f)
            }
        }
        model.coverPositions.Sections(book.id) {
            Column(Modifier.padding(top = 22.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                BookSeriesStrip(model, detail, inset = 90.dp)
                Row(Modifier.padding(start = 90.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    TvSection(stringResource(Res.string.library_book_chapters), chapterCount(detail), tab == 0) { tab = 0 }
                    TvSection(stringResource(Res.string.library_book_notebook), noteCount(detail), tab == 1) { tab = 1 }
                    if (detail.enrichments.isNotEmpty()) TvSection(stringResource(Res.string.library_book_guide), detail.enrichments.size, tab == 2) { tab = 2 }
                }
                when (tab) {
                    0 -> ChapterCards(model, detail)
                    1 -> Box(Modifier.padding(horizontal = 90.dp)) { BookNotes(model, detail) }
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

/** Opens the reader at the reader's place in Listen, ready for Play. */
private fun AppModel.listen(id: String, title: String) {
    tourPanel = "listen"
    open(Route.Reader(id, title))
}
