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
internal const val suggested = "Jory earns Mara’s trust by staying at the gate when no one is watching."

@Composable
internal fun PaperField(state: TextFieldState, title: Boolean) {
    BasicTextField(state, Modifier.fillMaxWidth().padding(vertical = 10.dp),
        textStyle = TextStyle(ink, if (title) titleSize.sp else (bodySize + 2).sp,
            fontFamily = if (title) wp.book else wp.ui, lineHeight = (if (title) titleSize * 1.1f else bodySize * 1.55f).sp),
        cursorBrush = SolidColor(gold), decorator = { inner -> Box {
            if (state.text.isEmpty()) WpText(if (title) "Untitled" else "Write a thought…", bodySize, dim)
            inner()
        } })
}

/** Each insert owns its text, so reordering never swaps edits or checklist state. */
internal class NoteBlock(val kind: String, val linked: JournalPage? = null) {
    val text = TextFieldState(when (kind) {
        "Heading" -> "What changed?"
        "Checklist" -> "Revisit Chapter 6"
        "Callout" -> moments[0].detail
        "Table" -> "The promise"
        else -> ""
    })
    val column = TextFieldState("Chapter 6")
    var checked by mutableStateOf(false)
}

@Composable
private fun BlockRow(c: Conversation, index: Int, block: NoteBlock, quote: @Composable () -> Unit) {
    val j = c.journey
    val label = block.kind + " " + (index+1)
    Row(Modifier.fillMaxWidth().padding(vertical = 3.dp),verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) {
            when (block.kind) {
                "Paragraph" -> PaperField(block.text, false)
                "Passage" -> quote()
                "Checklist" -> Row(verticalAlignment=Alignment.CenterVertically) {
                    Button(if (block.checked) WpIcons.circleCheck else WpIcons.check,
                        (if (block.checked) "Uncheck " else "Check ") + label,solid=block.checked) { block.checked = !block.checked }
                    Box(Modifier.weight(1f).padding(start=8.dp)) { PaperField(block.text,false) }
                }
                "Heading" -> BasicTextField(block.text,Modifier.fillMaxWidth().padding(vertical=8.dp),
                    textStyle=TextStyle(ink,(bodySize+7).sp,fontFamily=wp.book),cursorBrush=SolidColor(gold))
                "Link to note" -> {
                    val page = block.linked ?: j.journal.second
                    Link(WpIcons.link, page.name) { c.openNote(page, linked = true) }
                }
                "Link to character" -> Link(WpIcons.users,"Mara’s biography") { c.study.show(StudyPage.BIO) }
                "Divider" -> Spacer(Modifier.fillMaxWidth().height(1.dp).background(hairline))
                "Callout" -> Box(Modifier.background(gold.copy(.09f),shape).padding(horizontal=gap)) { PaperField(block.text,false) }
                "Table" -> Row(Modifier.fillMaxWidth().background(hairline,shape),horizontalArrangement=Arrangement.spacedBy(1.dp)) {
                    listOf(block.column,block.text).forEach { cell ->
                        Box(Modifier.weight(1f).background(tile,shape).padding(horizontal=10.dp)) { PaperField(cell,false) }
                    }
                }
            }
        }
        if (j.organizing) {
            if (index>0) Button(WpIcons.arrowUp,"Move up "+label,flat=true) {
                j.blocks.add(index-1,j.blocks.removeAt(index))
            }
            Button(WpIcons.minus,"Remove "+label,flat=true) { j.blocks.remove(block) }
        }
    }
}

@Composable
internal fun JournalSource(c: Conversation) {
    val n = c.journey.journal
    val page = n.current
    if (page.source.isNotEmpty()) Quote("Chapter " + page.chapter + "   ·   " + titles[page.book], page.source) {
        n.panel = null
        val index = moments.indexOfFirst { it.chapter == page.chapter }
        if (page.book == 0 && index >= 0) c.study.show(StudyPage.PASSAGE, index)
        else n.panel = JournalPanel.PASSAGE
    } else Link(WpIcons.bookOpen, "Add a passage") { page.source = sampleBooks[page.book].excerpt }
}

