package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.font.FontWeight
import wordperch.ui.catalog.preview.JournalPanel.*
import androidx.compose.ui.text.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

internal val tools = listOf("Heading", "Paragraph", "Passage", "Checklist", "Link to note", "Link to character", "Callout", "Table", "Divider")
internal const val suggested = "Jory stayed past his watch without being asked. I read that choice as a sign of trust."

@Composable
internal fun PaperField(state: TextFieldState, title: Boolean) {
    BasicTextField(state, Modifier.fillMaxWidth().padding(vertical = 10.dp),
        textStyle = TextStyle(ink, if (title) titleSize.sp else (bodySize + 2).sp,
            fontFamily = if (title) wp.book else wp.ui, lineHeight = (if (title) titleSize * 1.1f else bodySize * 1.55f).sp),
        cursorBrush = SolidColor(gold), decorator = { inner -> Box {
            if (state.text.isEmpty()) WpText(if (title) "Untitled" else "Write a thought…", if (title) titleSize else bodySize, dim, book=title)
            inner()
        } })
}

@Composable
internal fun JournalSource(c: Conversation) {
    val n = c.journey.journal
    val page = n.current
    if (page.source.isNotEmpty()) Quote(page.sourceLocation, page.source) {
        n.panel = null
        val index = moments.indexOfFirst { it.chapter == page.originChapter }
        if (page.originBook == 0 && index >= 0 && moments[index].passage == page.source) c.study.show(StudyPage.PASSAGE, index)
        else n.panel = JournalPanel.PASSAGE
    } else Link(WpIcons.bookOpen, "Add a passage") { n.panel = REFERENCE }
}

internal val sidebarGlyph = WpIcon("journal-sidebar", listOf("M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2", "M9 4v16"))

@Composable
internal fun Document(c: Conversation, modifier: Modifier, list: Boolean) {
    val j = c.journey
    val n = j.journal
    val p = n.current
    val desk = n.desk
    val wide = view.split
    val short = view.h <= 630
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().height(if (short) 48.dp else 60.dp), verticalAlignment = Alignment.CenterVertically) {
            if (!n.focus) {
                if (n.previousPage != null) Button(WpIcons.chevronLeft, "Previous note", flat = true) { c.back() }
                else if (!wide || j.fromOutsideNotebook) Button(WpIcons.chevronLeft,
                    if (j.fromOutsideNotebook) "Return to source" else "All notes", flat = true) { c.returnToJournal() }
                if (wide) Button(sidebarGlyph, if (list) "Collapse sidebar" else "Show sidebar", flat = true) {
                    desk.navigator = !list
                    if (list) desk.pinned = false
                }
            }
            ThreadTitle(if (desk.offline) "Saved on device" else if (n.focus) p.location else
                if (p.author == "Agent") "From Ask" else "Reading journal", 15,
                modifier = Modifier.weight(1f), color = wp.colors.text2)
            if (!n.focus) {
                if (wide && !list) Button(WpIcons.search, "Search notebook", flat = true) {
                    desk.navigator = true; n.search = true
                }
                if (!n.sources) Button(WpIcons.bookOpen, "Sources & links", flat = true) { n.sources = true }
                Button(WpIcons.ellipsis, "Note options", flat = true) { n.panel = MORE }
            }
            if (wide || n.focus) Button(if (n.focus) WpIcons.x else expand, if (n.focus) "Leave focus" else "Focus on note",
                flat = true, glyph = 18) { n.focus = !n.focus }
            else Button(WpIcons.check, "Save draft", solid = true, size = 36) { c.returnToJournal() }
        }
        if (wide && !short) PageTools(c)
        p.draft.pin?.takeIf { !n.focus }?.let { pinned ->
            Row(Modifier.fillMaxWidth().padding(vertical=8.dp),verticalAlignment=Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    ThreadTitle(pinned.sourceLocation,14,color=gold)
                    WpText(pinned.source,16f,ink,book=true)
                }
                Button(WpIcons.x,"Unpin passage",flat=true) { p.draft.pin=null }
            }
        }
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(p.scroll).padding(vertical = if (short) 3.dp else 16.dp)) {
            if (!n.focus) Row(Modifier.fillMaxWidth().heightIn(min=44.dp), verticalAlignment = Alignment.CenterVertically) {
                Row(Modifier.weight(1f).action("Choose journal",shape) { n.panel=FILING },
                    verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(10.dp)) {
                    if (p.loose) WpIconView(WpIcons.notebookPen,20f,gold) else Jacket(p.book,if(short) 26 else 31)
                    Column(Modifier.weight(1f)) {
                        ThreadTitle(p.location,15,FontWeight.Medium,color=gold)
                        val info = (listOf(p.author) + p.topics + p.folder).filter { it.isNotBlank() }
                        ThreadTitle(info.joinToString("  ·  "),14,color=wp.colors.text2)
                    }
                    WpIconView(WpIcons.chevronDown,15f,dim)
                }
                Button(WpIcons.star,if (p.pinned) "Unpin" else "Pin", flat=true,glyph=18) {p.pinned=!p.pinned}
            }
            PaperField(p.heading,true)
            if (!n.focus && p.guide == null && p.source.isNotEmpty()) JournalSource(c)
            if (j.organizing) Link(WpIcons.check,"Done arranging") { j.organizing=false }
            val hidden = if (j.organizing) emptySet() else p.order.filter { it.folded }.flatMap { p.section(it) }.toSet()
            p.order.forEachIndexed { i,b ->
                if (b in hidden) return@forEachIndexed
                key(b.text) {
                    if (p.edit.pending && p.edit.anchor(p) === b) RevisionMark(n,before=true)
                    DocumentBlock(c,p,b,i)
                    if (p.edit.pending && p.edit.anchor(p) === b) RevisionMark(n)
                }
            }
            if (p.guide != null) GuideBlock(c,p,checkNotNull(p.guide))
            if (p.thread >= 0) Link(WpIcons.messageCircle, if (desk.offline) "Reconnect to Ask" else "Open conversation") {
                desk.offline = false
                c.newAsk()
                c.openSession(p.thread)
            }
            if (p.previous != null && !(p.edit.stage == VoiceStage.APPLIED && p.edit.reviseWords)) {
                if (p.applied == p.text.text.toString()) Link(WpIcons.rotateCcw, "Undo suggestion") { p.undo() }
                else Link(WpIcons.history, "Compare earlier draft") { c.visit(REVISIONS) }
            }
            if (!n.focus && desk.margin != Margin.SOURCE && p.guide == null && p.links.isNotEmpty() && p.parts.none { it.kind == "Link to note" }) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    ThreadTitle("Related", 16, FontWeight.Medium, Modifier.weight(1f), wp.colors.text2)
                    Link(WpIcons.link, "Explore links") { n.suggestLink(n.related()) }
                }
                p.links.forEach { linked ->
                    Row(Modifier.fillMaxWidth().action(linked.name, shape) { c.openNote(linked, linked = true) }
                        .padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                        Jacket(linked.book, 37)
                        Column(Modifier.weight(1f)) {
                            ThreadTitle(linked.name, 17, FontWeight.Medium)
                            ThreadTitle(linked.text.text.toString(), 15, color = wp.colors.text2)
                        }
                        WpIconView(WpIcons.chevronRight, 17f, dim)
                    }
                }
            }
        }
        if (!wide || short) PageTools(c)
    }
}

