package wordperch.ui.catalog.preview

import androidx.compose.runtime.*
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import wordperch.ui.catalog.preview.Place.*

/** A fictional, local conversation. The tour and the controls take the same paths. */
internal enum class AskTurn(val prompt: String, val title: String, val answer: String) {
    RETURN("Catch me up before I read on.", "The map", "Elin taught Mara to read the tide lines. Each mark gave her an hour."),
    WATCH("What happened at the gate?", "An extra hour", "The bell had rung. Jory was free to go, but he stayed to guard the crossing."),
    HAND("Where did I stop?", "The handoff", "Mara put the key in Jory’s hand. Now the tide is coming in."),
    WHY("Why did Mara trust Jory?", "Mara and the key", "Jory stayed at the gate an hour past his watch. He could have left. Giving him the key was Mara’s way of showing that she noticed."),
    BOND("What about her mother?", "Two kinds of trust", "Elin taught Mara how to read the water. Jory showed her she could count on him. At the gate, she needs both."),
    TIME("When did that change?", "How trust grew", "Follow the promise from Elin’s first lesson to the moment Mara hands over the key."),
    WHAT_IF("What if Jory had left?", "An unguarded gate", "Mara might have kept the key and missed the crossing. This is one possible reading, outside the story."),
    DISCOVER("How does the sea shape the stories in my library?", "Across your library", "In one book the tide sets a deadline. In another, a lighthouse calls someone home. Read the science behind both in A World of Tides."),
    COMPARE("Compare how the two books use tides.", "Two ways to read the tide", "Mara uses the tide as a clock. Cal West explains the forces behind that clock. One book gives us a deadline, the other a cause."),
    QUIZ("Test me on the difference.", "Quick check", "Which book explains why the water level changes?"),
    GUIDE("Make me a study guide.", "Reading the tide", "Use these two passages to connect the science to the story."),
    WAIT("How can I remember this idea?", "Finding a connection", "Checking the attached passage…"),
    OFFLINE("How can I remember this idea?", "Connection interrupted", "Your question and attachment are still here. Retry when you’re ready."),
    RESULT("How can I remember this idea?", "A memory cue", "Pair a detail with a question. For each tide line, ask “How much time is left?” Then close the book and try to recall the answer."),
    CLIPS("How should I study this?", "Your selection", "Try explaining the selection in one sentence. Then look back and find the detail that best supports your explanation."),
    FREE("Help me remember more of what I read.", "Remembering what you read", "After a chapter, close the book and explain one idea in your own words. Tomorrow, try recalling it before you look back.")
}

/** Changing the next question's sources or model must never relabel an earlier answer. */
internal data class AskExchange(
    val turn: AskTurn, val question: String, val books: AskBooks, val clips: String, val model: Int
) {
    val scroll = androidx.compose.foundation.ScrollState(0)
    var selection = 0
    val answer get() = if (turn == AskTurn.DISCOVER) books.answer else turn.answer
    val heading get() = if (turn == AskTurn.DISCOVER) books.heading else turn.title
}

internal class AskThread {
    val messages = mutableStateListOf<AskExchange>()
    val path get() = messages.map { it.turn }
    val latest get() = messages.last()
    var books by mutableStateOf(AskBooks.current)
    var expanded by mutableStateOf(false)
    var figureHidden by mutableStateOf(false)
    var figureFull by mutableStateOf(false)
    var event by mutableIntStateOf(1)
    var choice by mutableIntStateOf(-1)
    var activity by mutableStateOf(false)
    var saved by mutableStateOf(false)
    var title by mutableStateOf("")
    val prompt get() = messages.lastOrNull()?.question.orEmpty()
    val turn get() = messages.lastOrNull()?.turn
    fun show(next: AskTurn, text: String, attached: String, model: Int) {
        messages.lastOrNull()?.selection = event
        if (turn == AskTurn.WAIT || turn == AskTurn.OFFLINE) messages.removeLast()
        if (next == AskTurn.DISCOVER || next == AskTurn.COMPARE) event = 0
        else if (next == AskTurn.BOND) event = 1
        else if (next == AskTurn.WHAT_IF) event = 2
        else if (next == AskTurn.TIME) event = event.coerceIn(0, 2)
        messages.add(AskExchange(next, text, books, attached, model))
        expanded = false
        figureHidden = false
        figureFull = false
        activity = false
        if (next == AskTurn.QUIZ) choice = -1
    }
    fun rewind(): Boolean = when {
        figureFull -> { figureFull = false; true }
        activity -> { activity = false; true }
        expanded -> { expanded = false; true }
        messages.size > 1 -> {
            messages.removeLast()
            books = latest.books
            event = latest.selection
            figureHidden = false
            true
        }
        else -> false
    }
}

