package wordperch.ui.screens

import androidx.compose.runtime.LaunchedEffect
import kotlinx.coroutines.launch
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import wordperch.client.DisplayBook
import wordperch.client.DisplayNote
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap

/*
 * The notebook: what the reader kept from the book they are reading, sorted into highlights, notes,
 * questions and quotes, as the prototype groups them. A highlight or note made while reading says
 * what it is; a saved study note doesn't, so its kind is read from the words: a question ends with
 * a question mark, a quote opens with a quotation mark.
 */

private enum class Kind(val one: String, val many: String, val icon: WpIcon) {
    HIGHLIGHT("highlight", "Highlights", WpIcons.highlighter),
    QUESTION("question", "Questions", WpIcons.circleQuestionMark),
    QUOTE("quote", "Quotes", WpIcons.textQuote),
    NOTE("note", "Notes", WpIcons.penLine),
}

private fun kindOf(note: DisplayNote): Kind {
    if (note.kind == "highlight") return Kind.HIGHLIGHT
    val text = note.body.ifBlank { note.title }.trim()
    return when {
        note.kind == "note" -> if (text.endsWith("?")) Kind.QUESTION else Kind.NOTE
        text.endsWith("?") || note.title.trim().endsWith("?") -> Kind.QUESTION
        text.firstOrNull()?.let { it in "\"“‘'>" } == true -> Kind.QUOTE
        else -> Kind.NOTE
    }
}

/** Where a note was made, when the server gave a readable place rather than a file path. */
private fun place(note: DisplayNote): String? = note.chapter.trim().takeIf { it.isNotEmpty() && '/' !in it && !it.contains(".htm") }

private fun counts(notes: List<DisplayNote>): String {
    val by = notes.groupingBy(::kindOf).eachCount()
    val parts = listOf(
        if (notes.size == 1) "1 entry" else "${notes.size} entries",
        by[Kind.HIGHLIGHT]?.let { if (it == 1) "1 highlight" else "$it highlights" },
        by[Kind.QUESTION]?.let { if (it == 1) "1 question" else "$it questions" },
        by[Kind.QUOTE]?.let { if (it == 1) "1 quote" else "$it quotes" },
        by[Kind.NOTE]?.let { if (it == 1) "1 note" else "$it notes" },
    )
    return parts.filterNotNull().joinToString(", ")
}

@Composable
fun NotebookScreen(model: AppModel) {
    val home = rememberLoad(model.client) { model.loadHome() }
    when (val st = home.state) {
        Load.Loading -> Column(Modifier.fillMaxSize().padding(top = pageTop())) { Skeletons(4) }
        is Load.Failed -> Failed(model, st, home.retry, Modifier.fillMaxSize())
        is Load.Ready -> {
            val all = st.value.notes
            // The current book heads the notebook only when the reader has kept something from it.
            val book = st.value.featured?.takeIf { b -> all.any { it.bookTitle == b.title } }
            val mine = all.filter { book == null || it.bookTitle == book.title }
            Notebook(model, book, mine, all)
        }
    }
}

