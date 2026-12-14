package wordperch.ui.screens.library

import wordperch.ui.screens.reader.minutesAt
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.DisplayBookDetail
import wordperch.client.ShelfBook
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIconButton
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Backdrop
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.Route
import wordperch.ui.screens.Session
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.failure
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.library_chapter_count
import wordperch.ui.screens.resources.library_finished_about
import wordperch.ui.screens.resources.library_finished_back_home
import wordperch.ui.screens.resources.library_finished_how_was_it
import wordperch.ui.screens.resources.library_finished_last_note
import wordperch.ui.screens.resources.library_finished_last_passage
import wordperch.ui.screens.resources.library_finished_liked
import wordperch.ui.screens.resources.library_finished_loved
import wordperch.ui.screens.resources.library_finished_mark_failed
import wordperch.ui.screens.resources.library_finished_next_in
import wordperch.ui.screens.resources.library_finished_next_in_the_series
import wordperch.ui.screens.resources.library_finished_not_for_me
import wordperch.ui.screens.resources.library_finished_rating_failed
import wordperch.ui.screens.resources.library_finished_start_next
import wordperch.ui.screens.resources.library_finished_title
import wordperch.ui.screens.resources.library_finished_your_notes
import wordperch.ui.screens.resources.library_hours_minutes_short
import wordperch.ui.screens.resources.library_hours_short
import wordperch.ui.screens.resources.library_minutes_short
import wordperch.ui.screens.resources.library_note_count
import wordperch.ui.screens.resources.library_start_title
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

/*
 * Book finished: the cover, what the book took, a passage the reader marked, how it was (only they see it), and
 * what to read next from their own library. Arriving here marks the book finished.
 */

private val ratings = listOf("loved" to Res.string.library_finished_loved, "liked" to Res.string.library_finished_liked,
    "not" to Res.string.library_finished_not_for_me)

@Composable
private fun hours(minutes: Int): String = when {
    minutes < 60 -> stringResource(Res.string.library_minutes_short, minutes)
    minutes % 60 == 0 -> stringResource(Res.string.library_hours_short, minutes / 60)
    else -> stringResource(Res.string.library_hours_minutes_short, minutes / 60, minutes % 60)
}

/** What the book took: its reading time, its chapters and the reader's notes in it. */
@Composable
private fun stats(detail: DisplayBookDetail): String {
    val chapters = detail.sections.count { it.chapter != null }.takeIf { it > 0 }
    val notes = maxOf(detail.notes.size, detail.sections.sumOf { it.notes })
    val minutes = detail.book.minutesAt()?.takeIf { it > 0 }
    return listOfNotNull(
        minutes?.let { stringResource(Res.string.library_finished_about, hours(it)) },
        chapters?.let { pluralStringResource(Res.plurals.library_chapter_count, it, number(it)) },
        notes.takeIf { it > 0 }?.let { pluralStringResource(Res.plurals.library_note_count, it, number(it)) },
    ).joinToString(", ")
}

/** The next book: the next unread one in the series, if the reader's library has it. */
private fun nextBook(detail: DisplayBookDetail): ShelfBook? {
    val books = detail.series?.books ?: return null
    val at = books.indexOfFirst { it.id == detail.book.id }
    return books.drop(at + 1).firstOrNull { it.status != "finished" }
}

@Composable
fun FinishedScreen(model: AppModel, route: Route.Finished) {
    val client = model.client ?: return
    val display = model.session is Session.Display
    val detail = rememberLoad(route.id, client) { if (model.isTv) client.displayDetail(route.id) else client.bookDetail(route.id) }
    var rating by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    // Arriving here is the reader saying they finished it.
    LaunchedEffect(route.id) {
        runCatching { if (route.mark) client.markBook(route.id, finished = true, display = display) else client.bookMarks(route.id, display) }
            .onSuccess { rating = it.rating }
            .onFailure { if (route.mark) model.notice = tr(Res.string.library_finished_mark_failed, failure(it).message) }
    }
    Backdrop(model, route.id)
    when (val st = detail.state) {
        Load.Loading -> Column(Modifier.fillMaxSize().padding(top = pageTop())) { Skeletons(4) }
        is Load.Failed -> Failed(model, st, detail.retry, Modifier.fillMaxSize())
        is Load.Ready -> Finished(model, st.value, rating) { r ->
            val before = rating
            val next = if (r == rating) "" else r
            rating = next.ifEmpty { null }
            scope.launch {
                runCatching { client.markBook(route.id, display = display, rating = next) }
                    .onSuccess { rating = it.rating }
                    .onFailure { rating = before; model.notice = tr(Res.string.library_finished_rating_failed, failure(it).message) }
            }
        }
    }
}

