package wordperch.ui.screens.library

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import wordperch.client.DisplayHome
import wordperch.client.DisplayNote
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpProgressLine
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Loaded
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.notebook.NoteIndex
import wordperch.ui.screens.notebook.loadNotebook
import wordperch.ui.screens.notebook.noteOwner
import wordperch.ui.screens.notebook.passageOf
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.NoteOrder
import wordperch.ui.screens.rememberTabList
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.library_authors
import wordperch.ui.screens.resources.library_book_count
import wordperch.ui.screens.resources.library_books
import wordperch.ui.screens.resources.library_browse_library
import wordperch.ui.screens.resources.library_notes
import wordperch.ui.screens.resources.library_people
import wordperch.ui.screens.resources.library_search_answers_stop
import wordperch.ui.screens.resources.library_search_ask_about
import wordperch.ui.screens.resources.library_search_ask_book
import wordperch.ui.screens.resources.library_search_ask_question
import wordperch.ui.screens.resources.library_search_clear
import wordperch.ui.screens.resources.library_search_current_book
import wordperch.ui.screens.resources.library_search_did_you_mean
import wordperch.ui.screens.resources.library_search_did_you_mean_ask
import wordperch.ui.screens.resources.library_search_for
import wordperch.ui.screens.resources.library_search_hint
import wordperch.ui.screens.resources.library_search_in_notes
import wordperch.ui.screens.resources.library_search_no_matches_for
import wordperch.ui.screens.resources.library_search_person_once
import wordperch.ui.screens.resources.library_search_person_times
import wordperch.ui.screens.resources.library_search_placeholder
import wordperch.ui.screens.resources.library_search_recent
import wordperch.ui.screens.resources.library_search_series_book
import wordperch.ui.screens.resources.library_search_shorter
import wordperch.ui.screens.resources.library_search_shorter_ask
import wordperch.ui.screens.resources.library_search_study_note
import wordperch.ui.screens.resources.library_search_top_result
import wordperch.ui.screens.resources.library_search_top_results
import wordperch.ui.screens.resources.library_search_your_highlight
import wordperch.ui.screens.resources.library_search_your_library
import wordperch.ui.screens.resources.library_search_your_note
import wordperch.ui.screens.resources.library_series
import wordperch.ui.screens.resources.library_series_count
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.i18n.number

/** The safe-area top where a page's content starts, below the floating navigation on TV and tablet. */
@Composable
internal fun pageTop() = when {
    wp.isTv -> 170.dp
    wp.isPhone -> 46.dp
    else -> 92.dp
}

/** The home, for a reader or for the display acting for one. */
internal suspend fun AppModel.loadHome(query: String = ""): DisplayHome {
    val c = client ?: error("No server")
    return (if (isTv) c.displayHome(query) else c.home(query)).also { readerName = it.readerName }
}

/** A note as the prototype lists it: its words set off by a rule, with where it came from. */
@Composable
internal fun NoteQuote(note: DisplayNote, modifier: Modifier = Modifier, onOpen: (() -> Unit)? = null) {
    val c = wp.colors
    val tv = wp.isTv
    Row(modifier.then(if (onOpen != null) Modifier.wpTap(rememberInteraction(), onOpen).clip(RoundedCornerShape(8.dp)) else Modifier).height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 14.dp)) {
        Box(Modifier.width(2.dp).fillMaxHeight().clip(RoundedCornerShape(1.dp)).background(c.text1.copy(alpha = 0.25f)))
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            // The passage a highlight or note marks, then the reader's words.
            note.quote?.let { WpText(it, if (tv) 26f else 16f, if (note.body.isBlank()) c.text1 else c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.45f) }
            if (note.body.isNotBlank() || note.quote == null) WpText(note.body.ifBlank { note.title }, if (tv) 28f else 17f, c.text1, book = note.quote == null, maxLines = 4)
            val what = when (note.kind) {
                "highlight" -> stringResource(Res.string.library_search_your_highlight)
                "note" -> stringResource(Res.string.library_search_your_note)
                else -> stringResource(Res.string.library_search_study_note)
            }
            val where = note.chapter.takeIf { '/' !in it && ".htm" !in it }.orEmpty()
            WpText(listOf(what, where).filter { it.isNotBlank() }.joinToString(", "), if (tv) 20f else 13f, c.text3, maxLines = 1)
        }
    }
}