@Composable
private fun Notebook(model: AppModel, book: DisplayBook?, mine: List<DisplayNote>, all: List<DisplayNote>) {
    val tv = wp.isTv
    val phone = wp.isPhone
    val kinds = Kind.entries.filter { k -> mine.any { kindOf(it) == k } }
    // A chip per kind the reader has kept, and one for every book's notes.
    var scope by remember { mutableStateOf(kinds.firstOrNull()?.name ?: "ALL") }
    // A chip for each #tag the reader has used, after the kinds.
    val tags = mine.flatMap { wordperch.client.noteTags(it.body) }.groupingBy { it }.eachCount().entries.sortedByDescending { it.value }.take(12)
    val shown = when {
        scope == "ALL" -> all
        scope.startsWith("#") -> mine.filter { scope.drop(1) in wordperch.client.noteTags(it.body) }
        else -> mine.filter { kindOf(it).name == scope }
    }
    var open by remember { mutableStateOf(if (phone) null else shown.firstOrNull()?.id) }
    val margin = if (tv) 90.dp else if (phone) 20.dp else 40.dp
    val chips: @Composable () -> Unit = {
        Row(Modifier.horizontalScroll(rememberScrollState()).padding(horizontal = margin), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            kinds.forEach { k -> WpChip(k.many, scope == k.name, { scope = k.name; open = null }, count = mine.count { kindOf(it) == k }) }
            tags.forEach { (tag, n) -> WpChip("#$tag", scope == "#$tag", { scope = "#$tag"; open = null }, count = n) }
            if (all.size > mine.size || (kinds.isEmpty() && all.isNotEmpty())) WpChip("All books", scope == "ALL", { scope = "ALL"; open = null }, count = all.size)
        }
    }
    val top = if (tv) 60.dp else pageTop()
    val head: @Composable () -> Unit = { Head(model, book, mine, Modifier.padding(horizontal = margin)) }
    if (tv) {
        // TV: the list beside the entry the remote is on, read in full; Select goes to the passage.
        Column(Modifier.fillMaxSize().padding(top = top), verticalArrangement = Arrangement.spacedBy(28.dp)) {
            head()
            chips()
            Row(Modifier.fillMaxSize().padding(horizontal = margin), horizontalArrangement = Arrangement.spacedBy(48.dp)) {
                LazyColumn(Modifier.weight(1.1f), contentPadding = PaddingValues(bottom = 80.dp, top = 8.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    if (shown.isEmpty()) item { Empty() }
                    items(shown, key = { it.id }) { note ->
                        Entry(note, open == note.id, expand = false, onFocus = { open = note.id }) { passageOf(model, note)?.invoke() ?: run { open = note.id } }
                    }
                }
                Box(Modifier.weight(1f).padding(bottom = 80.dp)) { shown.firstOrNull { it.id == open }?.let { Detail(model, book, it) } }
            }
        }
        return
    }
    if (!phone) {
        // Tablet: the list beside the open entry.
        Column(Modifier.fillMaxSize().padding(top = top), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            head()
            SuggestionsRow(model, Modifier.padding(horizontal = margin))
            chips()
            Row(Modifier.fillMaxSize().padding(start = margin - 20.dp, end = margin), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
                LazyColumn(Modifier.weight(1.25f), contentPadding = PaddingValues(bottom = 60.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    if (shown.isEmpty()) item { Empty() }
                    items(shown, key = { it.id }) { note -> Entry(note, open == note.id, expand = false) { open = note.id } }
                }
                Box(Modifier.weight(1f)) { shown.firstOrNull { it.id == open }?.let { Detail(model, book, it) } }
            }
        }
        return
    }
    LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(top = top, bottom = 140.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 4.dp else 2.dp),
    ) {
        item { head() }
        item { SuggestionsRow(model, Modifier.padding(start = margin, end = margin, top = 16.dp)) }
        item { Box(Modifier.padding(top = if (tv) 40.dp else 16.dp, bottom = if (tv) 36.dp else 14.dp)) { chips() } }
        if (shown.isEmpty()) item { Box(Modifier.padding(horizontal = margin)) { Empty() } }
        items(shown, key = { it.id }) { note ->
            Box(Modifier.padding(horizontal = if (tv) margin else 12.dp)) {
                Entry(note, open == note.id, expand = phone, onOpen = passageOf(model, note), onHistory = historyOf(model, note)) { open = if (open == note.id) null else note.id }
            }
        }
    }
}

@Composable
private fun Empty() = WpStateBlock(WpIcons.notebookPen, "Nothing kept yet", "Notes you save while reading, by voice or by hand, gather here by book.")

@Composable
private fun Head(model: AppModel, book: DisplayBook?, notes: List<DisplayNote>, modifier: Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val actions: @Composable () -> Unit = {
        val client = model.client
        // A note needs a passage: this opens the book where the reader is, with the note sheet on that paragraph.
        if (book != null) WpButton(if (phone) "Note" else "Add a note", {
            model.tourPanel = "note"; model.open(Route.Reader(book.id, book.title))
        }, kind = ButtonKind.SECONDARY, icon = WpIcons.plus, compact = true)
        if (client != null && model.session is Session.Reader) WpButton("Export", {
            model.open(Route.Export(book?.id, book?.title.orEmpty()))
        }, kind = ButtonKind.DIMMED, icon = WpIcons.download, compact = true)
    }
    // On a phone the buttons sit under the title, which keeps the whole width.
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(12.dp)) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 14.dp), verticalAlignment = Alignment.CenterVertically) {
        if (book != null) {
            WpCover(book.title, dimensions = if (tv) DpSize(84.dp, 120.dp) else DpSize(40.dp, 60.dp), radius = if (tv) 8.dp else 6.dp, lifted = true) {
                CoverArt(model, book.id)
            }
        }
        Column(if (tv) Modifier else Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(book?.let { notebookTitle(it.title) } ?: "Your notebook", if (tv) 52f else 26f, c.text1,
                Modifier.semantics { heading() }, weight = if (tv) FontWeight.SemiBold else FontWeight.Medium, book = true, maxLines = 2,
                letterSpacing = if (tv) -0.5f else 0f, lineHeight = if (tv) 1f else null)
            if (notes.isNotEmpty()) WpText(counts(notes), if (tv) 24f else 13f, c.text3)
            val waiting = model.waitingNotes.waiting.size
            if (waiting > 0) WpText(if (waiting == 1) "1 note waiting on this device for your server" else "$waiting notes waiting on this device for your server",
                if (tv) 22f else 13f, c.text2)
        }
        if (!tv && !phone) actions()
    }
    if (phone) Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { actions() }
    }
}