internal data class AskNote(val title: String, val text: String, val thread: Int)

internal class AskSession {
    var thread by mutableStateOf(AskThread())
    val threads = mutableMapOf<Int, AskThread>()
    var historyPinned by mutableStateOf(false)
    var privateView by mutableStateOf(false)
    var showVoiceEnd by mutableStateOf(false)
    var voiceOrigin by mutableStateOf(Surface.ASK)
    var initialBooks by mutableStateOf<AskBooks?>(null)
    var picker by mutableStateOf(BookPicker.BOOKS)
    var onTv by mutableStateOf(false)
    var focus by mutableStateOf("")
    var sharePreview by mutableStateOf<String?>(null)
    var pairedSource by mutableStateOf(false)
    var reviewSave by mutableStateOf(false)
    val guide = TextFieldState()
    var destination by mutableStateOf<JournalPage?>(null)
    var fullGuide by mutableStateOf(true)
    val notes = mutableStateListOf<AskNote>()
    var retrySample by mutableStateOf(false)
    var stopped by mutableStateOf(false)
    fun select(index: Int = -1) {
        thread = threads[index] ?: AskThread()
        sharePreview = null
        focus = ""
        retrySample = false
        stopped = false
        reviewSave = false
        privateView = false
        showVoiceEnd = false
    }
}

internal val Conversation.askThread get() = ask.thread
internal val Conversation.askLanding get() = inbox || surface == Surface.ASK
internal val Conversation.askTurn get() = if (askLanding) null else askThread.turn

internal fun Conversation.newAsk(clear: Boolean = true) {
    if (journey.away) { rememberThread(); journey.away = false }
    panel = null
    if (!journey.inAsk) journey.tab(CHATS)
    surface = Surface.ASK
    ask.select()
    activeThread = -1
    question = null
    turns.clear()
    temporary = false
    typing = false
    if (clear) {
        ask.initialBooks = AskBooks()
        draft = ""
        context = ""
    }
    ask.historyPinned = false
}

internal fun Conversation.advanceAsk(next: AskTurn, text: String = next.prompt) {
    val pending = askThread.messages.lastOrNull()?.takeIf {
        it.turn in listOf(AskTurn.WAIT, AskTurn.OFFLINE) && next in listOf(AskTurn.OFFLINE, AskTurn.RESULT)
    }
    val books = pending?.books ?: if (next == AskTurn.COMPARE) AskBooks.tides else askBooks
    val first = askLanding
    if (first) {
        beginMessage()
        ask.initialBooks = null
        if (!temporary) {
            activeThread = journey.history.size
            journey.history.add(if (text != next.prompt) text.take(80) else if (next.recap) "The story so far" else if (next == AskTurn.DISCOVER) books.heading else next.title)
            journey.recentThread = activeThread
        }
        question = text
        draft = ""
        topic = if (next == AskTurn.COMPARE) Topic.MAP else Topic.KEY
    } else if (text != question && next !in listOf(AskTurn.WAIT, AskTurn.OFFLINE, AskTurn.RESULT)) {
        turns.add(text)
    }
    if (activeThread >= 0 && !temporary) ask.threads[activeThread] = askThread
    askThread.books = books
    askThread.show(next, pending?.question ?: text, pending?.clips ?: context, pending?.model ?: model)
    if (next != AskTurn.WAIT && next != AskTurn.OFFLINE && (pending == null || pending.clips == context)) context = ""
    if (next != AskTurn.WAIT) ask.retrySample = false
    if (next != AskTurn.OFFLINE) ask.stopped = false
    surface = Surface.CHAT
    panel = null
    typing = false
    ask.focus = ""
    rememberThread()
}

internal fun Conversation.askFromInput(text: String): Boolean {
    if (!journey.inAsk || lab.visible) return false
    val query = text.lowercase()
    val next = when {
        ask.retrySample -> AskTurn.WAIT
        context.isNotBlank() -> AskTurn.CLIPS
        askBooks.free -> AskTurn.FREE
        askBooks == AskBooks.tides && "quiz" in query -> AskTurn.QUIZ
        askBooks == AskBooks.tides && "study guide" in query -> AskTurn.GUIDE
        askBooks == AskBooks.tides -> AskTurn.COMPARE
        askBooks != AskBooks.current -> AskTurn.DISCOVER
        "catch me up" in query || "recap" in query -> AskTurn.RETURN
        "timeline" in query || "when did" in query -> AskTurn.TIME
        "what if" in query -> AskTurn.WHAT_IF
        "mother" in query || "relation" in query || "connect" in query -> AskTurn.BOND
        "trust" in query || "stay" in query -> AskTurn.WHY
        "remember" in query -> AskTurn.RESULT
        askTurn != null -> if (askTurn == AskTurn.WHY) AskTurn.BOND else AskTurn.WHY
        else -> return false
    }
    advanceAsk(next, text)
    draft = ""
    return true
}