// The notebook screen lives in NotebookScreen.kt.

/** What a search found: books, series and authors from the server's catalog, and the reader's notes. */
internal class Found(val results: wordperch.client.SearchResults, val notes: List<DisplayNote>)

/** Keep a single index per search session. A slow or offline notebook never delays book matches. */
@Composable
internal fun rememberSearch(model: AppModel, query: String): Loaded<Found?> {
    val client = checkNotNull(model.client)
    val owner = model.noteOwner()
    val notes = rememberLoad(client, owner) { NoteIndex(model.loadNotebook().notes) }
    val catalog = rememberLoad(client, owner, query) {
        if (query.isEmpty()) null else if (model.isTv) client.displaySearch(query) else client.search(query)
    }
    val index = (notes.state as? Load.Ready)?.value
    val matches = remember(index, query) {
        if (query.isBlank()) emptyList() else index?.filter(query, null, "all", emptySet(), NoteOrder.RECENT).orEmpty()
    }
    val state = remember(catalog.state, matches) {
        when (val result = catalog.state) {
            Load.Loading -> Load.Loading
            is Load.Failed -> result
            is Load.Ready -> Load.Ready(result.value?.let { Found(it, matches) })
        }
    }
    return Loaded(state, { catalog.retry(); if (notes.state is Load.Failed) notes.retry() })
}

