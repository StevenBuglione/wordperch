package wordperch.ui.catalog.preview

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

import androidx.compose.foundation.lazy.LazyListState
import wordperch.ui.catalog.preview.JournalPanel.*

internal class JournalLibrary {
    // Only materialize the larger research shelf when the reader opens it.
    val samples by lazy {
        val themes = listOf("Time","Memory","Identity","Evidence","Change","Trust","Choice","Belonging")
        val questions = listOf("Who gets to tell the story?", "What did I assume at first?", "What does the title leave out?",
            "How much does the setting explain?", "An image worth revisiting", "A change in perspective",
            "Where does the tension come from?", "An unexpected parallel", "What remains uncertain?", "The strongest piece of evidence")
        List(240) { index ->
            val id = index % 24
            val chapter = index / 24 + 1
            val topic = themes[(id + chapter) % themes.size]
            val book = sampleBooks[id]
            val prompt = questions[(id * 3 + chapter - 1) % questions.size]
            val line = book.excerpt
            val word = line.split(" ").filter { it.length > 3 }.let { it[index % it.size] }.trimEnd('.',',','?')
            JournalPage("$word · " + prompt, prompt + " Read “" + word +
                "” again in light of " + topic.lowercase() + ".", id, chapter, "",
                device = listOf("Web","Phone","Tablet")[id%3], tag = topic).apply {
                folder = if (chapter % 2 == 1) "Questions" else "Reading group"
            }
        }
    }
    val position = LazyListState()
    var previousFilter = emptyList<String>()
    val saved = mutableStateMapOf<String, JournalView>()
    val groups = mutableStateMapOf<String,List<JournalPage>>()
    var activeGroup by mutableStateOf("")
    val name = TextFieldState()
    val selection = mutableStateListOf<JournalPage>()
    var selecting by mutableStateOf(false)
    val bulkTag = TextFieldState()
    val recent = mutableStateListOf<JournalPage>()
    val tagged = mutableStateListOf<JournalPage>()
    var lastTag by mutableStateOf("")
    fun tag() {
        val tag = bulkTag.text.toString().trim()
        if (tag.isBlank()) return
        tagged.clear()
        tagged.addAll(selection.filter { tag !in it.topics })
        tagged.forEach { it.extraTags.add(tag) }
        lastTag = tag
        clearSelection()
    }
    fun clearSelection() { selection.clear(); selecting = false }
    fun undoTag() {
        tagged.forEach { it.extraTags.remove(lastTag) }
        tagged.clear()
    }
}

internal class JournalView(n: Journal) {
    private val query = n.query.text.toString()
    private val book = n.book
    private val tag = n.tag
    private val folder = n.folder
    private val series = n.series
    private val device = n.device
    private val color = n.color
    private val kind = n.kind
    private val group = n.group
    private val active = n.shelves.activeGroup
    fun restore(n: Journal) {
        n.reset()
        n.query.setTextAndPlaceCursorAtEnd(query)
        n.search = query.isNotBlank()
        n.book = book; n.tag = tag; n.folder = folder; n.series = series
        n.device = device; n.color = color; n.kind = kind; n.group = group
        n.shelves.activeGroup = active
        n.panel = null
        n.desk.navigator = true
        n.desk.show(null)
    }
}

internal fun Journal.browse(groupName: String = "All notes") {
    reset()
    search = false
    group = groupName
    panel = null
    desk.navigator = true
    desk.show(null)
}

