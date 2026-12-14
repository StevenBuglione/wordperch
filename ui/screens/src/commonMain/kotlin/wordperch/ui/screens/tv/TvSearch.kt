package wordperch.ui.screens.tv

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.launch
import wordperch.client.DisplayBook
import wordperch.client.DisplayNote
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Failed
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.Skeletons
import wordperch.ui.screens.library.AskRow
import wordperch.ui.screens.library.Found
import wordperch.ui.screens.library.PersonRow
import wordperch.ui.screens.library.ResultRow
import wordperch.ui.screens.library.askAbout
import wordperch.ui.screens.library.rememberSearch
import wordperch.ui.screens.library.statusLine
import wordperch.ui.screens.notebook.passageOf
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.tv_search
import wordperch.ui.screens.resources.tv_search_authors
import wordperch.ui.screens.resources.tv_search_body
import wordperch.ui.screens.resources.tv_search_book_count
import wordperch.ui.screens.resources.tv_search_books
import wordperch.ui.screens.resources.tv_search_clear
import wordperch.ui.screens.resources.tv_search_delete
import wordperch.ui.screens.resources.tv_search_did_you_mean
import wordperch.ui.screens.resources.tv_search_hint
import wordperch.ui.screens.resources.tv_search_no_matches
import wordperch.ui.screens.resources.tv_search_notes
import wordperch.ui.screens.resources.tv_search_people
import wordperch.ui.screens.resources.tv_search_series
import wordperch.ui.screens.resources.tv_search_space
import wordperch.ui.screens.resources.tv_search_title
import wordperch.ui.screens.resources.tv_search_top
import wordperch.ui.screens.resources.tv_search_try_shorter
import wordperch.ui.screens.resources.tv_search_voice
import wordperch.ui.screens.resources.tv_search_your_note_in
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.number

/*
 * Search on TV: a letter grid the remote moves over, suggestions drawn from the library, and the
 * results beside them. A remote has no keyboard worth typing on, so the grid is the way in; the
 * query field still accepts text from voice input and assistive tools.
 */

private val letters = listOf("abcdef", "ghijkl", "mnopqr", "stuvwx", "yz'-&").map { row -> row.map(Char::toString) }
private val digits = listOf("123456", "7890.,", "!?:;()", "/+#@%").map { row -> row.map(Char::toString) }

@OptIn(FlowPreview::class)
@Composable
fun TvSearchScreen(model: AppModel) {
    val client = model.client ?: return
    var query by remember { mutableStateOf(model.heard.orEmpty()) }
    var filter by remember { mutableStateOf(model.heard.orEmpty()) }
    LaunchedEffect(Unit) { model.heard = null }
    LaunchedEffect(Unit) { snapshotFlow { query }.debounce(350).collect { filter = it.trim() } }
    val results = rememberSearch(model, filter)
    val scope = rememberCoroutineScope()
    val library = rememberLoad(client) { client.displayHome().also { model.readerName = it.readerName } }
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.padding(start = 90.dp, top = 170.dp).width(580.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            QueryField(query) { query = it }
            // Voice, where this TV can hear: what's said becomes the search.
            val listen: (() -> Unit)? = if (model.platform.canListen) {
                { scope.launch { model.platform.listen()?.trim()?.take(100)?.ifBlank { null }?.let { query = it } } }
            } else null
            Keyboard(query, listen) { query = it }
            val pool = (library.state as? Load.Ready)?.value?.books.orEmpty()
            Suggestions(query, pool) { query = it }
        }
        Column(Modifier.padding(start = 730.dp, top = 176.dp).width(1100.dp), verticalArrangement = Arrangement.spacedBy(36.dp)) {
            when (val st = results.state) {
                Load.Loading -> if (filter.isNotEmpty()) Skeletons(2)
                is Load.Failed -> Failed(model, st, results.retry)
                is Load.Ready -> {
                    val home = st.value
                    if (home == null) {
                        WpText(stringResource(Res.string.tv_search_title), 34f, wp.colors.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                        WpText(stringResource(Res.string.tv_search_body), 26f, wp.colors.text3)
                    } else Results(model, home, filter) { query = it }
                }
            }
        }
    }
}

