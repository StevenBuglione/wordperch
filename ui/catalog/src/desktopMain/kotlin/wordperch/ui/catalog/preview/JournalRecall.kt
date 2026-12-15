package wordperch.ui.catalog.preview

import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.tokens.Motion

@Composable
private fun CardFields(edit: PracticeDraft) {
    val page = edit.card.page
    ThreadTitle(page.location, 15, color = gold)
    WpText("Question", 16f, wp.colors.text2)
    Field(edit.question, "Question", 4, WpIcons.penLine)
    WpText("Answer", 16f, wp.colors.text2)
    Field(edit.answer, "Answer", 5, WpIcons.textQuote)
    if (edit.answer.text.isBlank() && page.text.text.isNotBlank() && page.text.text.toString().trim() != edit.question.text.toString().trim()) {
        Link(WpIcons.notebookPen, "Use note as answer", false) {
            edit.answer.setTextAndPlaceCursorAtEnd(page.text.text.toString())
        }
    }
    val sources = (page.evidence()+listOfNotNull(edit.evidence)).distinct()
    if (sources.isNotEmpty()) {
        var choose by remember(edit) { mutableStateOf(false) }
        Option(edit.evidence?.sourceLocation ?: "Personal note", "Change source", WpIcons.bookOpen) { choose=!choose }
        if (choose) {
            Option("My own writing", selected=edit.evidence==null) { edit.evidence=null; choose=false }
            for (source in sources) Option(source.sourceLocation,source.source,selected=edit.evidence===source) {
                edit.evidence=source
                choose=false
            }
        }
    }
    if (edit.canUpdateNote) {
        Option("Also update my note", selected = edit.updateNote) { edit.updateNote = !edit.updateNote }
    }
    if (page.guide != null && edit.card === page.prompt)
        WpText("Saving also updates this question in your guide.", 15f, wp.colors.text2)
}

@Composable
internal fun ColumnScope.PracticeEditor(c: Conversation) {
    val n = c.journey.journal
    val page = n.current
    val desk = n.practice
    val edit = desk.draft?.takeIf { it.card.page === page } ?: remember(page) { PracticeDraft(page.prompt) }
    CardFields(edit)
    if (edit.ready) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ChoicePill("Review now", solid = true) { n.startPractice(c, listOf(desk.keep(edit))) }
            Link(WpIcons.bookmark, "Save", false) {
                desk.keep(edit)
                n.desk.show(null)
            }
        }
    } else WpText("Add a question and answer to save this card.", 15f, wp.colors.text2)
    edit.evidence?.let { Quote(it.sourceLocation, it.source) }
    val existing = desk.cards.filter { it.page === page }
    if (existing.isNotEmpty()) {
        Section("On this page")
        for (card in existing) {
            Link(WpIcons.penLine, card.question.text.toString(), false) { desk.draft = PracticeDraft(card) }
        }
    }
    Link(WpIcons.plus, "Blank card", false) { desk.draft = PracticeDraft(RecallPrompt(page), "", "") }
}

private fun RecallPrompt.hint() = when {
    page.guide != null -> "Think about a decision that depends on timing."
    evidence?.source == moments[1].passage -> "What had already ended before this scene?"
    evidence != null -> "Picture the scene. What changed from the beginning to the end?"
    else -> "Recall the moment you stopped to write this note."
}

@Composable
private fun PracticeConversation(prompt: RecallPrompt, n: Journal) {
    val page = prompt.page
    val jory = prompt.evidence?.source == moments[1].passage
    val guide = page.guide != null
    val follow = n.practice.followUp
    ThreadTitle("Ask   ·   This card", if (wp.isTv) 26 else 16, color = gold)
    WpText(if (follow) "What should I question?" else "Help me think it through.",
        bodySize, wp.colors.text2, weight = FontWeight.Medium)
    val response = when {
        jory && follow -> "Staying was his choice. Does that tell us why he stayed, or are we filling in the motive ourselves?"
        jory -> "His watch had ended. What does the phrase “no one had asked him to” add to your reading of that choice?"
        guide && follow -> "The map tells Mara how long she has. Which extra detail would she need to know when to set out?"
        guide -> "Elin uses lines on a map to count hours. What becomes impossible once the water rises?"
        follow && prompt.evidence == null -> "What could you look for in the book to test your answer?"
        follow -> "Which words support your answer, and what part is your interpretation?"
        prompt.evidence == null -> "Try saying your idea in one sentence. Can you think of an example that would change your mind?"
        else -> "Look back at the passage. Which detail would you use to explain your answer to someone else?"
    }
    WpText(response, if (wp.isTv) 33f else 21f, ink, book = true, lineHeight = 1.36f)
    if (!follow) ChoicePill("Challenge me") { n.practice.followUp = true }
    ChoicePill(if (prompt.evidence == null) "See note" else "See source", icon = WpIcons.bookOpen) {
        n.desk.excerpt = true
        n.desk.explaining = false
    }
}

