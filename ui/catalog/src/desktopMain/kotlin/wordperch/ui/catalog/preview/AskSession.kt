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
    COMPARE("Compare how the two books use tides.", "Two ways to read the tide", "Mara uses the tide as a clock. Cal West explains the forces behind that clock. One book gives us a deadline, the other a cause."),
    QUIZ("Test me on the difference.", "Quick check", "Which book explains why the water level changes?"),
    GUIDE("Make me a study guide.", "Reading the tide", "Use these two passages to connect the science to the story."),
    WAIT("How can I remember this idea?", "Finding a connection", "Checking the attached passage…"),
    OFFLINE("How can I remember this idea?", "Connection interrupted", "Your question and attachment are still here. Retry when you’re ready."),
    RESULT("How can I remember this idea?", "A memory cue", "Pair a detail with a question. For each tide line, ask “How much time is left?” Then close the book and try to recall the answer."),
    FREE("Help me remember more of what I read.", "Remembering what you read", "After a chapter, close the book and explain one idea in your own words. Tomorrow, try recalling it before you look back.")
}

internal class AskThread {
    val path = mutableStateListOf<AskTurn>()
    val questions = mutableStateListOf<String>()
    var expanded by mutableStateOf(false)
    var figureHidden by mutableStateOf(false)
    var figureFull by mutableStateOf(false)
    var event by mutableIntStateOf(1)
    var choice by mutableIntStateOf(-1)
    var activity by mutableStateOf(false)
    var saved by mutableStateOf(false)
    var title by mutableStateOf("")
    val prompt get() = questions.lastOrNull().orEmpty()
    val turn get() = path.lastOrNull()
    fun show(next: AskTurn, text: String) {
        if (turn == AskTurn.WAIT || turn == AskTurn.OFFLINE) {
            path.removeLast()
            questions.removeLast()
        }
        path.add(next)
        questions.add(text)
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
        path.size > 1 -> { path.removeLast(); questions.removeLast(); figureHidden = false; true }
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
    var onTv by mutableStateOf(false)
    var focus by mutableStateOf("")
    var pairedSource by mutableStateOf(false)
    var reviewSave by mutableStateOf(false)
    val guide = TextFieldState()
    val notes = mutableStateListOf<AskNote>()
    var retrySample by mutableStateOf(false)
    var stopped by mutableStateOf(false)
    fun select(index: Int = -1) {
        thread = threads[index] ?: AskThread()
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

internal fun Conversation.newAsk() {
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
    ask.historyPinned = false
}

internal fun Conversation.advanceAsk(next: AskTurn, text: String = next.prompt) {
    val first = askLanding
    if (first) {
        beginMessage()
        if (!temporary) {
            activeThread = journey.history.size
            journey.history.add(if (text != next.prompt) text.take(80) else if (next.recap) "The story so far" else next.title)
            journey.recentThread = activeThread
        }
        question = text
        draft = ""
        topic = if (next == AskTurn.COMPARE) Topic.MAP else Topic.KEY
    } else if (text != question && next !in listOf(AskTurn.WAIT, AskTurn.OFFLINE, AskTurn.RESULT)) {
        turns.add(text)
    }
    if (activeThread >= 0 && !temporary) ask.threads[activeThread] = askThread
    askThread.show(next, text)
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
        scope == "No book" && context.isEmpty() -> AskTurn.FREE
        "compare" in query || "both books" in query -> AskTurn.COMPARE
        "quiz" in query || "test me" in query -> AskTurn.QUIZ
        "study guide" in query -> AskTurn.GUIDE
        "catch me up" in query || "recap" in query -> AskTurn.RETURN
        "timeline" in query || "when did" in query -> AskTurn.TIME
        "what if" in query -> AskTurn.WHAT_IF
        "mother" in query || "relation" in query || "connect" in query -> AskTurn.BOND
        "trust" in query || "stay" in query -> AskTurn.WHY
        scope == "No book" || "remember" in query -> AskTurn.FREE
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
    ask.reviewSave = true
    if (ask.onTv) link = PhoneLink.CONNECTED
}

internal fun Conversation.keepAsk() {
    ask.notes.add(AskNote(askThread.title, ask.guide.text.toString(), activeThread))
    askThread.saved = true
    ask.reviewSave = false
}

internal fun Conversation.askBack(): Boolean {
    if (readingSource || surface == Surface.READING || surface == Surface.EXPLAIN) return false
    if (!journey.inAsk || lab.visible || study.active || journey.profileOpen || journey.privateTask != null) return false
    when {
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
        journey.away -> newAsk()
        else -> journey.tab(HOME)
    }
    return true
}

internal fun Conversation.askVoice() {
    ask.voiceOrigin = if (askLanding) Surface.ASK else Surface.CHAT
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
    if (keep) advanceAsk(AskTurn.WHY)
}