/** Search across the library and the reader's notes. */
@OptIn(FlowPreview::class)
@Composable
fun SearchScreen(model: AppModel) {
    val query = rememberTextFieldState(model.heard.orEmpty())
    var filter by remember { mutableStateOf(model.heard.orEmpty()) }
    LaunchedEffect(Unit) { model.heard = null }
    LaunchedEffect(query) { snapshotFlow { query.text.toString() }.debounce(250).collect { filter = it.trim() } }
    val results = rememberSearch(model, filter)
    val margin = wp.sizes.spaceMarginX.dp
    val wide = !wp.isPhone && !wp.isTv
    var scope by remember(filter) { mutableStateOf("top") }
    // Searches that found something, newest first, kept on this device.
    var recent by remember { mutableStateOf(RecentSearches.read(model)) }
    LaunchedEffect(results.state) {
        val f = (results.state as? Load.Ready)?.value ?: return@LaunchedEffect
        val r = f.results
        if (filter.length >= 2 && (r.books.isNotEmpty() || r.series.isNotEmpty() || r.authors.isNotEmpty() || r.people.isNotEmpty() || f.notes.isNotEmpty())) recent = RecentSearches.add(model, filter)
    }
    LazyColumn(
        Modifier.fillMaxSize(),
        state = rememberTabList(model),
        contentPadding = PaddingValues(top = pageTop() + 4.dp, bottom = 32.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        item { WpField(query, stringResource(Res.string.library_search_placeholder), Modifier.padding(horizontal = margin).fillMaxWidth()) }
        val found = (results.state as? Load.Ready)?.value
        if (found != null) item {
            val r = found.results
            // A chip for each kind that matched, with how many.
            val chips = listOf("top" to Res.string.library_search_top_results to -1, "books" to Res.string.library_books to r.books.size,
                "people" to Res.string.library_people to (if (model.canAsk) r.people.size else 0), "series" to Res.string.library_series to r.series.size,
                "authors" to Res.string.library_authors to r.authors.size, "notes" to Res.string.library_notes to found.notes.size).filter { it.second != 0 }
                .map { (k, n) -> (k.first to stringResource(k.second)) to n }
            LazyRow(contentPadding = PaddingValues(horizontal = margin), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                chips.forEach { (k, n) -> item { WpChip(k.second, scope == k.first, { scope = k.first }, count = n.takeIf { it > 0 }) } }
            }
        }
        when (val st = results.state) {
            Load.Loading -> if (filter.isNotEmpty()) item { Skeletons(3) }
            is Load.Failed -> item { Failed(model, st, results.retry) }
            is Load.Ready -> {
                val f = st.value
                if (f == null && recent.isNotEmpty()) {
                    item {
                        Row(Modifier.fillMaxWidth().padding(horizontal = margin), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.weight(1f)) { SectionLabel(stringResource(Res.string.library_search_recent), 0.dp) }
                            WpButton(stringResource(Res.string.library_search_clear), { recent = RecentSearches.clear(model) }, kind = ButtonKind.DIMMED, compact = true)
                        }
                    }
                    items(recent, key = { "r$it" }) { past ->
                        val i = rememberInteraction()
                        Row(Modifier.padding(horizontal = margin).fillMaxWidth().height(44.dp).wpTap(i, { query.setTextAndPlaceCursorAtEnd(past) }, role = Role.Button),
                            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            WpIconView(WpIcons.rotateCcw, 16f, wp.colors.text3)
                            WpText(past, 16f, wp.colors.text1, maxLines = 1)
                        }
                    }
                } else if (f == null) item {
                    val active = model.lastBook
                    if (active != null && active.second.isNotBlank()) {
                        Column(Modifier.padding(horizontal = margin), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                            SectionLabel(stringResource(Res.string.library_search_current_book), 0.dp)
                            WpButton(active.second, { model.open(Route.Book(active.first, active.second)) },
                                kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen)
                            if (model.canAsk) WpButton(stringResource(Res.string.library_search_ask_book), { model.ask(null, active.first, active.second) },
                                kind = ButtonKind.DIMMED, icon = WpIcons.sparkles)
                        }
                    } else WpStateBlock(WpIcons.search, stringResource(Res.string.library_search_your_library),
                        stringResource(Res.string.library_search_hint), Modifier.fillMaxWidth(),
                        primary = StateAction(stringResource(Res.string.library_browse_library), { model.tab("library") }, WpIcons.library))
                } else {
                    val r = f.results
                    // People come from X-Ray, which is Intelligence.
                    val nothing = r.books.isEmpty() && r.series.isEmpty() && r.authors.isEmpty() && (r.people.isEmpty() || !model.canAsk) && f.notes.isEmpty()
                    if (nothing) item {
                        // Nothing matched: a near spelling when there is one, and Ask either way.
                        val near = r.suggestion
                        val asks = model.canAsk
                        val askAction = StateAction(stringResource(Res.string.library_search_ask_about, filter), { askAbout(model, filter) }, WpIcons.sparkles)
                        WpStateBlock(WpIcons.search, stringResource(Res.string.library_search_no_matches_for, filter),
                            when {
                                near != null && asks -> stringResource(Res.string.library_search_did_you_mean_ask, near)
                                near != null -> stringResource(Res.string.library_search_did_you_mean, near)
                                asks -> stringResource(Res.string.library_search_shorter_ask)
                                else -> stringResource(Res.string.library_search_shorter)
                            },
                            Modifier.fillMaxWidth(),
                            primary = near?.let { StateAction(stringResource(Res.string.library_search_for, it), { query.setTextAndPlaceCursorAtEnd(it) }, WpIcons.search) }
                                ?: if (asks) askAction else null,
                            secondary = if (near != null && asks) askAction else null)
                    }
                    val top = scope == "top"
                    val best = r.top ?: r.books.firstOrNull()
                    val paired = wide && top && best != null && f.notes.isNotEmpty()
                    if (paired) item {
                        Row(Modifier.fillMaxWidth().padding(horizontal = margin), horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                                SectionLabel(stringResource(Res.string.library_search_top_result), 0.dp)
                                BookResult(model, best)
                                if (model.canAsk) AskRow(filter, Modifier) { askAbout(model, filter) }
                            }
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(14.dp)) {
                                SectionLabel(stringResource(Res.string.library_search_in_notes), 0.dp)
                                for (n in f.notes.take(3)) {
                                    NoteQuote(n, Modifier, passageOf(model, n) ?: n.bookId?.let { id -> { model.open(Route.Book(id, n.bookTitle)) } })
                                }
                            }
                        }
                    } else if (top && best != null) {
                        item { SectionLabel(stringResource(Res.string.library_search_top_result), margin) }
                        item { BookResult(model, best, Modifier.padding(horizontal = margin)) }
                    }
                    if ((top || scope == "people") && r.people.isNotEmpty() && model.canAsk) {
                        item { SectionLabel(stringResource(Res.string.library_people), margin) }
                        items(if (top) r.people.take(3) else r.people, key = { "p" + it.bookId + it.name }) { p ->
                            PersonRow(p, Modifier.padding(horizontal = margin)) {
                                model.openXrayOn = p.name
                                model.open(Route.Reader(p.bookId, p.bookTitle))
                            }
                        }
                    }
                    if (!paired && (top || scope == "notes") && f.notes.isNotEmpty()) {
                        item { SectionLabel(stringResource(Res.string.library_search_in_notes), margin) }
                        items(if (top) f.notes.take(3) else f.notes, key = { "n" + it.id }) { n ->
                            NoteQuote(n, Modifier.padding(horizontal = margin), passageOf(model, n) ?: n.bookId?.let { id -> { model.open(Route.Book(id, n.bookTitle)) } })
                        }
                    }
                    if ((top || scope == "series") && r.series.isNotEmpty()) {
                        item { SectionLabel(stringResource(Res.string.library_series), margin) }
                        items(if (top) r.series.take(3) else r.series, key = { "s" + it.id }) { s ->
                            ResultRow(model, s.name, listOfNotNull(s.author, s.books?.let { pluralStringResource(Res.plurals.library_book_count, it, number(it)) }).joinToString(", "), s.cover,
                                Modifier.padding(horizontal = margin)) { model.open(Route.Shelf("series", s.id, s.name)) }
                        }
                    }
                    if ((top || scope == "authors") && r.authors.isNotEmpty()) {
                        item { SectionLabel(stringResource(Res.string.library_authors), margin) }
                        items(if (top) r.authors.take(3) else r.authors, key = { "a" + it.id }) { a ->
                            ResultRow(model, a.name, listOfNotNull(a.books?.let { pluralStringResource(Res.plurals.library_book_count, it, number(it)) },
                                a.series?.takeIf { it > 0 }?.let { pluralStringResource(Res.plurals.library_series_count, it, number(it)) }).joinToString(", "),
                                a.cover, Modifier.padding(horizontal = margin)) { model.open(Route.Shelf("author", a.id, a.name)) }
                        }
                    }
                    if (top || scope == "books") {
                        val rest = r.books.filter { !top || it.id != best?.id }
                        if (rest.isNotEmpty()) {
                            item { SectionLabel(stringResource(Res.string.library_books), margin) }
                            items(if (top) rest.take(6) else rest, key = { "b" + it.id }) { b ->
                                ResultRow(model, b.title, listOfNotNull(b.author, b.series?.let { s -> b.number?.let { stringResource(Res.string.library_search_series_book, s, formatNumber(it)) } ?: s }, b.year?.toString()).joinToString(" · "),
                                    b.id, Modifier.padding(horizontal = margin)) { model.open(Route.Book(b.id, b.title)) }
                            }
                        }
                    }
                    // After the results, Ask: about the words searched, in the book being read, up to where the reader is.
                    if (top && !nothing && !paired && model.canAsk) item { AskRow(filter, Modifier.padding(horizontal = margin)) { askAbout(model, filter) } }
                }
            }
        }
    }
}

