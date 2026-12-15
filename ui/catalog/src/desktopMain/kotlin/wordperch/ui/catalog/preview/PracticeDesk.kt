package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*

/** Personal prose is never a quotation. Use the referenced edition when this page is unplaced. */
internal val JournalPage.practiceSource: JournalPage? get() =
    takeIf { !loose && source.isNotBlank() } ?: order.firstNotNullOfOrNull { block ->
        block.citation?.takeIf { !it.loose && it.source.isNotBlank() }
    }

internal fun JournalPage.evidence(): List<JournalPage> = buildList {
    if (!loose && source.isNotBlank()) add(this@evidence)
    for (block in order) {
        block.citation?.let { add(it) }
        block.research?.let { addAll(it.sources) }
    }
}.filter { !it.loose && it.source.isNotBlank() }.distinct()

/** An editable copy. Closing it never changes the original card, note or quotation. */
internal class PracticeDraft(
    val card: RecallPrompt,
    front: String = card.question.text.toString(),
    back: String = card.answer.text.toString(),
) {
    val question = TextFieldState(front)
    val answer = TextFieldState(back)
    var evidence by mutableStateOf(card.evidence)
    val ready get() = question.text.isNotBlank() && answer.text.isNotBlank()

    // A selected fragment, duplicate match or a changed paragraph never authorizes a rewrite.
    private val oldFront = card.question.text.toString()
    private val oldBack = card.answer.text.toString()
    private val origin = card.page.order.singleOrNull { block ->
        block.kind == "Paragraph" && card.page.author == "You" && card.page.guide == null &&
            block.text.text.toString() in listOf(oldFront, "$oldFront\n$oldBack")
    }
    private val original = origin?.text?.text?.toString()
    var updateNote by mutableStateOf(false)
    val canUpdateNote get() = origin != null && origin in card.page.order && origin.kind == "Paragraph" &&
        origin.text.text.toString() == original && original != noteText()
    private fun noteText() = question.text.toString().trim() +
        if (original == oldFront) "" else "\n" + answer.text.toString().trim()

    fun apply() {
        if (!ready) return
        if (updateNote && canUpdateNote) origin?.text?.setTextAndPlaceCursorAtEnd(noteText())
        card.evidence=evidence
        card.question.setTextAndPlaceCursorAtEnd(question.text.toString().trim())
        card.answer.setTextAndPlaceCursorAtEnd(answer.text.toString().trim())
    }
}

internal data class PracticeAttempt(
    val card: RecallPrompt,
    val again: Boolean,
    val question: String = card.question.text.toString(),
    val answer: String = card.answer.text.toString(),
    val evidence: JournalPage? = card.evidence,
) {
    fun unchanged() = evidence===card.evidence && question == card.question.text.toString() && answer == card.answer.text.toString()
}

/** Deliberately session-local. A rating describes the version reviewed, not future edits. */
internal class PracticeDesk {
    val cards = mutableStateListOf<RecallPrompt>()
    val history = mutableStateListOf<PracticeAttempt>()
    val due get() = cards.filter { card ->
        val last = history.lastOrNull { it.card === card }
        last == null || last.again || !last.unchanged()
    }
    val dueLabel get() = when {
        cards.isEmpty() -> "2 due"
        due.isEmpty() -> "Reviewed"
        else -> "${due.size} due"
    }

    var draft by mutableStateOf<PracticeDraft?>(null)
    var editing by mutableStateOf<PracticeDraft?>(null)
    var historyOpen by mutableStateOf(false)
    var hint by mutableStateOf(false)
    var followUp by mutableStateOf(false)
    private val queue = mutableStateListOf<RecallPrompt>()
    private var total by mutableIntStateOf(0)

    fun newDraft(page: JournalPage, selected: String) {
        val words = selected.trim()
        val active = page.draft.active
        val paragraph = active.takeIf { it in page.order && it.writable }?.text?.text?.toString().orEmpty()
        // A question followed by the reader's own answer can become a card in one action.
        val lines = words.ifBlank { paragraph }.lines().map { it.trim() }
        val questionAt = lines.indexOfLast { line -> line.isNotBlank() && line.last() in "?？؟" }
        val thought = lines.getOrNull(questionAt) ?: words
        val answer = if (questionAt >= 0) lines.drop(questionAt + 1).joinToString("\n").trim() else ""
        val original = page.prompt
        val known = cards.lastOrNull { it.page === page && it.question.text.toString() == thought }
        val sample = page.practiceSource === page && page.source == moments[1].passage && paragraph == NOTE
        draft = when {
            known != null -> PracticeDraft(known)
            questionAt >= 0 -> PracticeDraft(RecallPrompt(page), thought, answer)
            thought.isNotEmpty() -> PracticeDraft(RecallPrompt(page), "", thought)
            page.guide != null || sample || original in cards -> PracticeDraft(original)
            else -> PracticeDraft(original, "", paragraph)
        }
    }

    fun keep(edit: PracticeDraft): RecallPrompt {
        require(edit.ready)
        edit.apply()
        if (edit.card !in cards) cards.add(edit.card)
        draft = null
        editing = null
        return edit.card
    }

    fun reset() {
        hint = false
        followUp = false
        editing = null
        historyOpen = false
    }

    fun begin(items: List<RecallPrompt>) {
        reset()
        queue.clear()
        queue.addAll(items)
        total = items.size
    }

    fun progress(card: RecallPrompt) = if (queue.firstOrNull() === card)
        "${total - queue.size + 1} of $total" else "1 of 1"

    fun rate(card: RecallPrompt, again: Boolean): RecallPrompt? {
        if (queue.firstOrNull() !== card) begin(listOf(card))
        if (card !in cards) cards.add(card)
        history.add(PracticeAttempt(card, again))
        queue.removeAt(0)
        if (again) queue.add(card)
        reset()
        return queue.firstOrNull()
    }
}

internal fun Journal.prepareCard(selected: String) {
    practice.newDraft(current, selected)
    desk.show(Margin.PRACTISE)
}

internal fun Journal.startPractice(c: Conversation, cards: List<RecallPrompt>) {
    val next = cards.firstOrNull() ?: return
    practice.begin(cards)
    desk.practise(next.page)
    desk.card = next
    revealed = false
    c.visit(Place.DUE)
}

internal fun Journal.openPractice(c: Conversation) {
    panel = null
    if (practice.cards.isEmpty()) {
        desk.card = null
        c.visit(Place.DUE)
    } else {
        val due = practice.due
        startPractice(c, due.ifEmpty { practice.cards.toList() })
        if (due.isEmpty()) desk.finished = true
    }
}

internal fun Journal.ratePractice(again: Boolean) {
    val card = desk.card ?: return
    if (!revealed || desk.finished) return
    revealed = false
    desk.excerpt = false
    desk.explaining = false
    // The public TV example has no access to the reader's stored queue or history.
    if (desk.sharedSample) {
        practice.reset()
        desk.finished = !again
        return
    }
    val next = practice.rate(card, again)
    if (next == null) desk.finished = true else desk.card = next
}

internal fun Journal.closePracticeStep(): Boolean {
    when {
        practice.editing != null -> practice.editing = null
        practice.historyOpen -> practice.historyOpen = false
        desk.excerpt || desk.explaining -> {
            desk.excerpt = false
            desk.explaining = false
            practice.followUp = false
        }
        practice.hint -> practice.hint = false
        else -> {
            desk.card = null
            desk.sharedSample = false
            revealed = false
            practice.begin(emptyList())
            return false
        }
    }
    return true
}
