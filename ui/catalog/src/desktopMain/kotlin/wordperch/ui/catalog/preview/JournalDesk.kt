package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*

internal enum class Margin(val title: String) {
    SOURCE("Sources & links"), VOICE("Voice editor"), CONNECT("Connections"),
    PRACTISE("Make a card"), DICTATE("Dictate"), OUTLINE("Page outline")
}

internal enum class VoiceStage { READY, LISTENING, PROPOSED, INTERRUPTED, REVISED, APPLIED, UNDONE }

internal class JournalDesk {
    var navigator by mutableStateOf<Boolean?>(null)
    var pinned by mutableStateOf(false)
    var navWidth by mutableFloatStateOf(296f)
    var marginWidth by mutableFloatStateOf(370f)
    var margin by mutableStateOf<Margin?>(null)
    var passage by mutableStateOf<JournalPage?>(null)
    var preview by mutableStateOf<JournalPage?>(null)
    var offline by mutableStateOf(false)
    var textOnly by mutableStateOf(false)
    var card by mutableStateOf<RecallPrompt?>(null)
    var explaining by mutableStateOf(false)
    var excerpt by mutableStateOf(false)
    var sharedSample by mutableStateOf(false)
    var finished by mutableStateOf(false)
    var live by mutableStateOf<JournalPage?>(null)
    var muted by mutableStateOf(false)
    val dictation = TextFieldState("The map is a clock. Each mark is one hour less.")
    val collection = mutableStateListOf<JournalPage>()
    val collectionName = TextFieldState("Time and trust")
    fun show(target: Margin?) {
        margin = target
        if (target != Margin.SOURCE) passage = null
        if (target != Margin.CONNECT) preview = null
    }
    fun stop() {
        live?.edit?.let { if (it.stage == VoiceStage.LISTENING) it.stage = VoiceStage.READY }
        live = null
        muted = false
    }
    fun start(page: JournalPage) {
        stop()
        live = page
        if (page.edit.stage != VoiceStage.APPLIED && !page.edit.pending) page.edit.stage = VoiceStage.LISTENING
        show(Margin.VOICE)
    }
    fun practise(page: JournalPage) {
        card = page.prompt
        explaining = false
        excerpt = false
        sharedSample = false
        finished = false
        show(null)
    }
}

/** Only undo owned additions. Later writing and independently existing links are never replaced. */
internal class JournalEdit {
    val session = EditSession()
    var target by mutableStateOf<NoteBlock?>(null)
    val pending get() = stage == VoiceStage.PROPOSED || stage == VoiceStage.REVISED
    fun anchor(p: JournalPage): NoteBlock = target?.takeIf { it in p.order } ?: p.draft.first
    var stage by mutableStateOf(VoiceStage.READY)
    var link by mutableStateOf(true)
    var question by mutableStateOf(true)
    var topic by mutableStateOf(false)
    var reviseWords by mutableStateOf(false)
    private var changedWords = false
    var inserted by mutableStateOf<NoteBlock?>(null)
    private var reference: NoteBlock? = null
    private var created = false
    var linked by mutableStateOf<JournalPage?>(null)
    var tagged by mutableStateOf(false)
    val count get() = listOf(link, question, topic, reviseWords, session.heading, session.move!=0).count { it }
    val changed get() = listOfNotNull(inserted, linked, session.tagName.takeIf { tagged }, suggested.takeIf { changedWords }).size + session.count
    fun interrupt() {
        session.finish("Interrupted")
        stage = VoiceStage.INTERRUPTED
    }
    fun revise() {
        session.heading = false
        session.move = 0
        question = false
        reviseWords = false
        link = true
        topic = true
        stage = VoiceStage.REVISED
    }
    fun apply(page: JournalPage, other: JournalPage) {
        if (stage !in listOf(VoiceStage.PROPOSED, VoiceStage.REVISED)) return
        if (session.needsReview(page) && session.concrete) return
        val b = anchor(page)
        val lines = page.order
        if (session.concrete) session.apply(page,b,lines)
        else if (reviseWords && page.text.text.toString() == NOTE && page.previous == null) {
            page.revise(suggested)
            changedWords = true
        }
        var position=lines.indexOf(b)+1
        val dest=session.picked ?: other
        if (link && dest != page && lines.none { it.linked == dest }) {
            created = dest !in page.links
            if (created) page.links.add(dest)
            reference = NoteBlock("Link to note",dest).also { lines.add(position++,it) }
            linked = dest
        }
        if (question) inserted = blockOf("Callout",session.questionText).also { lines.add(position,it) }
        if (topic && session.tagName !in page.topics) {
            page.extraTags.add(session.tagName)
            tagged = true
        }
        if (changed > 0) {
            session.finish(if(changed == 1) "One change applied" else "$changed changes applied")
            stage = VoiceStage.APPLIED
            page.arrange(lines)
            val applied = inserted ?: reference ?: session.addedTitle ?: b
            page.reveal(applied)
            page.draft.jump(applied)
        }
    }
    fun undo(page: JournalPage) {
        val b = anchor(page)
        val lines=page.order
        if (changedWords && page.applied == suggested && page.text.text.toString() == suggested) page.undo()
        changedWords = false
        if (created) linked?.let { dest ->
            if (lines.none { it!==reference && (it.linked==dest || it.research?.sources?.contains(dest)==true) }) page.links.remove(dest)
        }
        reference?.let { lines.remove(it) }
        reference = null
        if (tagged) page.extraTags.remove(session.tagName)
        inserted?.takeIf { it.text.text.toString() == session.questionText }?.let { lines.remove(it) }
        session.undo(b,lines)
        page.arrange(lines)
        page.draft.jump(b)
        tagged = false
        linked = null
        inserted = null
        session.finish("Undone")
        stage = VoiceStage.UNDONE
    }
    companion object {
        const val QUESTION = "Why does the hour Jory gave up matter more than the key?"
    }
}

