package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.catalog.preview.Place.*

private val excerptsForNotes = listOf("Trust is what you do when nobody asks.",
    "One hour for each line.", "Jory was still at the gate.")
private val tools = listOf("Heading", "Passage", "Checklist", "Link to note", "Link to character", "Callout", "Table", "Divider")
private const val suggested = "Jory earns Mara’s trust by staying at the gate when no one is watching."

@Composable
private fun PaperField(state: TextFieldState, title: Boolean) {
    BasicTextField(state, Modifier.fillMaxWidth().padding(vertical = 10.dp),
        textStyle = TextStyle(ink, if (title) titleSize.sp else (bodySize + 2).sp,
            fontFamily = if (title) wp.book else wp.ui, lineHeight = (if (title) titleSize * 1.1f else bodySize * 1.55f).sp),
        cursorBrush = SolidColor(gold), decorator = { inner -> Box {
            if (state.text.isEmpty()) WpText(if (title) "Untitled" else "Write a thought…", bodySize, dim)
            inner()
        } })
}

/** Each insert owns its text, so reordering never swaps edits or checklist state. */
internal class NoteBlock(val kind: String) {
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
                "Passage" -> quote()
                "Checklist" -> Row(verticalAlignment=Alignment.CenterVertically) {
                    Button(if (block.checked) WpIcons.circleCheck else WpIcons.check,
                        (if (block.checked) "Uncheck " else "Check ") + label,solid=block.checked) { block.checked = !block.checked }
                    Box(Modifier.weight(1f).padding(start=8.dp)) { PaperField(block.text,false) }
                }
                "Heading" -> BasicTextField(block.text,Modifier.fillMaxWidth().padding(vertical=8.dp),
                    textStyle=TextStyle(ink,(bodySize+7).sp,fontFamily=wp.book),cursorBrush=SolidColor(gold))
                "Link to note" -> Link(WpIcons.link, "A map that tells time") { c.study.show(StudyPage.MOMENTS,0) }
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
private fun Document(c: Conversation) {
    val j = c.journey
    val quote = @Composable {
        if (j.selectedPassage) Quote("Chapter 7   ·   " + BOOK, PASSAGE) { c.study.show(StudyPage.PASSAGE,2) }
        else Quote("Chapter 6   ·   " + BOOK, moments[1].passage) { c.study.show(StudyPage.PASSAGE, 1) }
    }
    Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
        Top(c, "Notebook") {
            Button(WpIcons.history, "Revisions") { c.visit(CONFLICT) }
            Button(WpIcons.check, "Save draft", solid = true) { c.visit(BOOKS) }
        }
        Row(Modifier.widthIn(max = 1110.dp).weight(1f).fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap * 2)) {
            Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = gap)) {
                Section("Reading journal   /   " + BOOK)
                PaperField(j.noteTitle, true)
                if (!view.wide) quote()
                PaperField(j.note, false)
                if (j.blocks.isNotEmpty()) {
                    Link(WpIcons.list,if (j.organizing) "Done arranging" else "Arrange blocks",false) { j.organizing = !j.organizing }
                }
                j.blocks.forEachIndexed { index,block ->
                    key(block) { BlockRow(c,index,block,quote) }
                }
                if (j.previousNote != null) Link(WpIcons.rotateCcw, "Undo suggestion") {
                    j.note.setTextAndPlaceCursorAtEnd(j.previousNote!!)
                    j.previousTitle?.let { j.noteTitle.setTextAndPlaceCursorAtEnd(it) }
                    j.previousTitle = null
                    j.previousNote = null
                }
            }
            if (view.wide) Column(Modifier.weight(.62f).verticalScroll(rememberScrollState()).padding(top = gap * 2)) {
                Section("Linked passage")
                quote()
                c.to(ANCHOR, "Check the location", WpIcons.mapPin)
                Section("Related")
                Link(WpIcons.users, "Mara and Jory") { c.study.show(StudyPage.BOND) }
            }
        }
        Row(Modifier.padding(vertical = 10.dp).glass().padding(horizontal = 10.dp, vertical = 5.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Button(WpIcons.plus, "Insert", flat = true) { c.visit(BLOCK) }
            Button(WpIcons.textQuote, "Insert quote", flat = true) { j.blocks.add(NoteBlock("Passage")) }
            Button(WpIcons.link, "Link note", flat = true) { j.blocks.add(NoteBlock("Link to note")) }
            Link(WpIcons.sparkles, "Suggest", false) { c.visit(PROPOSE) }
        }
    }
}

