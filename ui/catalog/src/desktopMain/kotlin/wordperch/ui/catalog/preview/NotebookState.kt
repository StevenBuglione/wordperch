package wordperch.ui.catalog.preview

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import wordperch.ui.catalog.preview.Place.*

/** Session-local fixtures. A note owns its draft, selection, links and scroll position across panes. */
internal class JournalPage(
    title: String, thought: String, book: Int, chapter: Int, source: String,
    val author: String = "You", val thread: Int = -1, val kind: String = "Note",
    val device: String = "Phone", val color: String = "Gold", tag: String = "Trust",
) {
    var book by mutableIntStateOf(book)
    var chapter by mutableIntStateOf(chapter)
    var loose by mutableStateOf(false)
    val location get() = if (loose) "Inbox" else titles[book] + "  ·  Ch. " + chapter
    var edit by mutableStateOf(JournalEdit())
    val accepted = mutableListOf<JournalEdit>()
    fun nextProposal(): JournalEdit {
        if (edit.stage==VoiceStage.APPLIED) accepted.add(edit)
        val turns = edit.session.turns.toList()
        edit = JournalEdit().also { it.session.turns.addAll(turns) }
        return edit
    }
    var guide by mutableStateOf<TideGuide?>(null)
    val prompt by lazy { RecallPrompt(this) }
    val extraTags = mutableStateListOf<String>()
    val topics get() = (listOf(tag) + extraTags).filter { it.isNotBlank() }.distinct()
    val originBook = book
    val originChapter = chapter
    val sourceLocation get() = "Chapter " + originChapter + "   ·   " + titles[originBook]
    fun searchable() = listOf(name, location, text.text.toString(), source, folder, author) +
        topics + parts.flatMap { it.words() } +
        (guide?.let { listOf(it.story.text.toString(), it.science.text.toString(), prompt.question.text.toString()) } ?: emptyList())
    var source by mutableStateOf(source)
    val heading = TextFieldState(title)
    val text get() = draft.first.text
    val name get() = heading.text.toString().ifBlank { "Untitled" }
    var pinned by mutableStateOf(false)
    var dismissed by mutableStateOf(false)
    var synced by mutableStateOf(false)
    var tag by mutableStateOf(tag)
    var folder by mutableStateOf("")
    var previous by mutableStateOf<String?>(null)
    var previousTitle by mutableStateOf<String?>(null)
    var applied by mutableStateOf<String?>(null)
    val parts = mutableStateListOf<NoteBlock>()
    val draft = PageDraft(TextFieldState(thought))
    val order get() = parts.toMutableList().apply { add(draft.firstAt.coerceIn(0,size), draft.first) }
    val links = mutableStateListOf<JournalPage>()
    val scroll = ScrollState(0)
    fun revise(words: String, title: String? = null) {
        previous = text.text.toString()
        previousTitle = if (title == null) null else heading.text.toString()
        text.setTextAndPlaceCursorAtEnd(words)
        if (title != null) heading.setTextAndPlaceCursorAtEnd(title)
        applied = words
    }
    fun undo() {
        previous?.let { text.setTextAndPlaceCursorAtEnd(it) }
        previousTitle?.let { heading.setTextAndPlaceCursorAtEnd(it) }
        previousTitle = null
        previous = null
        applied = null
    }
}

internal enum class JournalPanel(val label: String) {
    FORMAT("Format"), REFERENCE("Add a passage"), RESEARCH("Research"), FILING("Move to journal"),
    COLLECTIONS("Collections"), SAVE_SEARCH("Save search"), SOURCES("Sources & links"), FILE("File note"), OUTPUT("Export preview"), INSERT("Insert"), INDEX("Browse notebook"), MORE("Note options"),
    TOOLS("Notebook"), FILTER("Filter"), ORGANIZE("Organize notes"), LINK("Link to note"),
    ASK("Ask about this note"), PASSAGE("Source passage")
}