internal const val guidePrompt = "Why would a tide chart matter to Mara?"
internal const val novelLine = "Count the lines on Elin’s map to find the hours before the gate closes."
internal const val natureLine = "The Moon’s gravity contributes to the changing water level."

/** A saved comparison is editable independently from the originating Ask turn. */
internal class TideGuide {
    val story = TextFieldState(novelLine)
    val science = TextFieldState(natureLine)
    var section by mutableIntStateOf(0)
    var revealed by mutableStateOf(false)
}

internal class RecallPrompt(val page: JournalPage) {
    var evidence by mutableStateOf(page.draft.active.citation ?: page.practiceSource ?: page.evidence().firstOrNull())
    val question = TextFieldState(when {
        page.guide != null -> guidePrompt
        page.book == 0 && page.chapter == 6 -> "Why did Jory stay at the gate?"
        else -> "What does this passage tell me?"
    })
    val answer = TextFieldState(when {
        page.guide != null -> "Mara can estimate how long the crossing will stay open."
        page.book == 0 && page.chapter == 6 -> "He stayed past his watch, keeping his promise to Mara."
        else -> page.text.text.toString().ifEmpty { page.source }
    })
}

internal fun Journal.related(): JournalPage =
    matches().firstOrNull()?.page ?: current.links.firstOrNull() ?: library.first { it!==current }

internal fun Journal.collect(page: JournalPage) {
    for (entry in listOf(current, page)) if (entry !in desk.collection) desk.collection.add(entry)
}

internal fun Journal.openCollection() {
    reset()
    group = "Collection"
    desk.navigator = true
    desk.show(null)
    panel = null
}

internal fun Journal.suggestLink(page: JournalPage) {
    desk.preview = page
    desk.show(Margin.CONNECT)
}

internal fun Journal.openBook(id: Int) {
    reset()
    book = id
    search = false
    clearTrail()
    select(pages.firstOrNull { it == current && it.book == id } ?: pages.first { it.book == id })
    desk.show(null)
    desk.navigator = desk.pinned
}

internal fun Journal.review(c: Conversation) {
    desk.practise(current)
    revealed = false
    c.visit(Place.DUE)
}


internal fun Journal.editorLink() = if (current == first) second else current.links.firstOrNull() ?: first

internal fun publicPrompt() = JournalPage("A promise kept", NOTE, 0, 6, moments[1].passage).prompt