/** "Your Dune notebook", or "Your notebook for The Glass Orchard" when the title starts with an article. */
internal fun notebookTitle(title: String): String =
    if (Regex("^(the|a|an)\\s", RegexOption.IGNORE_CASE).containsMatchIn(title)) "Your notebook for $title" else "Your $title notebook"

/** One kept thing: its words, and where it came from; open on a phone, it shows the rest. */
@Composable
private fun Entry(note: DisplayNote, open: Boolean, expand: Boolean, onOpen: (() -> Unit)? = null, onFocus: (() -> Unit)? = null,
    onHistory: (() -> Unit)? = null, choose: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    if (onFocus != null) LaunchedEffect(i.focused) { if (i.focused) onFocus() }
    val lit = tv && i.focused
    val kind = kindOf(note)
    val ink = if (lit) Color(0xFF0B0B0C) else c.text1
    val soft = if (lit) Color(0x990B0B0C) else c.text3
    val headline = when {
        kind == Kind.HIGHLIGHT -> note.quote.orEmpty()
        note.quote != null -> note.body
        kind == Kind.QUESTION && note.title.trim().endsWith("?") -> note.title
        else -> note.body.ifBlank { note.title }
    }
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 14.dp)).semantics { selected = open }.wpTap(i, choose)
            .background(if (lit) Color(0xFFF5F5F7) else if (open) Color.White.copy(alpha = 0.12f) else Color.Transparent)
            .padding(horizontal = if (tv) 26.dp else 16.dp, vertical = if (tv) 26.dp else 14.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp),
    ) {
        Row(horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
            WpIconView(kind.icon, if (tv) 28f else 16f, soft, Modifier.padding(top = if (tv) 4.dp else 3.dp))
            WpText(headline, if (tv) 30f else 18f, ink, book = true, weight = if (tv) FontWeight.Medium else FontWeight.Normal,
                lineHeight = if (tv) 36f / 30f else 23f / 18f, maxLines = if (open && expand) Int.MAX_VALUE else 3,
                italic = kind == Kind.HIGHLIGHT)
        }
        // A note made on a passage shows the passage beneath the reader's words.
        if (kind != Kind.HIGHLIGHT && note.quote != null) Quote(note.quote!!, if (open && expand) 8 else 2, Modifier.padding(start = if (tv) 44.dp else 26.dp), soft)
        Row(Modifier.padding(start = if (tv) 44.dp else 26.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            val where = place(note)
            val verb = when (kind) { Kind.QUESTION -> "Asked"; Kind.QUOTE, Kind.HIGHLIGHT -> "Kept"; Kind.NOTE -> "Written" }
            WpText(listOfNotNull(if (where != null) "$verb in $where" else verb, note.bookTitle.takeIf { tv || !expand }).joinToString(", "),
                if (tv) 24f else 12f, soft, maxLines = 1)
        }
        val rest = note.body.trim().takeIf { it.isNotEmpty() && it != headline.trim() }
        if (open && expand && rest != null) {
            WpText(rest, 15f, Color(0xFFE5E5EA), lineHeight = 22f / 15f)
        }
        if (open && expand && (onOpen != null || onHistory != null)) Row(Modifier.padding(start = 26.dp, top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            onOpen?.let { go -> WpButton("Read this passage", go, kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true) }
            onHistory?.let { WpButton("History", it, kind = ButtonKind.DIMMED, compact = true) }
        }
    }
}

/** A passage of the book, set as the book sets it, with a quiet rule beside it. */
@Composable
private fun Quote(text: String, lines: Int, modifier: Modifier, ink: Color) {
    Row(modifier.fillMaxWidth().height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
        Box(Modifier.width(2.dp).fillMaxHeight().background(ink.copy(alpha = 0.5f)))
        WpText(text, if (wp.isTv) 24f else 15f, ink, Modifier.padding(start = 10.dp), book = true, italic = true, maxLines = lines, lineHeight = 1.45f)
    }
}

/** Where a note was made in its book, to open the reader there. */
/** A reader's highlight or note has a history to look back on; questions and study notes keep theirs elsewhere. */
internal fun historyOf(model: AppModel, note: DisplayNote): (() -> Unit)? =
    if (note.kind == "highlight" || note.kind == "note") ({ model.open(Route.NoteHistory(note.id, note.bookTitle)) }) else null

internal fun passageOf(model: AppModel, note: DisplayNote): (() -> Unit)? {
    val id = note.bookId ?: return null
    val href = note.href ?: return null
    return { model.open(Route.Reader(id, note.bookTitle, href)) }
}

/** Tablet: the open entry in full, beside the list. */
@Composable
private fun Detail(model: AppModel, book: DisplayBook?, note: DisplayNote) {
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.45f else 1f
    val kind = kindOf(note)
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 28.dp else 20.dp))
            .background(if (tv) c.raised.copy(alpha = 0.94f) else Color.White.copy(alpha = 0.05f)).padding(if (tv) 40.dp else 24.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 14.dp),
    ) {
        WpText(listOfNotNull(kind.one.replaceFirstChar { it.uppercase() }, place(note)?.let { "from $it" }, note.bookTitle.takeIf { tv }?.let { "in $it" })
            .joinToString(" "), 13f * k, c.text3, weight = FontWeight.SemiBold, maxLines = 2)
        if (note.quote != null) {
            WpText(note.quote!!, 22f * k, c.text1, Modifier.semantics { heading() }, book = true, italic = true, lineHeight = 30f / 22f, maxLines = if (tv) 9 else Int.MAX_VALUE)
            note.body.trim().takeIf { it.isNotEmpty() }?.let { WpText(it, 17f * k, Color(0xFFE5E5EA), lineHeight = 25f / 17f, maxLines = if (tv) 6 else Int.MAX_VALUE) }
        } else {
            WpText(note.title.ifBlank { note.body }, 24f * k, c.text1, Modifier.semantics { heading() }, book = true, weight = FontWeight.Medium, lineHeight = 30f / 24f, maxLines = if (tv) 4 else Int.MAX_VALUE)
            note.body.trim().takeIf { it.isNotEmpty() && it != note.title.trim() }?.let {
                WpText(it, 17f * k, Color(0xFFE5E5EA), lineHeight = 25f / 17f, maxLines = if (tv) 8 else Int.MAX_VALUE)
            }
        }
        val go = passageOf(model, note)
        if (tv) {
            // The remote stays on the list; Select there goes to the passage.
            if (go != null) WpText("Select reads this passage in the book.", 22f, c.text3)
        } else if (go != null || (book != null && note.bookTitle == book.title)) {
            Row(Modifier.padding(top = 6.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                if (go != null) WpButton("Read this passage", go, kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
                else if (book != null) WpButton("Open the book", { model.open(Route.Book(book.id, book.title)) }, kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
                historyOf(model, note)?.let { WpButton("History", it, kind = ButtonKind.DIMMED, compact = true) }
            }
        }
    }
}
