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
        page.edit.stage = VoiceStage.LISTENING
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
    val count get() = listOf(link, question, topic, reviseWords).count { it }
    val changed get() = listOfNotNull(inserted, linked, "Time".takeIf { tagged }, suggested.takeIf { changedWords }).size
    fun interrupt() {
        stage = VoiceStage.INTERRUPTED
    }
    fun revise() {
        question = false
        reviseWords = false
        link = true
        topic = true
        stage = VoiceStage.REVISED
    }
    fun apply(page: JournalPage, other: JournalPage) {
        if (stage !in listOf(VoiceStage.PROPOSED, VoiceStage.REVISED)) return
        if (link && other != page && page.parts.none { it.linked == other }) {
            created = other !in page.links
            if (created) page.links.add(other)
            reference = NoteBlock("Link to note", other).also { page.parts.add(it) }
            linked = other
        }
        if (reviseWords && page.text.text.toString() == NOTE && page.previous == null) {
            page.revise(suggested)
            changedWords = true
        }
        if (question) {
            inserted = NoteBlock("Callout").also {
                it.text.setTextAndPlaceCursorAtEnd(QUESTION)
                page.parts.add(it)
            }
        }
        if (topic && "Time" !in page.topics) {
            page.extraTags.add("Time")
            tagged = true
        }
        if (changed > 0) stage = VoiceStage.APPLIED
    }
    fun undo(page: JournalPage) {
        if (changedWords && page.applied == suggested && page.text.text.toString() == suggested) page.undo()
        changedWords = false
        if (created) linked?.let { page.links.remove(it) }
        reference?.let { page.parts.remove(it) }
        reference = null
        if (tagged) page.extraTags.remove("Time")
        inserted?.takeIf { it.text.text.toString() == QUESTION }?.let { page.parts.remove(it) }
        tagged = false
        linked = null
        inserted = null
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

internal fun Journal.related(): JournalPage = if (current === science) first else science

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


internal fun Journal.editorLink() = if (current == first) second else related()

internal fun publicPrompt() = JournalPage("A promise kept", NOTE, 0, 6, moments[1].passage).prompt