/** Ask about what was searched: in the book being read when there is one, otherwise Ask picks up from there. */
internal fun askAbout(model: AppModel, words: String) {
    val book = model.lastBook
    val question = tr(Res.string.library_search_ask_question, words)
    if (book != null) model.ask(question, book.first, book.second)
    else model.ask(question)
}

/** A person or place met in one of the reader's books, with how often they come up so far. */
@Composable
internal fun PersonRow(p: wordperch.client.PersonResult, modifier: Modifier, open: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    Row(
        modifier.fillMaxWidth().wpTap(i, open).clip(RoundedCornerShape(if (tv) 18.dp else 12.dp))
            .background(if (tv && i.focused) c.selected else Color.Transparent).padding(if (tv) 12.dp else 4.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(if (tv) 60.dp else 40.dp).clip(CircleShape).background(c.fill2), contentAlignment = Alignment.Center) {
            WpIconView(if (p.kind == "place") WpIcons.mapPin else WpIcons.user, if (tv) 26f else 18f, c.text2)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(p.name, if (tv) 28f else 17f, c.text1, weight = FontWeight.Medium, maxLines = 1)
            val line = if (p.mentions == 1) stringResource(Res.string.library_search_person_once, p.bookTitle, p.firstChapter)
                else stringResource(Res.string.library_search_person_times, p.bookTitle, p.firstChapter, p.mentions)
            WpText(line, if (tv) 22f else 13f, c.text3Soft, maxLines = 1)
        }
    }
}