@Composable
internal fun NotebookPlaces(c: Conversation) {
    val n = c.journey.journal
    val lib = n.shelves
    fun open() { if (c.journey.current == Place.EDITOR) c.returnToJournal() }
    Option("New loose note", "Inbox · No book attached", WpIcons.penLine) {
        n.panel = null
        c.newNote(loose = true)
    }
    for (group in listOf("All notes", "Inbox", "Recent", "Pinned", "Highlights", "From Ask")) {
        Option(group, selected = n.group == group && !n.filtered) {
            open(); n.browse(group)
        }
    }
    if (lib.saved.isNotEmpty() || lib.groups.isNotEmpty()) Section("Collections")
    for ((name, filter) in lib.saved) Link(WpIcons.search, name, false) { open(); filter.restore(n) }
    for ((name,_) in lib.groups) Link(WpIcons.library, name, false) {
        open(); n.browse("Saved group"); lib.activeGroup = name
    }
    if (n.desk.collection.isNotEmpty()) Link(WpIcons.library,n.desk.collectionName.text.toString()) { open(); n.openCollection() }
    Section("Topics")
    for ((label, uses) in n.library.flatMap { it.topics }.groupingBy { it }.eachCount().entries.sortedByDescending { it.value }) {
        Option(label, "$uses notes", WpIcons.bookmark) { open(); n.browse(); n.tag = label }
    }
    Section("Books")
    for ((id,entries) in n.library.filterNot { it.loose }.groupBy { it.book }) {
        Row(Modifier.fillMaxWidth().action(titles[id],shape) {
            open(); n.browse(); n.book = id
        }.padding(8.dp),verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(14.dp)) {
            Jacket(id,33)
            ThreadTitle(titles[id],17,modifier=Modifier.weight(1f))
            ThreadTitle(entries.size.toString(),15,color=dim)
        }
    }
    for (label in n.library.mapNotNull { sampleBooks[it.book].series }.distinct())
        Link(WpIcons.library,label,false) { open(); n.browse(); n.series = label }
    val folders = n.library.map { it.folder }.filter(String::isNotBlank).distinct()
    if (folders.isNotEmpty()) Section("Folders")
    for (label in folders) Link(WpIcons.notebookPen,label,false) { open(); n.browse(); n.folder = label }
}

@Composable
internal fun SaveJournalView(c: Conversation, dynamic: Boolean) {
    val n=c.journey.journal
    val lib = n.shelves
    val selected = lib.selection
    if (dynamic) Prose("New matches will appear automatically.")
    else {
        Section("Selected · " + selected.size)
        selected.take(4).forEach { ThreadTitle(it.name,16) }
        if (selected.size > 4) ThreadTitle("And " + (selected.size-4) + " more",15,color=dim)
    }
    Field(lib.name, if (dynamic) "Search name" else "Collection name", icon = WpIcons.library)
    val name = lib.name.text.toString().trim()
    if (name.isNotEmpty() && (dynamic || selected.isNotEmpty())) {
        val exists = name in lib.saved || name in lib.groups
        if (exists) WpText("Choose a new name.",15f,gold)
        else Link(WpIcons.check,if (dynamic) "Save search" else "Create collection") {
            if (dynamic) lib.saved[name] = JournalView(n)
            else {
                lib.groups[name] = selected.toList()
                lib.clearSelection()
                n.browse("Saved group"); lib.activeGroup = name
            }
            n.panel = null
            lib.name.setTextAndPlaceCursorAtEnd("")
        }
    }
    if (!dynamic && selected.isNotEmpty()) {
        for ((name,list) in lib.groups) Link(WpIcons.plus,"Add to $name",false) {
            lib.groups[name] = (list + selected).distinct()
            lib.clearSelection()
            n.panel = null
        }
        if (selected.size>=2) {
            Section("Write from these notes")
            Option("Build a synthesis page","Group by topic, keep the sources and leave space for your own conclusions.",WpIcons.notebookPen) {
                val page=n.synthesize(name,selected.toList())
                lib.clearSelection()
                lib.name.setTextAndPlaceCursorAtEnd("")
                c.openNote(page)
            }
        }
        Section("Add topic")
        Field(lib.bulkTag,"Topic for selected notes",icon=WpIcons.bookmark)
        val tag = lib.bulkTag.text.toString().trim()
        val count = selected.count { tag !in it.topics }
        if (tag.isNotEmpty() && count > 0) Link(WpIcons.check,"Add $tag to $count") {
            lib.tag(); n.panel = null
        }
    }
}

@Composable
internal fun JournalDestination(n: Journal) {
    val page = n.current
    Option("Inbox", "No book attached", WpIcons.notebookPen, selected = page.loose) {
        page.loose = true; n.panel = null
    }
    Section("Book journals")
    for ((i,b) in sampleBooks.take(24).withIndex()) {
        Option(b.title,b.author,selected = !page.loose && page.book == i) {
            page.loose = false
            if (page.book != i) { page.book = i; page.chapter = 1 }
            n.panel = null
        }
    }
}
