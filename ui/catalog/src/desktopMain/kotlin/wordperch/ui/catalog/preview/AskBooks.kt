package wordperch.ui.catalog.preview

import androidx.compose.runtime.*
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.ui.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** Fictional sources only. Choosing a book never moves the reader or changes the home hero. */
internal data class AskBooks(val ids: List<Int> = emptyList(), val library: Boolean = false) {
    val free get() = ids.isEmpty() && !library
    val label get() = when {
        library -> "My library"
        free -> "No book"
        ids.size == 1 -> titles[ids.first()]
        else -> "${ids.size} books"
    }
    fun detail(j: Journey) = when {
        free -> "Ask anything"
        ids.size == 1 -> j.limit(ids.first())
        else -> "Up to your place in each book"
    }
    val matches get() = if (library) listOf(0, 1, 3) else ids
    val heading get() = when {
        library -> AskTurn.DISCOVER.title
        ids.size == 1 -> label
        else -> "Reading together"
    }
    val answer get() = when {
        library -> AskTurn.DISCOVER.answer
        ids.size == 1 -> sampleBooks[ids.first()].summary
        else -> "Here are the openings and descriptions from your selection. Pick a source to read it alongside the others."
    }
    companion object {
        val current = AskBooks(listOf(0))
        val tides = AskBooks(listOf(0, 3))
        val all = AskBooks(library = true)
    }
}

internal fun Journey.limit(id: Int) = when {
    finished(id) -> "Finished"
    started(id) -> "Through Chapter " + chapterOf(id)
    else -> "Book description only"
}

internal val Conversation.askBooks: AskBooks get() =
    if (inbox || surface == Surface.VOICE && ask.voiceOrigin == Surface.ASK && !temporary)
        ask.initialBooks ?: journey.lastRead?.takeIf { ask.onTv }?.let { AskBooks(listOf(it)) } ?: AskBooks()
    else askThread.books

internal val Conversation.sampleTurn get() = when (askBooks) {
    AskBooks() -> AskTurn.FREE
    AskBooks.current -> AskTurn.WHY
    AskBooks.tides -> AskTurn.COMPARE
    else -> AskTurn.DISCOVER
}
internal val Conversation.samplePrompt get() = when {
    sampleTurn != AskTurn.DISCOVER || askBooks.library -> sampleTurn.prompt
    askBooks.ids.size == 1 -> "What is this book about?"
    else -> "What are these books about?"
}

internal enum class BookPicker(val title: String) {
    BOOKS("Choose books"), PASSAGES("Passages"), NOTES("Notes & highlights")
}

internal fun Conversation.excludeSource(id: Int) {
    val old = askThread.latest
    val remaining = old.books.matches.filterNot { it == id }
    if (remaining.isEmpty() || remaining == old.books.matches) return
    chooseBooks(AskBooks(remaining))
    advanceAsk(AskTurn.DISCOVER, "Leave out " + titles[id] + ".")
}

internal fun Conversation.chooseBooks(books: AskBooks) {
    if (inbox) ask.initialBooks = books else askThread.books = books
    panel = null
    ask.focus = ""
}
internal fun Conversation.pickBooks(kind: BookPicker = BookPicker.BOOKS) {
    ask.picker = kind
    panel = Panel.SCOPE
}
internal fun Conversation.attachClip(label: String) {
    context = (context.split("  ·  ").filter { it.isNotEmpty() } + label).distinct().joinToString("  ·  ")
    panel = null
}

@Composable
internal fun AskAdd(c: Conversation) {
    Group {
        Option(if (c.askBooks.free) "Choose books" else "Change books", icon = WpIcons.bookOpen) { c.pickBooks() }
        if (!c.askBooks.library) Option("My library", icon = WpIcons.library) { c.chooseBooks(AskBooks.all) }
        Option("Passages", icon = WpIcons.textQuote) { c.pickBooks(BookPicker.PASSAGES) }
        Option("Notes & highlights", icon = WpIcons.notebookPen) { c.pickBooks(BookPicker.NOTES) }
    }
}