internal class Journal {
    val pages = mutableStateListOf(
        JournalPage("A promise kept", NOTE, 0, 6, moments[1].passage).apply { pinned = true },
        JournalPage("A map that tells time", "Elin’s marks count the hours left before the crossing closes.", 0, 7, PASSAGE, tag = "Time"),
        JournalPage("The pull of the Moon", "Compare this with Mara’s deadline at the crossing.", 3, 1, sampleBooks[3].excerpt,
            kind = "Highlight", device = "Tablet", color = "Blue", tag = "Time"),
        JournalPage("The silent lighthouse", "Why does losing the light bring her back?", 1, 1, sampleBooks[1].excerpt,
            device = "Web", color = "Rose", tag = "Home"),
        JournalPage("One last harvest", "Every tree has a memory. Which one will the family keep?", 2, 1, sampleBooks[2].excerpt,
            kind = "Highlight", device = "Web", tag = "Home"),
        JournalPage("The last tram", "A photograph is another kind of map.", 5, 1, sampleBooks[5].excerpt,
            kind = "Highlight", color = "Blue", tag = "Memory"),
    )
    init {
        pages[0].links.add(pages[1])
        pages[0].parts.add(NoteBlock("Heading").apply { text.setTextAndPlaceCursorAtEnd("An hour after the bell") })
        pages[0].parts.add(NoteBlock("Paragraph").apply {
            text.setTextAndPlaceCursorAtEnd("I thought the key was the important part. Reading it again, I keep coming back to the hour Jory could have spent anywhere else.")
        })
        pages[1].links.add(pages[2])
    }
    var current by mutableStateOf(pages.first())
    private val trail = mutableStateListOf<JournalPage>()
    val previousPage get() = trail.lastOrNull()
    fun follow(page: JournalPage) {
        if (page != current) {
            val index = trail.indexOf(page)
            if (index < 0) trail.add(current)
            else while (trail.size > index) trail.removeLast()
        }
        select(page)
    }
    fun clearTrail() = trail.clear()
    val query = TextFieldState()
    val listScroll = ScrollState(0)
    var panel by mutableStateOf<JournalPanel?>(null)
    var focus by mutableStateOf(false)
    val desk = JournalDesk()
    val practice = PracticeDesk()
    val shelves = JournalLibrary()
    val library get() = pages + shelves.samples
    var sources: Boolean
        get() = desk.margin == Margin.SOURCE
        set(value) { desk.show(if (value) Margin.SOURCE else null) }
    var search by mutableStateOf(false)
    var group by mutableStateOf("All notes")
    var color by mutableStateOf("")
    var kind by mutableStateOf("")
    var device by mutableStateOf("")
    var book by mutableStateOf<Int?>(null)
    var tag by mutableStateOf("")
    var folder by mutableStateOf("")
    var series by mutableStateOf("")
    val collection get() = book?.let { titles[it] } ?: tag.ifBlank { folder.ifBlank { series.ifBlank { when (group) {
        "Collection" -> desk.collectionName.text.toString().ifBlank { "Collection" }
        "Saved group" -> shelves.activeGroup
        else -> group
    } } } }
    var format by mutableStateOf("Markdown")
    var exportNotes by mutableStateOf(false)
    var tvMode by mutableStateOf("")
    var card by mutableIntStateOf(0)
    var revealed by mutableStateOf(false)
    var organization by mutableStateOf(false)
    val selectedChanges = mutableStateListOf("Link the two notes", "Add the tag")
    val first = pages[0]
    val second = pages[1]
    val science = pages[2]
    val filtered get() = color.isNotEmpty() || kind.isNotEmpty() || device.isNotEmpty() || book != null || tag.isNotEmpty() || folder.isNotEmpty() || series.isNotEmpty()
    fun reset() {
        query.setTextAndPlaceCursorAtEnd("")
        group = "All notes"
        book = null
        tag = ""
        folder = ""
        series = ""
        device = ""
        kind = ""
        color = ""
    }
    fun results(highlights: Boolean = false): List<JournalPage> = (if (highlights) pages else library).filter { p ->
        (if (highlights) p.source.isNotEmpty() else when (group) {
            "Collection" -> p in desk.collection
            "Inbox" -> p.loose
            "Recent" -> p in shelves.recent
            "Saved group" -> p in shelves.groups[shelves.activeGroup].orEmpty()
            "Pinned" -> p.pinned
            "From Ask" -> p.thread >= 0 || p.author == "Agent"
            "Highlights" -> p.kind == "Highlight"
            else -> true
        }) && (book == null || !p.loose && book == p.book) && (color.isBlank() || color == p.color) &&
            (kind.isBlank() || kind == p.kind) && (device.isBlank() || device == p.device) &&
            (tag.isBlank() || tag in p.topics) && (folder.isBlank() || folder == p.folder) &&
            (series.isBlank() || sampleBooks[p.book].series == series) &&
            (query.text.isBlank() || p.searchable().any { it.contains(query.text.trim(), ignoreCase = true) })
    }.let { result ->
        when {
            group == "Recent" -> result.sortedBy { shelves.recent.indexOf(it) }
            book != null -> result.sortedBy { it.chapter }
            else -> result.sortedByDescending { it.pinned }
        }
    }