@Composable
private fun PracticeDetails(n: Journal, prompt: RecallPrompt, beside: Boolean, modifier: Modifier) {
    val page = prompt.page
    val p = n.practice
    val edit = p.editing
    val tv = wp.isTv
    val d = n.desk
    Column(modifier.frost(shape).padding(if (tv) 34.dp else 20.dp),
        verticalArrangement = Arrangement.spacedBy(if (tv) 21.dp else 13.dp)) {
        if (!beside && edit == null && !p.historyOpen) {
            WpText(prompt.question.text.toString(), 20f, ink, book = true, maxLines = 3, lineHeight = 1.3f)
        }
        when {
            edit != null && !d.sharedSample -> {
                CardFields(edit)
                if (edit.ready) ChoicePill("Save changes", solid = true) { p.keep(edit) }
            }
            p.historyOpen && !d.sharedSample -> {
                ThreadTitle("Review history", 18, FontWeight.Medium)
                WpText("This session", 15f, gold)
                for (entry in p.history.asReversed()) {
                    Column(Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                        ThreadTitle(if (entry.again) "Again" else "Got it", 15, color = wp.colors.text2)
                        WpText(entry.question, bodySize, ink, book = true)
                    }
                }
            }
            d.explaining -> PracticeConversation(prompt, n)
            else -> {
                val evidence = prompt.evidence
                if (evidence != null) Quote(evidence.sourceLocation, evidence.source)
                else if (page.text.text.isBlank()) WpText("No passage attached.", bodySize, wp.colors.text2)
                if (page.guide != null && !d.sharedSample && n.science in page.links && evidence != null && evidence!==n.science) {
                    n.science.practiceSource?.let { Quote(it.sourceLocation, it.source) }
                }
                if (!d.sharedSample && page.text.text.isNotBlank()) {
                    WpText(if (page.author == "Agent") "From Ask" else "Your note", meta, gold)
                    WpText(page.text.text.toString(), bodySize, ink, lineHeight = 1.38f)
                }
            }
        }
        ChoicePill(if (edit == null) "Back to card" else "Cancel", first = true, icon = WpIcons.chevronLeft) {
            n.closePracticeStep()
        }
    }
}

@Composable
private fun PracticeFace(n: Journal, prompt: RecallPrompt, panel: Boolean) {
    val tv = wp.isTv
    val page = prompt.page
    val d = n.desk
    val p = n.practice
    val done = d.finished
    val spacious = !view.short && view.h >= 700
    Column(Modifier.widthIn(max = if (tv) 1020.dp else 710.dp)
        .then(if (wp.reduceMotion) Modifier else Modifier.animateContentSize(tween(Motion.STANDARD))),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(if (tv) 26.dp else 16.dp)) {
        if (!view.short && !page.loose) Jacket(page.book, when {
            tv -> 180
            !spacious -> 66
            panel -> 94
            else -> 112
        })
        WpText(page.location, if (tv) 26f else 16f, gold, align = TextAlign.Center)
        WpText(if (done) "All caught up" else prompt.question.text.toString(),
            if (tv) 54f else if (view.wide) 39f else 29f, ink,
            book = true, lineHeight = 1.24f, align = TextAlign.Center)
        when {
            done && !d.sharedSample -> {
                val more = p.due.size
                WpText(if (more == 0) "Reviewed for this session." else "$more more to review in Notebook.",
                    bodySize, wp.colors.text2, align = TextAlign.Center)
                if (!panel) ChoicePill(if (more == 0) "Review again" else "Review remaining",
                    icon = WpIcons.rotateCcw) {
                    val next = p.due.ifEmpty { p.cards.toList() }
                    if (next.isNotEmpty()) {
                        p.begin(next)
                        d.card = next.first()
                        d.finished = false
                    }
                }
            }
            done -> Unit
            n.revealed -> {
                if (prompt.evidence?.source == moments[1].passage && prompt.answer.text.contains("keeping his promise")) {
                    WpText("One interpretation", meta, gold)
                }
                WpText(prompt.answer.text.toString(), if (tv) 34f else 21f, wp.colors.text2,
                    Modifier.widthIn(max = if (tv) 940.dp else 600.dp), lineHeight = 1.42f, align = TextAlign.Center)
                if (!panel) Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    ChoicePill(if (prompt.evidence == null) "Note" else "Source", icon = WpIcons.bookOpen) { d.excerpt = true }
                    ChoicePill("Explain", icon = WpIcons.messageCircle) { d.explaining = true }
                }
            }
            p.hint -> WpText(prompt.hint(), if (tv) 31f else 19f, wp.colors.text2, align = TextAlign.Center)
        }
    }
}

