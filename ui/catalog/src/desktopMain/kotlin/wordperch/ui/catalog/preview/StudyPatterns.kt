package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.*
import androidx.compose.ui.text.font.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** Prompts are hints. They never become searchable prose or a reader's saved answers. */
internal enum class ReadingPattern(val title: String, val detail: String, vararg val prompts: Pair<String,String>) {
    STORY("Story journal", "Separate what happened from what you think it means.",
        "Scene" to "What changed here?",
        "Interpretation" to "What could explain the character’s choice?",
        "Open question" to "What do I want to watch for?"),
    ARGUMENT("Claim & evidence", "Test an idea against evidence from more than one source.",
        "Claim" to "State the idea in your own words.",
        "Evidence" to "Which passage supports it?",
        "Counterexample" to "What challenges this reading?",
        "Conclusion" to "How has my view changed?"),
    CORNELL("Cornell notes", "Write a question, recall the answer and summarize the chapter.",
        "Question" to "What do I want to remember?",
        "Notes" to "Answer in your own words.",
        "Summary" to "What is the main takeaway?"),
    IDEA("One idea", "Give a thought its own page and connect it to earlier reading.",
        "Idea" to "What can stand on its own?",
        "Connection" to "What does this remind me of?",
        "Why it matters" to "Where could I use this?")
}

internal fun JournalPage.addPattern(pattern: ReadingPattern) {
    val fresh = parts.isEmpty() && text.text.isBlank() && draft.first.kind == "Paragraph"
    val lines = order
    val offset = if (fresh) 0 else lines.indexOf(draft.active).let { if (it<0) lines.size else it+1 }
    val inserted = pattern.prompts.flatMapIndexed { index, (label, hint) ->
        val paragraph = if (fresh && index == 0) draft.first else NoteBlock("Paragraph")
        paragraph.cue = hint
        listOf(blockOf("Heading",label), paragraph)
    }
    if (fresh) lines.clear()
    lines.addAll(offset,inserted)
    arrange(lines)
    draft.jump(inserted[1],true)
}

@Composable
internal fun PatternOptions(n: Journal) {
    val page = n.current
    WpText(if (page.text.text.isEmpty() && page.parts.isEmpty()) "Choose a way to begin." else
        "Add sections below your current block. Your writing stays in place.",16f,wp.colors.text2)
    for (pattern in ReadingPattern.entries) {
        Option(pattern.title,pattern.detail,WpIcons.notebookPen) {
            page.addPattern(pattern)
            n.panel = null
        }
    }
}

internal fun JournalPage.cornellPair(block: NoteBlock): Pair<NoteBlock,NoteBlock>? {
    val blocks = order
    val prompts = ReadingPattern.CORNELL.prompts
    val i = blocks.takeWhile { it!==block }.indexOfLast { it.cue == prompts[0].second }
    if (i < 0) return null
    val answer = blocks.drop(i+1).firstOrNull { it.cue == prompts[1].second } ?: return null
    return blocks[i] to answer
}

@Composable
internal fun StudyPrompt(n: Journal, block: NoteBlock) {
    val page = n.current
    val (question,answer) = page.cornellPair(block) ?: return
    if (answer !== block || question.text.text.isBlank() || answer.text.text.isBlank()) return
    Link(WpIcons.lightbulb,"Practise this question") {
        n.prepareCard(question.text.text.toString().trimEnd().let { if(it.endsWith("?")) it else it+"?" } +
            "\n" + answer.text.text.toString())
    }
}

internal fun Journal.extract(title: String, words: String): JournalPage? {
    if (title.isBlank() || words.isBlank()) return null
    val p = current
    val next = JournalPage(title.trim(), words, p.book, p.chapter, "", tag = p.tag)
    next.loose = p.loose
    val quote = p.practiceSource
    if (quote != null) next.parts.add(NoteBlock("Passage").apply { citation = quote })
    next.links.add(p)
    p.links.add(next)
    pages.add(0,next)
    p.insert(NoteBlock("Link to note",next),split=false)
    return next
}

@Composable
internal fun ExtractIdea(c: Conversation) {
    val n = c.journey.journal
    val p = n.current
    val title = rememberTextFieldState()
    val words = rememberTextFieldState(p.draft.selected.ifBlank { p.draft.active.text.text.toString() })
    Field(title,"Idea title",icon=WpIcons.penLine)
    Field(words,"Your words",5,WpIcons.notebookPen)
    WpText("Keeps the original text and links both pages.",16f,wp.colors.text2)
    p.practiceSource?.let { Quote(it.sourceLocation,it.source) }
    if (title.text.isNotBlank() && words.text.isNotBlank()) {
        ChoicePill("Create linked idea",solid=true) {
            n.extract(title.text.toString(),words.text.toString())?.let { c.openNote(it,linked=true) }
        }
    }
}

@Composable
internal fun PinnedSources(p: JournalPage) {
    val pins = p.draft.pins
    if (pins.isEmpty()) return
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val split = maxWidth >= 530.dp
        var index by remember(pins.size) { mutableIntStateOf(pins.lastIndex) }
        val visible=if (split) pins.toList() else listOf(pins[index.coerceIn(pins.indices)])
        Row(Modifier.fillMaxWidth().heightIn(max=if(view.short) 110.dp else 172.dp),
            horizontalArrangement=Arrangement.spacedBy(12.dp)) {
            for (pin in visible) key(pin) {
                Row(Modifier.weight(1f).padding(vertical=6.dp)) {
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
                        ThreadTitle(pin.sourceLocation,14,color=gold)
                        WpText(pin.source,17f,ink,book=true)
                        Row(verticalAlignment=Alignment.CenterVertically) {
                            Link(WpIcons.plus,"Insert passage",false) { p.insert(NoteBlock("Passage").apply { citation=pin }) }
                            if (!split && pins.size>1) {
                                Spacer(Modifier.weight(1f))
                                ThreadTitle((index+1).toString()+" / "+pins.size,14,color=dim)
                                Button(if(index==0) WpIcons.chevronRight else WpIcons.chevronLeft,
                                    "Switch pinned passage",flat=true) { index=(index+1)%pins.size }
                            }
                        }
                    }
                    Button(WpIcons.x,"Unpin passage",flat=true) { pins.remove(pin) }
                }
            }
        }
    }
}


/** A non-destructive alternative to merging notes. The original journals remain the source. */
internal fun Journal.synthesize(title: String, selection: List<JournalPage>): JournalPage {
    val pages=selection.distinct()
    require(pages.isNotEmpty())
    val seed=pages.first()
    val oneBook=pages.all { it.book==seed.book && !it.loose }
    val page=JournalPage(title.trim().ifEmpty { "Reading synthesis" }, "", seed.book,seed.chapter,"",tag="")
    page.loose=!oneBook
    page.draft.first.cue="What connects these notes?"
    val groups=pages.groupBy { it.topics.firstOrNull() ?: "Unsorted" }
    for ((topic,entries) in groups) {
        page.parts.add(blockOf("Heading",topic).apply { folded=pages.size>10 })
        for (original in entries) {
            page.links.add(original)
            page.parts.add(NoteBlock("Link to note",original))
            original.practiceSource?.let { quote -> page.parts.add(NoteBlock("Passage").apply { citation=quote }) }
        }
        page.parts.add(NoteBlock("Paragraph").apply { cue="What do these sources suggest?" })
    }
    page.parts.add(blockOf("Heading","What changed my mind"))
    page.parts.add(NoteBlock("Paragraph").apply { cue="What still needs checking?" })
    add(page)
    page.draft.jump(page.draft.first,true)
    return page
}