    fun select(page: JournalPage) {
        if (current != page) {
            desk.stop()
            desk.textOnly = false
            desk.passage = null
            if (desk.margin != Margin.SOURCE) desk.show(null)
        }
        current = page
        panel = null
    }
    fun add(page: JournalPage) {
        reset()
        clearTrail()
        pages.add(0, page)
        select(page)
    }
    private var addedTime = false
    private var createdLink = false
    fun organize() {
        if (organization) {
            if (createdLink) first.links.remove(science)
            if (addedTime) first.extraTags.remove("Time")
        } else {
            createdLink = "Link the two notes" in selectedChanges && science !in first.links
            if (createdLink) first.links.add(science)
            addedTime = "Add the tag" in selectedChanges && "Time" !in first.topics
            if (addedTime) first.extraTags.add("Time")
        }
        organization = !organization
    }
    fun close(place: Place?): Boolean = when {
        place == DUE && desk.card != null -> closePracticeStep()
        panel != null -> { panel = null; true }
        tvMode.isNotEmpty() -> { tvMode = ""; true }
        place !in listOf(EDITOR, OUTLINE, BOOKS) -> false
        focus -> { focus = false; true }
        desk.margin != null -> { desk.show(null); true }
        previousPage != null -> { select(trail.removeLast()); true }
        search && place == BOOKS -> { search = false; query.setTextAndPlaceCursorAtEnd(""); true }
        else -> false
    }
}

internal fun Conversation.openNote(page: JournalPage, linked: Boolean = false) {
    val n = journey.journal
    if (linked) n.follow(page) else {
        n.clearTrail()
        n.select(page)
    }
    if (!linked) {
        n.desk.navigator = n.desk.pinned
        n.search = n.query.text.isNotBlank()
    }
    n.shelves.recent.remove(page)
    n.shelves.recent.add(0,page)
    val term = n.query.text.toString().trim()
    if (term.isNotEmpty()) {
        page.draft.match = term
        page.order.firstOrNull { it.words().any { word -> word.contains(term,true) } }?.let { page.reveal(it); page.draft.jump(it) }
    }
    journey.organizing = false
    visit(EDITOR)
}

internal fun Conversation.newNote(fromReader: Boolean = false, loose: Boolean = !fromReader && journey.journal.book == null) {
    val id = if (fromReader) journey.book else journey.journal.book ?: journey.journal.current.book
    val page = JournalPage("", "", id, journey.chapterOf(id), if (fromReader) journey.sampleText else "", tag = "")
    page.loose = loose
    journey.journal.add(page)
    page.draft.jump(page.draft.first, write = true)
    openNote(page)
}

internal fun Conversation.returnToJournal() {
    val j = journey
    j.journal.clearTrail()
    j.journal.panel = null
    j.journal.focus = false
    j.journal.desk.stop()
    j.journal.desk.navigator = null
    j.journal.sources = false
    j.organizing = false
    if (j.fromOutsideNotebook) j.back() else if (j.current != BOOKS) visit(BOOKS)
}

internal fun Conversation.discussNote() {
    val page = journey.journal.current
    journey.journal.panel = null
    newAsk()
    chooseBooks(AskBooks(listOf(page.book)))
    attachClip(page.name)
    draft = "What does this passage add to my note?"
}