@Composable
internal fun Writing(c: Conversation, p: Place) {
    val j = c.journey
    when (p) {
        BOOKS, EDITOR, OUTLINE -> Notebook(c, p)
        BLOCK -> Shell(c, "Notebook", "Add to this page", "Choose a block to insert at the end of the document.", WpIcons.plus) {
            tools.forEachIndexed { index, name -> Item(name, first = index == 0) { j.blocks.add(NoteBlock(name)); c.back() } }
        }
        PROPOSE, CONFLICT -> JournalReview(c, p == CONFLICT)
        HIGHLIGHTS, EXPORT -> Clippings(c, p == EXPORT)
        ANCHOR -> Shell(c, "Moved passage", "Is this the same line?", "A different edition has new page numbers.", WpIcons.mapPin) {
            Quote("Saved · Chapter 6", moments[1].passage)
            Quote("Closest match · Page 84", "Jory was still at the gate. He had stayed long past his watch…")
            j.switch("Use the new location", "The old reference is preserved", true)
            Action(WpIcons.check, "Done") { c.back() }
        }
        WORDS -> Shell(c, "Notebook", "Vocabulary", "Words you’ve saved in context", WpIcons.wholeWord) {
            if (j.enabled("Save word")) c.to(WORD, "The regular rise and fall of the sea", WpIcons.bookmark, label = "Tide")
            Item("Watch", "A period of duty · Chapter 6", WpIcons.bookOpen, true) { c.study.show(StudyPage.PASSAGE,1) }
            c.to(BANK, "Practice in context", WpIcons.lightbulb)
            c.to(WORD, "Look up another word", WpIcons.search)
        }
        DUE -> j.journal.desk.card?.let { JournalRecall(c, it) } ?: JournalReviewCard(c)
        else -> error("Unknown writing view")
    }
}