@Composable
private fun Finished(model: AppModel, detail: DisplayBookDetail, rating: String?, rate: (String) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val short = LocalShortPhone.current
    val phone = wp.isPhone && !short
    val book = detail.book
    val next = nextBook(detail)
    // The passage the reader marked last: their own words about the book, or a highlight.
    val kept = detail.notes.filter { it.kind != "study" }.maxByOrNull { it.createdAt }
    val first = remember { FocusRequester() }
    if (tv) LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    Box(Modifier.fillMaxSize()) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(horizontal = if (tv) 0.dp else if (phone) 20.dp else 40.dp, vertical = if (short) 14.dp else if (tv) 70.dp else 56.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(Modifier.widthIn(max = if (tv) 1500.dp else if (phone) 600.dp else 980.dp),
                horizontalArrangement = Arrangement.spacedBy(if (short) 32.dp else if (tv) 90.dp else 56.dp), verticalAlignment = Alignment.CenterVertically) {
                if (!phone) WpCover(book.title, dimensions = if (short) DpSize(138.dp, 207.dp) else if (tv) DpSize(380.dp, 570.dp) else DpSize(260.dp, 390.dp), radius = 10.dp, lifted = true) {
                    CoverArt(model, book.id)
                }
                Column(Modifier.weight(1f), horizontalAlignment = if (phone) Alignment.CenterHorizontally else Alignment.Start,
                    verticalArrangement = Arrangement.spacedBy(if (short) 6.dp else if (tv) 22.dp else 14.dp)) {
                    if (phone) WpCover(book.title, Modifier.padding(bottom = 10.dp), dimensions = DpSize(140.dp, 210.dp), radius = 6.dp, lifted = true) {
                        CoverArt(model, book.id)
                    }
                    WpText(stringResource(Res.string.library_finished_title), if (tv) 24f else 13f, c.text3, weight = FontWeight.SemiBold)
                    WpText(book.title, if (tv) 72f else if (wp.isPhone) 34f else 48f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.Medium,
                        book = true, maxLines = 2, lineHeight = 1.05f, align = if (phone) TextAlign.Center else TextAlign.Start, letterSpacing = -1f)
                    book.author?.let { WpText(it, if (tv) 28f else 16f, c.text2, maxLines = 1) }
                    stats(detail).takeIf { it.isNotEmpty() }?.let { WpText(it, if (tv) 22f else 14f, c.text3, maxLines = 1) }
                    if (!short) kept?.let { note ->
                        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 22.dp else 16.dp)).background(c.fill2)
                            .padding(if (tv) 28.dp else 18.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            WpText(if (note.kind == "note" && note.body.isNotBlank()) stringResource(Res.string.library_finished_last_note)
                                else stringResource(Res.string.library_finished_last_passage),
                                if (tv) 20f else 13f, c.text3)
                            WpText(note.quote?.takeIf { it.isNotBlank() } ?: note.body, if (tv) 30f else 18f, c.text1, book = true, maxLines = 5, lineHeight = 1.35f)
                            if (note.kind == "note" && note.body.isNotBlank() && !note.quote.isNullOrBlank()) {
                                WpText(note.body, if (tv) 22f else 14f, c.text2, maxLines = 3)
                            }
                        }
                    }
                    WpText(stringResource(Res.string.library_finished_how_was_it), if (tv) 22f else 14f, c.text2, Modifier.padding(top = 6.dp))
                    Box(Modifier.then(if (phone) Modifier.fillMaxWidth() else Modifier.width(if (tv) 620.dp else 420.dp))) {
                        WpSegmented(ratings.map { stringResource(it.second) }, ratings.indexOfFirst { it.first == rating }, { rate(ratings[it].first) },
                            Modifier.fillMaxWidth().then(if (tv) Modifier.focusRequester(first) else Modifier))
                    }
                    if (next != null) {
                        val open = rememberInteraction()
                        Row(Modifier.padding(top = 8.dp).wpTap(open, { model.open(Route.Book(next.id, next.title)) }).clip(RoundedCornerShape(12.dp)),
                            horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                            WpCover(next.title, dimensions = if (tv) DpSize(64.dp, 96.dp) else DpSize(40.dp, 60.dp), radius = 4.dp) { CoverArt(model, next.id) }
                            Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                WpText(detail.series?.name?.let { stringResource(Res.string.library_finished_next_in, it) }
                                    ?: stringResource(Res.string.library_finished_next_in_the_series), if (tv) 20f else 13f, c.text3, maxLines = 1)
                                WpText(next.title, if (tv) 28f else 16f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                            }
                        }
                    }
                    Row(Modifier.padding(top = 10.dp).then(if (phone) Modifier.fillMaxWidth() else Modifier),
                        horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        if (next != null) {
                            WpButton(if (short) stringResource(Res.string.library_finished_start_next) else stringResource(Res.string.library_start_title, next.title), { model.open(Route.Reader(next.id, next.title)) },
                                if (phone) Modifier.weight(1f) else Modifier, icon = WpIcons.play, lifted = true)
                        } else {
                            WpButton(stringResource(Res.string.library_finished_back_home), { model.reset(Route.Home()) }, if (phone) Modifier.weight(1f) else Modifier, lifted = true)
                        }
                        if (!phone || next == null) WpButton(stringResource(Res.string.library_finished_your_notes), { model.tab("notebook") }, kind = ButtonKind.SECONDARY, icon = WpIcons.notebookPen)
                    }
                }
            }
        }
        if (!tv) WpIconButton(WpIcons.x, stringResource(Res.string.common_close), { model.back() },
            Modifier.align(Alignment.TopStart).padding(start = if (short) 4.dp else if (phone) 14.dp else 32.dp, top = 8.dp))
    }
}