@Composable
private fun QueryField(query: String, set: (String) -> Unit) {
    val c = wp.colors
    val label = stringResource(Res.string.tv_search)
    Row(
        Modifier.fillMaxWidth().height(88.dp).clip(RoundedCornerShape(22.dp)).background(Color.White.copy(alpha = 0.08f))
            .semantics {
                contentDescription = label
                setText { set(it.text); true }
            }
            .padding(horizontal = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(WpIcons.search, 30f, c.text3)
        if (query.isEmpty()) WpText(stringResource(Res.string.tv_search_hint), 30f, c.text4, maxLines = 1)
        else WpText(query, 34f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
        // Where the next letter goes.
        Box(Modifier.offset(x = (-10).dp).width(3.dp).height(38.dp).background(Color.White.copy(alpha = 0.25f)))
    }
}

@Composable
private fun Keyboard(query: String, listen: (() -> Unit)?, set: (String) -> Unit) {
    var numbers by remember { mutableStateOf(false) }
    val first = remember { FocusRequester() }
    LaunchedEffect(Unit) { runCatching { first.requestFocus() } }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            FunctionKey(stringResource(Res.string.tv_search_space), WpIcons.minus, Modifier.weight(1f)) { if (query.isNotEmpty() && !query.endsWith(' ')) set("$query ") }
            FunctionKey(stringResource(Res.string.tv_search_delete), WpIcons.arrowLeft, Modifier.width(170.dp)) { set(query.dropLast(1)) }
            FunctionKey(stringResource(Res.string.tv_search_clear), WpIcons.x, Modifier.width(150.dp)) { set("") }
            listen?.let { FunctionKey(stringResource(Res.string.tv_search_voice), WpIcons.mic, Modifier.width(150.dp), it) }
        }
        (if (numbers) digits else letters).forEachIndexed { r, row ->
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                row.forEachIndexed { k, key ->
                    LetterKey(key, if (r == 0 && k == 0) Modifier.focusRequester(first) else Modifier) { set(query + key) }
                }
                if (r == letters.lastIndex) LetterKey(if (numbers) "abc" else "123", small = true) { numbers = !numbers }
            }
        }
    }
}

@Composable
private fun RowScope.LetterKey(label: String, modifier: Modifier = Modifier, small: Boolean = false, press: () -> Unit) {
    val i = rememberInteraction()
    val lit = i.focused
    Box(
        modifier.weight(1f).height(76.dp).wpTap(i, press).clip(RoundedCornerShape(16.dp))
            .background(if (lit) Color(0xFFF5F5F7) else Color.White.copy(alpha = if (small) 0.08f else 0.04f)),
        contentAlignment = Alignment.Center,
    ) {
        WpText(label, if (small) 24f else if (lit) 40f else 34f, if (lit) Color(0xFF0B0B0C) else Color(0xFFE5E5EA),
            weight = if (small) FontWeight.SemiBold else FontWeight.Medium)
    }
}

@Composable
private fun FunctionKey(label: String, icon: WpIcon, modifier: Modifier, press: () -> Unit) {
    val i = rememberInteraction()
    val lit = i.focused
    val tint = if (lit) Color(0xFF0B0B0C) else wp.colors.text2
    Row(
        modifier.height(68.dp).wpTap(i, press).clip(RoundedCornerShape(16.dp)).background(if (lit) Color(0xFFF5F5F7) else Color.White.copy(alpha = 0.08f)),
        horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
    ) {
        WpIconView(icon, 24f, tint)
        WpText(label, 24f, tint, weight = FontWeight.SemiBold)
    }
}