@Composable
internal fun AskBookPicker(c: Conversation) {
    val kind = c.ask.picker
    val books = kind == BookPicker.BOOKS
    val query = rememberTextFieldState()
    var several by remember { mutableStateOf(false) }
    var selected by remember { mutableStateOf(c.askBooks.ids) }
    val j = c.journey
    val reading = listOfNotNull(j.lastRead) + j.alsoReading
    val filter = query.text.trim().toString()
    val order = (c.askBooks.ids + reading + titles.indices).distinct()
    val label = when {
        !several -> "Select multiple"
        selected.isEmpty() -> "Select one book"
        selected.size == 1 -> "Use this book"
        else -> "Use ${selected.size} books"
    }
    fun applySelection() {
        if (!several || selected.isEmpty()) several = !several
        else c.chooseBooks(AskBooks(selected.sorted()))
    }
    fun pick(id: Int) {
        if (several) selected = if (id in selected) selected - id else selected + id
        else c.chooseBooks(AskBooks(listOf(id)))
    }
    if (wp.isTv) return TvBooks(c, order, selected, label, ::pick, ::applySelection)
    Column(Modifier.fillMaxWidth().padding(16.dp)) {
        if (!view.split && !view.short) Handle()
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            ThreadTitle(kind.title, 22, FontWeight.SemiBold, Modifier.weight(1f))
            Button(WpIcons.x, "Cancel", flat = true) { c.panel = null }
        }
        Field(query, if (books) "Search title or author" else "Search " + kind.title.lowercase())
        if (books && !view.short) Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            @Composable fun quick(set: AskBooks, icon: WpIcon) {
                Row(Modifier.action(set.label) { c.chooseBooks(set) }
                    .padding(horizontal = 8.dp).height(54.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpIconView(if (set == c.askBooks) WpIcons.check else icon, 18f, gold)
                    ThreadTitle(set.label, 17)
                }
            }
            quick(AskBooks(), WpIcons.messageCircle)
            quick(AskBooks.all, WpIcons.library)
        }
        Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
            if (books && view.short) {
                Option("No book") { c.chooseBooks(AskBooks()) }
                Option("My library") { c.chooseBooks(AskBooks.all) }
            }
            var count = 0
            if (books) {
                for (id in order) {
                    val b = sampleBooks[id]
                    if (!"${b.title} ${b.author}".contains(filter, true)) continue
                    count++
                    val checked = id in selected
                    Row(Modifier.fillMaxWidth().action(b.title, shape) { pick(id) }
                        .padding(vertical = 8.dp, horizontal = 8.dp),
                        horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                        Jacket(id, 34)
                        Column(Modifier.weight(1f)) {
                            ThreadTitle(b.title, 17, FontWeight.Medium)
                            ThreadTitle(b.author + " · " + j.limit(id), 14, color = wp.colors.text2)
                        }
                        if (checked) WpIconView(WpIcons.check, 21f, gold)
                    }
                }
            } else {
                val clips = if (kind == BookPicker.NOTES) j.journal.pages.map { page ->
                    val name = if (page == j.journal.first && page.name == "A promise kept") "A promise" else page.name
                    name + " · " + page.kind to page.text.text.toString().ifBlank { page.source }
                }
                else (c.askBooks.ids + reading).distinct().filter { j.started(it) || j.finished(it) }.map {
                    titles[it] + " · Ch. " + j.chapterOf(it) to sampleBooks[it].excerpt
                }
                for ((label, text) in clips) {
                    if (!"$label $text".contains(filter, true)) continue
                    count++
                    Option(label, text, selected = label in c.context.split("  ·  ")) { c.attachClip(label) }
                }
            }
            if (count == 0) WpText("No matches", 17f, dim, Modifier.padding(20.dp))
        }
        if (books) Box(Modifier.fillMaxWidth().padding(top = 8.dp), Alignment.Center) {
            ChoicePill(label, solid = several && selected.isNotEmpty(), click = ::applySelection)
        }
    }
}

/** A remote can cross a shelf in either direction. Keep the current books first while selecting. */
@Composable
private fun TvBooks(c: Conversation, order: List<Int>, selected: List<Int>, label: String,
                    pick: (Int) -> Unit, applySelection: () -> Unit) {
    val still = wp.reduceMotion
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = 30.dp)) {
        Row(Modifier.fillMaxWidth().padding(vertical = 28.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
            WpText("Choose books", 60f, ink, Modifier.weight(1f), book = true)
            TvButton(WpIcons.messageCircle, "No book") { c.chooseBooks(AskBooks()) }
            TvButton(WpIcons.library, "My library", first = true) { c.chooseBooks(AskBooks.all) }
            TvButton(WpIcons.bookOpen, label, action = applySelection)
            TvButton(WpIcons.x, "Cancel") { c.panel = null }
        }
        LazyVerticalGrid(GridCells.Fixed(6), Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(18.dp), horizontalArrangement = Arrangement.spacedBy(12.dp),
            contentPadding = PaddingValues(12.dp)) {
            items(order, key = { it }) { id ->
                val chosen = id in selected
                var focused by remember { mutableStateOf(false) }
                val scale by animateFloatAsState(if (focused) 1.055f else 1f, tween(if (still) 0 else 180))
                Column(Modifier.onFocusChanged { focused = it.isFocused }.action(titles[id], shape) { pick(id) }
                    .background(ink.copy(if (focused) .12f else if (chosen) .065f else 0f), shape)
                    .padding(horizontal = 10.dp, vertical = 18.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                    Box(Modifier.graphicsLayer { scaleX = scale; scaleY = scale }) {
                        Jacket(id, 184)
                        if (chosen) Box(Modifier.align(Alignment.TopEnd).padding(7.dp)
                            .size(38.dp).background(gold, pill), Alignment.Center) { WpIconView(WpIcons.check, 24f, canvas) }
                    }
                    Spacer(Modifier.height(18.dp))
                    ThreadTitle(titles[id], 24, FontWeight.Medium, color = if (chosen) gold else ink)
                    ThreadTitle(c.journey.limit(id), 21, color = wp.colors.text2)
                }
            }
        }
    }
}