/** The last row of results: Ask about the words searched. */
@Composable
internal fun AskRow(words: String, modifier: Modifier, open: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    Row(
        modifier.fillMaxWidth().wpTap(i, open).clip(RoundedCornerShape(if (tv) 18.dp else 12.dp))
            .background(if (tv && i.focused) c.selected else c.fill1).padding(if (tv) 18.dp else 14.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(WpIcons.sparkles, if (tv) 26f else 18f, c.text2)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(stringResource(Res.string.library_search_ask_about, words), if (tv) 26f else 16f, c.text1, weight = FontWeight.Medium, maxLines = 1)
            WpText(stringResource(Res.string.library_search_answers_stop), if (tv) 20f else 13f, c.text3, maxLines = 1)
        }
        WpIconView(WpIcons.chevronRight, if (tv) 22f else 16f, c.text4)
    }
}

/** What this device searched for lately, newest first; only searches that found something. */
internal object RecentSearches {
    private const val KEY = "search.recent"
    fun read(model: AppModel): List<String> = model.platform.store.get(KEY).orEmpty().split('\n').filter { it.isNotBlank() }
    fun add(model: AppModel, query: String): List<String> {
        val list = (listOf(query) + read(model).filter { !it.equals(query, ignoreCase = true) && !query.startsWith(it, ignoreCase = true) }).take(8)
        model.platform.store.put(KEY, list.joinToString("\n"))
        return list
    }
    fun clear(model: AppModel): List<String> { model.platform.store.remove(KEY); return emptyList() }
}

/** A series, an author or a book in the results: its cover, its name, and a line about it. */
@Composable
internal fun ResultRow(model: AppModel, title: String, about: String, cover: String?, modifier: Modifier = Modifier, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val tv = wp.isTv
    Row(
        modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 18.dp else 12.dp)).wpTap(i, open)
            .background(if (tv && i.focused) c.selected else Color.Transparent).padding(if (tv) 12.dp else 4.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpCover(title, dimensions = if (tv) DpSize(60.dp, 90.dp) else DpSize(40.dp, 60.dp), radius = 6.dp, lifted = true) {
            if (cover != null) CoverArt(model, cover)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            WpText(title, if (tv) 28f else 17f, c.text1, weight = FontWeight.Medium, book = true, maxLines = 2)
            if (about.isNotBlank()) WpText(about, if (tv) 22f else 13f, c.text3Soft, maxLines = 1)
        }
    }
}

/** The best match: a big cover and where the reader is in it. */
@Composable
private fun BookResult(model: AppModel, book: wordperch.client.ShelfBook, modifier: Modifier = Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(
        modifier.fillMaxWidth().wpTap(i, { model.open(Route.Book(book.id, book.title)) }).clip(RoundedCornerShape(18.dp))
            .background(if (wp.isTv && i.focused) c.selected else c.fill2).padding(14.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpCover(book.title, dimensions = DpSize(64.dp, 96.dp), radius = 6.dp, lifted = true) { CoverArt(model, book.id) }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText(book.title, 24f, c.text1, weight = FontWeight.Medium, book = true, maxLines = 2)
            val line = listOfNotNull(book.author, book.series?.let { s -> book.number?.let { stringResource(Res.string.library_search_series_book, s, formatNumber(it)) } ?: s }).joinToString(" · ")
            if (line.isNotBlank()) WpText(line, 15f, c.text3Soft, maxLines = 2)
            if (book.progressPercent > 0) WpProgressLine(book.progressPercent / 100f, statusLine(book))
        }
    }
}

@Composable
internal fun SectionLabel(text: String, margin: androidx.compose.ui.unit.Dp) {
    WpText(text, if (wp.isTv) 24f else 15f, wp.colors.text3, Modifier.padding(horizontal = margin).semantics { heading() }, weight = FontWeight.SemiBold)
}