@Composable
internal fun Document(c: Conversation, modifier: Modifier, beside: Boolean) {
    val j = c.journey
    val n = j.journal
    val p = n.current
    val wide = view.split
    val short = view.h <= 630
    Column(modifier, horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth().height(if (short) 50.dp else 62.dp), verticalAlignment = Alignment.CenterVertically) {
            if (!n.focus && n.previousPage != null) Button(WpIcons.chevronLeft, "Previous note", flat = true) { c.back() }
            else if (!view.split && !n.focus) Button(WpIcons.chevronLeft, if (j.fromOutsideNotebook) "Return to source" else "All notes", flat = true) { c.back() }
            else if (view.split && !n.focus && j.fromOutsideNotebook) Button(WpIcons.chevronLeft, "Return to source", flat = true) {
                j.journal.sources = false
                j.back()
            }
            if (view.split && !n.focus && beside && view.w < 1260) Button(menu, "All notes", flat = true) { n.sources = false }
            ThreadTitle(if (n.focus) p.name else if (p.author == "Agent") "From Ask" else "Reading journal", 15,
                modifier = Modifier.weight(1f), color = wp.colors.text2)
            if (!n.focus) {
                if (!beside) Button(WpIcons.bookOpen, "Sources & links", flat = true) {
                    if (wide) n.sources = true else n.panel = JournalPanel.SOURCES
                }
                Button(WpIcons.ellipsis, "Note options", flat = true) { n.panel = MORE }
            }
            if (view.split || n.focus) Button(if (n.focus) WpIcons.x else expand, if (n.focus) "Leave focus" else "Focus on note",
                flat = true, glyph = 18) { n.focus = !n.focus }
            if (!n.focus && !view.split) Button(WpIcons.check, "Save draft", solid = true, size = 38) { c.returnToJournal() }
        }
        Column(Modifier.weight(1f).fillMaxWidth().verticalScroll(p.scroll).padding(vertical = if (short) 5.dp else 16.dp)) {
            if (!n.focus) Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
                Jacket(p.book, if (short) 32 else if (wide) 57 else 44)
                Column(Modifier.weight(1f)) {
                    ThreadTitle(titles[p.book], 17, FontWeight.Medium)
                    ThreadTitle(listOf("Chapter " + p.chapter, p.author, p.tag).filter { it.isNotEmpty() }.joinToString("  ·  "),
                        14, color = wp.colors.text2)
                }
                Button(WpIcons.bookmark, "File note", flat = true, glyph = 19) { n.panel = FILE }
                Button(WpIcons.star, if (p.pinned) "Unpin" else "Pin", flat = !p.pinned, glyph = 18) { p.pinned = !p.pinned }
            }
            if (!n.focus && p.folder.isNotEmpty()) ThreadTitle(p.folder, 14, color = gold)
            Spacer(Modifier.height(if (short) 2.dp else 12.dp))
            PaperField(p.heading, true)
            if (!n.focus && !beside && p.source.isNotEmpty() && p.parts.none { it.kind == "Passage" }) JournalSource(c)
            PaperField(p.text, false)
            if (p.thread >= 0) Link(WpIcons.messageCircle, "Open conversation") {
                c.newAsk()
                c.openSession(p.thread)
            }
            if (p.previous != null) {
                if (p.applied == p.text.text.toString()) Link(WpIcons.rotateCcw, "Undo suggestion") { p.undo() }
                else Link(WpIcons.history, "Compare earlier draft") { c.visit(REVISIONS) }
            }
            if (p.parts.isNotEmpty()) {
                if (j.organizing) Link(WpIcons.check, "Done arranging") { j.organizing = false }
                p.parts.forEachIndexed { index,block ->
                    key(block) { BlockRow(c,index,block) { JournalSource(c) } }
                }
            }
            if (!n.focus && !beside && p.links.isNotEmpty() && p.parts.none { it.kind == "Link to note" }) {
                Section("Related")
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
        if (!n.focus) Row(Modifier.padding(vertical = if (short) 3.dp else 10.dp).frost()
            .horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp, vertical = 2.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(3.dp)) {
            Button(WpIcons.plus, "Insert", flat = true) { n.panel = INSERT }
            Button(WpIcons.link, "Link note", flat = true) { n.panel = LINK }
            Button(WpIcons.messageCircle, "Ask about this note", flat = true) { n.panel = ASK }
            Row(Modifier.action("Suggest") { c.visit(PROPOSE) }.height(44.dp).padding(horizontal = 10.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(7.dp)) {
                WpIconView(WpIcons.sparkles, 19f, gold)
                WpText("Suggest", 16f, ink)
            }
        }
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
        DUE -> JournalReviewCard(c)
        else -> error("Unknown writing view")
    }
}