@Composable
internal fun Writing(c: Conversation, p: Place) {
    val j = c.journey
    val tv = wp.isTv
    when (p) {
        EDITOR, OUTLINE -> Document(c)
        BOOKS -> if (tv) Shell(c, "Notebook", "Your study session", "Personal writing stays on your phone.", WpIcons.notebookPen) {
            c.to(EDITOR, "Continue privately", WpIcons.smartphone, true)
            Item("Quiz me", "Through Chapter 7", WpIcons.lightbulb) { c.open(Topic.QUIZ) }
            c.to(TRAIN, icon = WpIcons.star)
        } else Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
            AppHeader(c, BOOKS)
            Column(Modifier.widthIn(max = 840.dp).fillMaxWidth().weight(1f).fadeEnd(canvas).verticalScroll(rememberScrollState())
                .padding(vertical = gap), verticalArrangement = Arrangement.spacedBy(gap * .7f)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(gap)) {
                    Cover(if (small) 62 else 94)
                    Column(Modifier.weight(1f)) {
                        WpText(BOOK, titleSize * .84f, ink, book = true)
                        WpText("Reading journal   ·   Chapter 7", meta, dim)
                    }
                }
                Quote(j.noteTitle.text.toString().ifBlank { "Untitled" }, j.note.text.toString()) { c.visit(EDITOR) }
                for (note in c.ask.notes) Quote(note.title, note.text) {
                    c.newAsk()
                    if (note.thread >= 0) c.openSession(note.thread)
                }
                c.saved.forEach { topic -> Quote(topic.title, topic.answer) { c.discuss(topic) } }
                Section("Keep learning")
                c.to(DUE, if (j.enabled("Finished")) "Caught up" else "One card ready", WpIcons.history)
                if(j.enabled("reflect")) Quote("Reading reflection",j.reflection.text.toString()) { c.visit(DEBRIEF) }
                c.to(SAVED_VIEW,icon=WpIcons.bookmark)
                c.to(SUGGESTIONS,icon=WpIcons.sparkles)
                c.to(OUTBOX,icon=WpIcons.cloudOff)
                c.to(REVISIONS,icon=WpIcons.history)
                c.to(WORDS, "Your saved words", WpIcons.wholeWord)
                Item("Discoveries","Reopen a saved idea",WpIcons.bookmark) { c.brainstorm(DISCOVERIES) }
                c.to(HIGHLIGHTS, "Search across books", WpIcons.highlighter)
                Item(c.study.quizLabel, icon = WpIcons.lightbulb) { c.open(Topic.QUIZ) }
            }
            if (!topTabs) PhoneTabs(c, p)
        }
        BLOCK -> Shell(c, "Notebook", "Add to this page", "Choose a block to insert at the end of the document.", WpIcons.plus) {
            tools.forEachIndexed { index, name -> Item(name, first = index == 0) { j.blocks.add(NoteBlock(name)); c.back() } }
        }
        PROPOSE, CONFLICT -> {
            val conflict = p == CONFLICT
            val proposal = when {
                conflict -> "Staying late was a choice. The bell had already rung."
                j.selectedPassage -> "Mara reads the map as a clock, just as her mother taught her."
                else -> suggested
            }
            Shell(c, if (conflict) "Revisions" else "Suggested edit", if (conflict) "Two drafts" else "Make the link clearer",
                if (conflict) "The original stays available until you choose." else "Only this thought and its linked passage. Sample only.",
                lead = { Quote("Your words", j.note.text.toString()) }) {
                Quote(if (conflict) "Other device" else "Suggested wording", proposal)
                Cite(c.study, if (j.selectedPassage) 2 else 1)
                if (!conflict) j.switch("Also change the title", if (j.selectedPassage) "The map as a clock" else "How Jory earns trust")
                Action(WpIcons.check, if (conflict) "Use this draft" else "Apply wording", true) {
                    j.previousNote = j.note.text.toString()
                    if (!conflict && j.enabled("Also change the title")) {
                        j.previousTitle = j.noteTitle.text.toString()
                        j.noteTitle.setTextAndPlaceCursorAtEnd(if (j.selectedPassage) "The map as a clock" else "How Jory earns trust")
                    }
                    j.note.setTextAndPlaceCursorAtEnd(proposal)
                    c.visit(EDITOR)
                }
                Action(WpIcons.x, "Keep my words") { c.visit(EDITOR) }
                if (!conflict) c.to(DUE, "Review before adding", WpIcons.lightbulb, label = "Try as a flashcard")
            }
        }
        HIGHLIGHTS -> Shell(c, "Notebook", "Highlights", "Selected passages across your books", WpIcons.highlighter) {
            Field(j.query, "Search highlights")
            j.switch("This book only", first = true)
            val results = excerptsForNotes.indices.filter { excerptsForNotes[it].contains(j.query.text,true) }
            results.forEach { i ->
                Quote("Chapter " + listOf(3,2,6)[i], excerptsForNotes[i]) {
                    if (i == 0) c.visit(EDITOR) else c.study.show(StudyPage.PASSAGE,i-1)
                }
            }
            if (results.isEmpty()) Prose("No matching highlights.")
            c.to(QUOTE_CARD,icon=WpIcons.share)
            c.to(EXPORT, "Choose a format", WpIcons.share)
        }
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
        DUE -> Shell(c, "Review", "What made Mara trust Jory?", "From your reading journal · 1 of 1", WpIcons.history) {
            if (!j.enabled("Revealed")) Action(WpIcons.eye, "Show answer", true) { j.toggle("Revealed") }
            else {
                Quote("Chapter 6", suggested)
                Cite(c.study,1)
                Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                    Action(WpIcons.rotateCcw,"Again") { j.toggle("Revealed") }
                    Action(WpIcons.check, "Got it", true) { if (!j.enabled("Finished")) j.toggle("Finished"); c.visit(BOOKS) }
                }
            }
        }
        EXPORT -> Shell(c, "Notebook", "Export highlights", "Only selected highlights and their source references. Preview only.", WpIcons.share) {
            j.options("format", listOf("Markdown", "Plain text", "CSV"))
            j.switch("Include my notes")
            Action(WpIcons.eye, "Preview file") { j.toggle("File") }
            if (j.enabled("File")) Quote(BOOK, excerptsForNotes.joinToString("\n"))
        }
        else -> error("Unknown writing view")
    }
}
