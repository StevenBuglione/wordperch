package wordperch.ui.catalog.preview

import androidx.compose.runtime.*
import wordperch.ui.catalog.preview.Place.*

/** One book discussion can be put away. The reader keeps its own navigation and position. */
internal val readingPlaces = setOf(PAGE, ALONG, FOCUS, PLAYER, LISTEN)

internal val Conversation.canResumeBookChat get() = lab.parked && lab.origin == journey.title && lab.quote == journey.sampleText

internal fun Conversation.askFromPage(fresh: Boolean = false) {
    val j = journey
    if (j.current == MARK) {
        j.back()
        if (j.current !in readingPlaces) visit(PAGE)
    }
    j.playing = false
    j.listening = false
    j.selecting = false
    val resume = !fresh && canResumeBookChat
    if (!resume) {
        brainstorm(ANCHOR_IDEA)
        lab.expanded = false
    }
    lab.parked = false
    lab.reader = true
    lab.inChat = false
}

internal fun Conversation.leaveThread() {
    panel = null
    val b = lab
    b.touring = false
    b.tray = null
    b.voiceRunning = false
    b.notice = ""
    b.paired = false
    if (b.reader || b.inChat) b.parked = true else b.close()
}

internal fun Conversation.resumeDiscussion() {
    lab.reader = false
    lab.inChat = true
    lab.expanded = true
    lab.parked = false
    panel = null
}

/** Route only the fictional book's sample questions. Ordinary chat keeps its original fallback. */
internal fun Conversation.visualQuestion(prompt: String, display: String = prompt): Boolean {
    // A quotation or note is context, never the user's request.
    if (prompt == Topic.KEY.prompt || sampleDestination(prompt) == null) return false
    val hasAnswer = surface != Surface.ASK
    if (!lab.parked || !lab.inChat || !hasAnswer || lab.reader) {
        lab.start(ANCHOR_IDEA, BOOK, PASSAGE)
        lab.previousAnswer = if (hasAnswer) topic else null
        lab.previousQuestion = question ?: topic.prompt
        lab.previousTurns = if (hasAnswer) turns.toList() else emptyList()
        lab.showAnchor = false
    }
    resumeDiscussion()
    lab.ask(prompt, display)
    return true
}

internal val Brainstorm.atMap get() = origin == BOOK && quote == PASSAGE
internal val Brainstorm.firstExplanation get() = page == ANCHOR_IDEA && atMap

internal class ReadingWalk {
    var step by mutableIntStateOf(-1)
    var playing by mutableStateOf(false)
    val labels = listOf("Read", "Select a line", "Explain", "Ask a follow-up", "Meet Elin",
        "Expand chat", "Trace the story", "Check the source", "Return to chat", "Return to the book")

    fun next(c: Conversation) {
        val b = c.lab
        when (++step) {
            0 -> c.visit(PAGE)
            1 -> c.journey.selecting = true
            2 -> c.askFromPage(true)
            3 -> c.draft = "Who taught Mara to read the map?"
            4 -> c.send()
            5 -> b.expanded = true
            6 -> { c.draft = "Show me how the story unfolds."; c.send() }
            7 -> b.go(PROOF, proof = 0)
            8 -> b.back()
            9 -> c.leaveThread()
        }
        if (step >= labels.lastIndex) playing = false
    }
}
