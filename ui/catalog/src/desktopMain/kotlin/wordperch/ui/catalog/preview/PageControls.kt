package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

import wordperch.ui.catalog.preview.JournalPanel.*

@Composable
internal fun InsertOptions(c: Conversation) {
    val n = c.journey.journal
    val p = n.current
    val b = p.draft.active
    ThreadTitle(if (b.text.text.isBlank()) "At the current line" else "At “" + b.label.take(36) + "”",15,color=dim)
    Option("Page templates", "Fiction, argument, Cornell notes or one idea", WpIcons.notebookPen) { n.panel = PATTERN }
    Option("Research", "Compare sources, map ideas or build a timeline", WpIcons.sparkles) { n.panel = JournalPanel.RESEARCH }
    for (kind in tools) {
        Option(kind, icon = when (kind) {
            "Checklist" -> WpIcons.circleCheck
            "Heading" -> WpIcons.type
            "Link to note" -> WpIcons.link
            "Link to character" -> WpIcons.users
            "Table" -> WpIcons.layoutGrid
            "Divider" -> WpIcons.minus
            else -> WpIcons.textQuote
        }) {
            n.panel = when (kind) {
                "Link to note" -> LINK
                "Passage" -> REFERENCE
                else -> {
                    p.insert(NoteBlock(kind))
                    null
                }
            }
        }
    }
}

@Composable
internal fun FormatOptions(c: Conversation) {
    val n = c.journey.journal
    val p = n.current
    val b = p.draft.active
    if (b.writable) {
        Section(if (p.draft.selected.isBlank()) "Current paragraph" else "Selected words")
        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            listOf("Bold","Italic","Highlight").forEach { name ->
                Box(Modifier.weight(1f).height(48.dp).background(tile,shape).action(name,shape) {
                    p.styleText(name); n.panel = null
                },contentAlignment=Alignment.Center) {
                    ThreadTitle(name,15,if (name=="Bold") FontWeight.Bold else FontWeight.Normal,color=if(name=="Highlight") gold else ink)
                }
            }
        }
        if (p.writing().size > 1) Option("Select across paragraphs","Edit consecutive text together",WpIcons.type) {
            n.panel = null
            p.draft.continuous = ContinuousWriting(p)
        }
        if (b.text.text.isNotBlank()) Option("Create linked idea",icon=WpIcons.link) { n.panel=EXTRACT }
        for (kind in proseKinds) Option(kind,selected=b.kind == kind) { p.styleText(kind); n.panel=null }
        Row {
            if (b.depth > 0) Link(WpIcons.chevronLeft,"Outdent") { b.depth--; n.panel=null }
            if (b.depth < 3) Link(WpIcons.chevronRight,"Indent") { b.depth++; n.panel=null }
        }
    }
    Option("Arrange blocks",icon=WpIcons.gripVertical) { c.journey.organizing=true; n.panel=null }
    Option("Page outline",icon=WpIcons.list) { n.panel=null; n.desk.show(Margin.OUTLINE) }
}

@Composable
internal fun NotePicker(c: Conversation) {
    val n=c.journey.journal
    val p=n.current
    val search=rememberTextFieldState()
    val requester = remember { FocusRequester() }
    Field(search,"Find a page or heading",searchFocus=requester)
    LaunchedEffect(Unit) { requester.requestFocus() }
    fun link(other: JournalPage, destination: NoteBlock? = null) {
        val field = p.draft.active.text
        val end = field.selection.end
        if (field.selection.collapsed && end >= 2 && field.text.substring(end-2,end) == "[[") {
            field.edit { delete(end-2,end); selection = TextRange(end-2) }
        }
        if (other !in p.links) p.links.add(other)
        p.insert(NoteBlock("Link to note",other).apply { this.destination=destination })
        n.panel=null
    }
    val matches=n.library.filter { it != p && it.searchable().any { word -> word.contains(search.text.trim(),true) } }
    if (matches.isEmpty()) Prose("No matching pages.")
    for (other in matches.take(18)) {
        Option(other.name,other.location,WpIcons.link,selected=other in p.links) {
            link(other)
        }
        if (search.text.isNotBlank()) for (heading in other.order.filter { it.writable && it.label.contains(search.text,true) }) {
            Link(WpIcons.type,heading.label,false) {
                link(other,heading)
            }
        }
    }
}

@Composable
internal fun SelectPassage(c: Conversation) {
    val n=c.journey.journal
    val p=n.current
    val search=rememberTextFieldState()
    Field(search,"Search saved passages")
    val excerpts = (listOf(p) + n.pages + sampleBooks.take(24).mapIndexed { id,book ->
        JournalPage(book.title,"",id,1,book.excerpt)
    }).filter { it.source.isNotBlank() }.distinctBy { it.source }
    val found=excerpts.filter {
        (titles[it.originBook]+" "+it.source).contains(search.text.trim(),true)
    }
    if (found.isEmpty()) Prose("No matching passages.")
    for (entry in found.take(12)) {
        Option(entry.sourceLocation,entry.source,WpIcons.textQuote) {
            p.insert(NoteBlock("Passage").apply { citation=entry })
            n.panel=null
        }
    }
}

@Composable
internal fun PageTools(c: Conversation) {
    val n = c.journey.journal
    val p = n.current
    val d = n.desk
    val wide = view.split && !view.short
    p.draft.previousWriting?.let { old -> Link(WpIcons.rotateCcw,"Undo text edit") { old.undo() } }
    if (p.draft.notice.isNotBlank()) Link(WpIcons.x,p.draft.notice,false) { p.draft.notice="" }
    if (p.draft.removed != null) Link(WpIcons.rotateCcw,"Undo removal") { p.restoreBlock() }
    if (d.live != null && (d.margin != Margin.VOICE || n.focus)) {
        VoiceStrip(c) { n.focus=false;d.show(Margin.VOICE) }
    }
    if (n.focus) return
    Row(Modifier.padding(vertical=if(view.short) 1.dp else 5.dp)
        .then(if (wide) Modifier.fillMaxWidth() else Modifier.frost())
        .horizontalScroll(rememberScrollState()).padding(horizontal=3.dp),
        verticalAlignment=Alignment.CenterVertically) {
        @Composable fun item(icon: WpIcon, label: String, shown: String = "", click: () -> Unit) {
            if (shown.isBlank() || !wide) Button(icon,label,flat=true,glyph=19,click=click)
            else Row(Modifier.height(44.dp).action(label,click=click).padding(horizontal=10.dp),
                verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(7.dp)) {
                WpIconView(icon,18f,ink)
                ThreadTitle(shown,15)
            }
        }
        item(WpIcons.plus,"Insert","Insert") { n.panel=INSERT }
        item(WpIcons.type,"Format","Format") { n.panel=FORMAT }
        item(WpIcons.link,"Connections") { n.suggestLink(n.related()) }
        item(WpIcons.lightbulb,"Make a card") { n.prepareCard(p.draft.selected) }
        if (wide) item(WpIcons.list,"Page outline") { d.show(Margin.OUTLINE) }
        item(WpIcons.mic,"Dictate") { d.show(Margin.DICTATE) }
        Spacer(Modifier.width(1.dp).height(18.dp).background(hairline))
        Row(Modifier.action("Voice editor") { d.show(Margin.VOICE) }.height(44.dp).padding(horizontal=10.dp),
            verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(7.dp)) {
            WpIconView(WpIcons.audioLines,19f,gold)
            ThreadTitle("Ask",16,FontWeight.Medium,color=gold)
        }
    }
    if (wide) Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
}