/** Titles and authors in the library with a word starting with what has been typed. */
@Composable
private fun Suggestions(query: String, books: List<DisplayBook>, pick: (String) -> Unit) {
    val typed = query.trim().lowercase()
    if (typed.isEmpty()) return
    val names = (books.mapNotNull { it.author } + books.map { it.title }).map { it.lowercase() }.distinct()
        .filter { name -> name.startsWith(typed) || name.split(' ').any { it.startsWith(typed) } }
        .sortedBy { if (it.startsWith(typed)) 0 else 1 }.take(3)
    Column(Modifier.padding(top = 8.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
        names.forEach { name ->
            val i = rememberInteraction()
            val lit = i.focused
            val at = if (name.startsWith(typed)) 0 else name.indexOf(" $typed") + 1
            Row(
                Modifier.fillMaxWidth().height(54.dp).wpTap(i, { pick(name) }).clip(RoundedCornerShape(14.dp))
                    .background(if (lit) Color(0xFFF5F5F7) else Color.Transparent).padding(horizontal = 16.dp),
                horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically,
            ) {
                val ink = if (lit) Color(0xFF0B0B0C) else wp.colors.text1
                val soft = if (lit) Color(0x990B0B0C) else wp.colors.text3
                WpIconView(if (books.any { it.author?.lowercase() == name }) WpIcons.user else WpIcons.search, 22f, soft)
                Row {
                    if (at > 0) WpText(name.substring(0, at), 24f, soft, weight = FontWeight.Medium, maxLines = 1)
                    WpText(name.substring(at, at + typed.length), 24f, ink, weight = FontWeight.Bold, maxLines = 1)
                    WpText(name.substring(at + typed.length), 24f, soft, weight = FontWeight.Medium, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun Results(model: AppModel, found: Found, query: String, onSuggest: (String) -> Unit) {
    val c = wp.colors
    val r = found.results
    var scope by remember { mutableStateOf("top") }
    val scopes = listOf("top" to Res.string.tv_search_top, "books" to Res.string.tv_search_books, "people" to Res.string.tv_search_people,
        "series" to Res.string.tv_search_series, "authors" to Res.string.tv_search_authors, "notes" to Res.string.tv_search_notes)
        .filter { (k, _) -> when (k) { "books" -> r.books.isNotEmpty(); "people" -> r.people.isNotEmpty() && model.canAsk; "series" -> r.series.isNotEmpty(); "authors" -> r.authors.isNotEmpty(); "notes" -> found.notes.isNotEmpty(); else -> true } }
    Row(Modifier.height(88.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        scopes.forEach { (k, label) -> WpChip(stringResource(label), scope == k, { scope = k }) }
    }
    // People come from X-Ray and Ask is Intelligence: neither shows when the owner turned it off.
    if (r.books.isEmpty() && r.series.isEmpty() && r.authors.isEmpty() && (r.people.isEmpty() || !model.canAsk) && found.notes.isEmpty()) {
        WpText(stringResource(Res.string.tv_search_no_matches, query), 34f, c.text1, weight = FontWeight.SemiBold)
        r.suggestion?.let { near -> WpChip(stringResource(Res.string.tv_search_did_you_mean, near), false, { onSuggest(near) }) }
            ?: WpText(stringResource(Res.string.tv_search_try_shorter), 26f, c.text3)
        if (model.canAsk) AskRow(query, Modifier.width(720.dp)) { askAbout(model, query) }
        return
    }
    val top = scope == "top"
    if (top || scope == "books") {
        val books = (listOfNotNull(r.top) + r.books).distinctBy { it.id }
        if (books.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(36.dp)) {
            books.take(if (top) 4 else 5).forEach { BookResult(model, it) }
        }
    }
    if (top || scope == "series" || scope == "authors") Row(horizontalArrangement = Arrangement.spacedBy(36.dp)) {
        if ((top || scope == "series") && r.series.isNotEmpty()) Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText(stringResource(Res.string.tv_search_series), 24f, c.text3, weight = FontWeight.SemiBold)
            r.series.take(if (top) 3 else 6).forEach { s ->
                ResultRow(model, s.name, listOfNotNull(s.author, s.books?.let { pluralStringResource(Res.plurals.tv_search_book_count, it, number(it)) }).joinToString(", "), s.cover) {
                    model.open(Route.Shelf("series", s.id, s.name))
                }
            }
        }
        if ((top || scope == "authors") && r.authors.isNotEmpty()) Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            WpText(stringResource(Res.string.tv_search_authors), 24f, c.text3, weight = FontWeight.SemiBold)
            r.authors.take(if (top) 3 else 6).forEach { a ->
                ResultRow(model, a.name, a.books?.let { pluralStringResource(Res.plurals.tv_search_book_count, it, number(it)) }.orEmpty(), a.cover) {
                    model.open(Route.Shelf("author", a.id, a.name))
                }
            }
        }
    }
    if ((top || scope == "people") && r.people.isNotEmpty() && model.canAsk) Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(stringResource(Res.string.tv_search_people), 24f, c.text3, weight = FontWeight.SemiBold)
        r.people.take(if (top) 2 else 6).forEach { p ->
            PersonRow(p, Modifier) { model.openXrayOn = p.name; model.open(Route.Reader(p.bookId, p.bookTitle)) }
        }
    }
    if ((top || scope == "notes") && found.notes.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        found.notes.take(if (top) 1 else 2).forEach { NoteResult(model, it, Modifier.weight(1f)) }
    }
    if (top && model.canAsk) AskRow(query, Modifier.width(720.dp)) { askAbout(model, query) }
}

@Composable
private fun BookResult(model: AppModel, book: wordperch.client.ShelfBook) {
    val c = wp.colors
    Column(Modifier.width(180.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpCover(book.title, dimensions = DpSize(180.dp, 270.dp), radius = 10.dp, onClick = { model.open(Route.Book(book.id, book.title)) }) { CoverArt(model, book.id) }
        WpText(book.title, 24f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
        WpText(if (book.progressPercent > 0) statusLine(book) else book.author.orEmpty(), 22f, c.text3, maxLines = 1)
    }
}

@Composable
private fun NoteResult(model: AppModel, note: DisplayNote, modifier: Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    val open = passageOf(model, note) ?: note.bookId?.let { id -> { model.open(Route.Book(id, note.bookTitle)) } }
    // Selecting a note opens its passage; the focused one turns white, as every focus on TV does.
    val lit = i.focused
    Column(modifier.then(if (open != null) Modifier.wpTap(i, open) else Modifier).clip(RoundedCornerShape(16.dp))
        .background(if (lit) Color(0xFFF5F5F7) else Color(0xFF1C1C1E)).padding(28.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        WpText(stringResource(Res.string.tv_search_your_note_in, note.bookTitle), 24f, if (lit) Color(0xFF0B0B0C) else c.text1, weight = FontWeight.SemiBold, maxLines = 1)
        note.quote?.let { WpText(it, 26f, if (lit) Color(0xFF3A3A3C) else c.text2, book = true, italic = true, lineHeight = 36f / 26f, maxLines = 3) }
        if (note.body.isNotBlank()) WpText(note.body, 28f, if (lit) Color(0xFF0B0B0C) else Color(0xFFE5E5EA), book = true, lineHeight = 38f / 28f, maxLines = 4)
        note.chapter.takeIf { it.isNotBlank() && '/' !in it && ".htm" !in it }?.let { WpText(it, 24f, c.text3) }
    }
}