internal fun Conversation.askSave() {
    val guide = askTurn == AskTurn.GUIDE
    askThread.title = if (guide) "Reading the tide" else "How trust grew"
    ask.guide.setTextAndPlaceCursorAtEnd(if (guide) "The tide gives Mara a deadline. The Moon’s pull explains why the water moves."
        else "Elin teaches Mara to read the tide. Jory earns her trust by staying past the bell.")
    ask.destination = null
    ask.fullGuide = true
    ask.reviewSave = true
    if (ask.onTv) link = PhoneLink.CONNECTED
}

internal fun Conversation.keepAsk() {
    ask.notes.add(AskNote(askThread.title, ask.guide.text.toString(), activeThread))
    val saved = JournalPage(askThread.title, ask.guide.text.toString(), 0, if (askTurn == AskTurn.GUIDE) 2 else 6,
        if (askTurn == AskTurn.GUIDE) moments[0].passage else moments[1].passage,
        "Agent", activeThread, if (askTurn == AskTurn.GUIDE) "Study guide" else "Note",
        tag = if (askTurn == AskTurn.GUIDE) "Time" else "Trust")
    if (askTurn == AskTurn.GUIDE) {
        saved.links.add(journey.journal.science)
        if (ask.fullGuide) saved.guide = TideGuide()
    }
    val target=ask.destination
    if (target==null) journey.journal.add(saved)
    else {
        if (saved.guide != null) {
            val item=target.embed(listOf(saved,journey.journal.science),"Comparison",activeThread)
            item.caption.setTextAndPlaceCursorAtEnd(saved.name)
            item.annotations[0].setTextAndPlaceCursorAtEnd(novelLine)
            item.annotations[1].setTextAndPlaceCursorAtEnd(natureLine)
            item.guide=saved
        } else target.insert(blockOf("Callout",ask.guide.text.toString()))
        journey.journal.select(target)
    }
    askThread.saved = true
    ask.reviewSave = false
}

internal fun Conversation.askBack(): Boolean {
    if (readingSource || surface == Surface.READING || surface == Surface.EXPLAIN) return false
    if (!journey.inAsk || lab.visible || study.active || journey.profileOpen || journey.privateTask != null) return false
    when {
        ask.sharePreview != null -> ask.sharePreview = null
        ask.privateView -> ask.privateView = false
        panel != null -> { panel = when (panel) {
            Panel.ALL, Panel.EFFORT -> Panel.MODEL
            else -> null
        } }
        ask.reviewSave -> ask.reviewSave = false
        typing -> typing = false
        link == PhoneLink.INVITED -> link = PhoneLink.OFF
        ask.showVoiceEnd -> finishAskVoice(false)
        surface == Surface.VOICE -> ask.showVoiceEnd = true
        !askLanding && askThread.rewind() -> ask.focus = ""
        ask.historyPinned -> ask.historyPinned = false
        journey.away -> newAsk(clear = false)
        else -> journey.tab(HOME)
    }
    return true
}

internal fun Conversation.previewTvQuestion() {
    if (link == PhoneLink.CONNECTED) ask.sharePreview = phoneDraft.text.toString().trim().ifBlank { null }
}

internal fun Conversation.sendToTv() {
    val prompt = ask.sharePreview ?: return
    if (link != PhoneLink.CONNECTED || phoneDraft.text.toString().trim() != prompt) return
    ask.sharePreview = null
    // A private composer draft or note is never part of a phone remote submission.
    val privateText = draft
    val attached = context
    context = ""
    if (!askFromInput(prompt)) advanceAsk(sampleTurn, prompt)
    phoneDraft.setTextAndPlaceCursorAtEnd("")
    draft = privateText
    context = attached
}

internal fun Conversation.askVoice() {
    ask.sharePreview = null
    ask.voiceOrigin = if (inbox) Surface.ASK else Surface.CHAT
    ask.showVoiceEnd = false
    ask.pairedSource = false
    panel = null
    if (inbox) journey.away = true
    muted = false
    speaking = false
    surface = Surface.VOICE
}

internal fun Conversation.finishAskVoice(keep: Boolean) {
    ask.showVoiceEnd = false
    ask.pairedSource = false
    surface = ask.voiceOrigin
    if (surface == Surface.ASK) journey.away = false
    if (keep) advanceAsk(sampleTurn, samplePrompt)
}