/** Preserve the document behind the card. The TV only renders an independent fixture. */
@Composable
internal fun JournalRecall(c: Conversation, prompt: RecallPrompt) {
    val n = c.journey.journal
    val d = n.desk
    val p = n.practice
    val tv = wp.isTv
    if (tv && (!d.sharedSample || prompt in p.cards || prompt.page in n.pages)) {
        Handoff(c, Place.DUE)
        return
    }
    val panel = d.excerpt || d.explaining || !d.sharedSample && (p.historyOpen || p.editing != null)
    val beside = panel && (view.w >= 960 || view.short)
    val short = view.short
    val done = d.finished
    fun close() {
        d.excerpt = false
        d.explaining = false
        p.reset()
        n.closePracticeStep()
        c.back()
    }
    Box(Modifier.fillMaxSize().background(canvas)) {
        if (!prompt.page.loose) Box(Modifier.matchParentSize().graphicsLayer { alpha = .52f }) { CoverLight(prompt.page.book, false) }
        Column(Modifier.fillMaxSize().then(view.safe).padding(horizontal = gutter), horizontalAlignment = Alignment.CenterHorizontally) {
            Row(Modifier.fillMaxWidth().height(if (tv) 94.dp else if (short) 47.dp else 66.dp), verticalAlignment = Alignment.CenterVertically) {
                ThreadTitle(if (small) "Review" else "Notebook   /   Review", if (tv) 29 else 17, modifier = Modifier.weight(1f))
                ThreadTitle(when {
                    done -> "Reviewed"
                    d.sharedSample -> "1 of 1"
                    else -> p.progress(prompt)
                }, if (tv) 25 else 15, color = gold)
                Spacer(Modifier.width(9.dp))
                if (!panel && !d.sharedSample) {
                    if (p.history.isNotEmpty()) Button(WpIcons.history, "Review history", flat = true) { p.historyOpen = true }
                    if (n.revealed && !done) Button(WpIcons.penLine, "Edit card", flat = true) { p.editing = PracticeDraft(prompt) }
                }
                Button(WpIcons.x, "Close review", flat = true, size = if (tv) 68 else 44) { close() }
            }
            Row(Modifier.weight(1f).widthIn(max = if (tv) 1620.dp else 1180.dp).fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (short) 12.dp else 32.dp)) {
                if (!panel || beside) key(prompt) {
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = 8.dp),
                        horizontalAlignment = Alignment.CenterHorizontally) {
                        PracticeFace(n, prompt, panel)
                    }
                }
                if (panel) key(d.excerpt, d.explaining, p.historyOpen, p.editing) {
                    PracticeDetails(n, prompt, beside, Modifier.weight(if (beside) .82f else 1f).verticalScroll(rememberScrollState()))
                }
            }
            key(prompt, n.revealed, panel, done) {
                Row(Modifier.padding(vertical = if (short) 4.dp else if (tv) 28.dp else 16.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    when {
                        panel -> Unit
                        done -> ChoicePill(if (tv) "Done" else "Return to note", first = true, solid = true) { close() }
                        n.revealed -> {
                            ChoicePill("Again") { n.ratePractice(again = true) }
                            ChoicePill("Got it", first = true, solid = true, icon = WpIcons.check) { n.ratePractice(again = false) }
                        }
                        else -> {
                            ChoicePill(if (p.hint) "Hide hint" else "Hint", icon = WpIcons.lightbulb) { p.hint = !p.hint }
                            ChoicePill("Show answer", first = true, solid = true) {
                                p.hint = false
                                n.revealed = true
                            }
                        }
                    }
                }
            }
        }
    }
}
