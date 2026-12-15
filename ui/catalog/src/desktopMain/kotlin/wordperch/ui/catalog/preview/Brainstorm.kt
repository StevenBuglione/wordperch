package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.*
import wordperch.ui.catalog.preview.Place.*
import kotlin.math.pow
import kotlin.math.roundToInt

/** Scripted turns for the Playground. No service, recorder, durable store or executable UI. */
internal data class IdeaFrame(
    val page: Place,
    val question: String = "",
    val loss: Int = 10,
    val price: Int = 12,
    val proof: Int = 0,
    val slide: Int = 0,
    val choice: Int = -1,
    val family: Boolean = true,
    val evidenceOpen: Boolean = false,
    val laterEvidence: Boolean = false,
    val month: Int = 6,
) {
    fun subscribers(month: Int) = (100 * (1 - loss / 100.0).pow(month)).roundToInt()
    val revenue get() = price * subscribers(6)
}

internal data class Discovery(val title: String, val path: List<IdeaFrame>, val draft: String, val origin: String, val quote: String)
internal enum class Tray { MENU, SAVE, VOICE, HISTORY, PROMPTS, REMOVE }

internal class Brainstorm {
    private val trail = mutableStateListOf<IdeaFrame>()
    val history: List<IdeaFrame> get() = trail
    val frame get() = trail.last()
    val page get() = trail.lastOrNull()?.page
    var parked by mutableStateOf(false)
    var reader by mutableStateOf(false)
    var expanded by mutableStateOf(true)
    var inChat by mutableStateOf(false)
    var previousAnswer by mutableStateOf<Topic?>(null)
    var previousQuestion by mutableStateOf("")
    var previousTurns by mutableStateOf<List<String>>(emptyList())
    var showAnchor by mutableStateOf(true)
    val visible get() = trail.isNotEmpty() && !parked
    var paired by mutableStateOf(false)
    var tray by mutableStateOf<Tray?>(null)
    val input = TextFieldState()
    val draft = TextFieldState()
    val saveName = TextFieldState()
    val saved = mutableStateListOf<Discovery>()
    var origin by mutableStateOf(BOOK)
    var quote by mutableStateOf(PASSAGE)
    var revision by mutableIntStateOf(0)
    var oldDraft by mutableStateOf<String?>(null)
    var suggestion by mutableStateOf(false)
    var suggestionMode by mutableIntStateOf(1)
    var dismissed by mutableStateOf(false)
    var pausedSuggestion by mutableStateOf(false)
    var voiceRunning by mutableStateOf(false)
    var notice by mutableStateOf("")
    var removing by mutableIntStateOf(-1)
    var touring by mutableStateOf(false)
    var tourIndex by mutableIntStateOf(-1)
        private set
    val tourLabel get() = "Step " + (tourIndex+1) + " of " + demoTurns.size

    fun playTurn(index: Int) {
        if (index !in demoTurns.indices) {
            touring=false
            return
        }
        val next=demoTurns[index]
        if (index==0) start(IDEAS,BOOK,PASSAGE)
        else if (next.page==SIMULATE && page==SIMULATE) change(frame.copy(question=next.question,loss=5))
        else go(next.page,next.question)
        if (privatePage) paired=true
        tourIndex=index
        touring=true
    }

    val modelContext get() = trail.lastOrNull { it.page in listOf(
        SIMULATE, CRITIQUE, IDEAS, ANCHOR_IDEA, KINSHIP, THREADLINE, FORK, CONTRAST, FINDINGS
    ) }?.page in listOf(SIMULATE,CRITIQUE)
    val privatePage get() = page in listOf(MANUSCRIPT, DISCOVERIES, RESEARCH, NUDGE) ||
        tray in listOf(Tray.SAVE, Tray.REMOVE, Tray.HISTORY)

    fun start(at: Place, book: String, passage: String) {
        close()
        origin = book
        quote = passage
        draft.setTextAndPlaceCursorAtEnd("")
        oldDraft = null
        suggestion = false
        if (at in listOf(MANUSCRIPT, CRITIQUE, SLIDES, LESSON)) go(SIMULATE)
        if (at == FINDINGS) go(RESEARCH)
        go(at)
        if (at == LIVEVOICE) tray = Tray.VOICE
    }

    fun close() {
        touring=false
        tourIndex=-1
        trail.clear()
        parked = false
        reader = false
        expanded = true
        inChat = false
        previousAnswer = null
        previousTurns = emptyList()
        showAnchor = true
        tray = null
        paired = false
        notice = ""
        voiceRunning = false
        input.setTextAndPlaceCursorAtEnd("")
    }

    fun back() {
        touring=false
        notice = ""
        when {
            tray != null -> { tray = null; voiceRunning = false }
            trail.size > 1 -> { trail.removeLast(); revision++ }
            else -> close()
        }
    }

    fun go(at: Place, question: String = "", proof: Int = 0, family: Boolean = true) {
        require(at.shelf == Shelf.LIVE)
        touring=false
        tray = null
        voiceRunning = false
        notice = ""
        val previous = trail.lastOrNull() ?: IdeaFrame(at)
        if (!reader && (at==IDEAS || at==KINSHIP || at==THREADLINE)) origin=BOOK
        val next = IdeaFrame(at, question, previous.loss, previous.price, proof, family=family)
        trail.add(next)
        if (at == MANUSCRIPT && draft.text.isEmpty()) draft.setTextAndPlaceCursorAtEnd(
            if (modelContext) "Try a six-month subscription with 100 members. At $"+next.price+
                " a month and "+next.loss+"% monthly churn, about "+next.subscribers(6)+
                " will remain. Interview people who leave before investing in new signups."
            else "Elin teaches Mara to read the tide. Jory gives her the time to act. The map is a lesson in judgment as much as navigation."
        )
        revision++
    }

    fun change(next: IdeaFrame) {
        touring=false
        trail[trail.lastIndex] = next
        notice = ""
    }

    fun revisit(index: Int) {
        while (trail.lastIndex > index) trail.removeLast()
        tray = null
        revision++
    }

    fun ask(text: String, display: String = text) {
        val q = text.trim()
        if (q.isBlank()) return
        val normalized = q.lowercase()
        fun mentions(vararg terms: String) = terms.any { it in normalized }
        val destination = sampleDestination(q)
        if (destination == null) {
            input.setTextAndPlaceCursorAtEnd(q)
            tray = Tray.PROMPTS
            return
        }
        val reference = if (modelContext && frame.page in listOf(MANUSCRIPT,SLIDES,LESSON)) 4
            else if (frame.page in listOf(MANUSCRIPT,SLIDES,LESSON)) 0 else referenceFor(frame)
        input.setTextAndPlaceCursorAtEnd("")
        go(destination, display.trim(), proof = reference, family = !mentions("jory","key","trust"))
        if (destination == SIMULATE) {
            val loss = Regex("""(\d{1,3})\s*%""").find(q)?.groupValues?.get(1)?.toIntOrNull()
            if (loss != null) change(frame.copy(loss=loss.coerceIn(0,30)))
        }
    }

    fun proposeSave() {
        saveName.setTextAndPlaceCursorAtEnd(ideaTitle(frame))
        tray = Tray.SAVE
    }

    fun save() {
        val title = saveName.text.toString().trim()
        if (title.isEmpty()) return
        saved.add(0, Discovery(title,trail.toList(),draft.text.toString(),
            if (modelContext) "The Reader’s Club" else origin,quote))
        tray = null
        notice = "Saved to Discoveries"
    }

    fun reopen(item: Discovery) {
        trail.clear()
        trail.addAll(item.path)
        origin = item.origin
        quote = item.quote
        draft.setTextAndPlaceCursorAtEnd(item.draft)
        oldDraft = null
        suggestion = false
        tray = null
        notice = ""
        revision++
    }

    fun seed() {
        saved.add(Discovery("The cost of losing readers",listOf(IdeaFrame(SIMULATE,loss=5)),"",BOOK,PASSAGE))
        saved.add(Discovery("A promise kept",listOf(IdeaFrame(IDEAS),IdeaFrame(THREADLINE)),"",BOOK,PASSAGE))
    }
}

internal fun Conversation.brainstorm(at: Place? = null) {
    val j = journey
    val audio = j.current == AUDIO || j.current == PODCAST
    lab.pausedSuggestion=false
    j.listening = false
    j.playing = false
    study.playing = false
    val book = if (audio) names[j.volume] else j.title
    val chapter = if (audio) tracks[j.volume][j.episode] else j.sampleText
    val direct = !audio && j.book == 0 && j.chapter == 7
    lab.start(at ?: if (direct) IDEAS else ANCHOR_IDEA,if (at==IDEAS) BOOK else book,chapter)
}


/** The tour and the offscreen recording use the same in-memory transitions as the buttons. */
internal val demoTurns = listOf(
    IdeaFrame(IDEAS),
    IdeaFrame(KINSHIP,"Who was her mother?"),
    IdeaFrame(THREADLINE,"Show me how this unfolded."),
    IdeaFrame(FORK,"What if Jory had left?"),
    IdeaFrame(CONTRAST,"Where else have I read about tides?"),
    IdeaFrame(RESEARCH,"Can we look beyond the book?"),
    IdeaFrame(FINDINGS,"Preview the fictional result."),
    IdeaFrame(SIMULATE,"Try a subscription model for my reading club."),
    IdeaFrame(SIMULATE,"What if only 5% leave every month?"),
    IdeaFrame(CRITIQUE,"What might I be missing?"),
    IdeaFrame(MANUSCRIPT,"Turn that into a plan."),
    IdeaFrame(SLIDES,"Show the plan as slides."),
    IdeaFrame(LESSON,"Test my understanding.")
)


internal fun sampleDestination(text: String): Place? {
    val normalized = text.lowercase()
    fun mentions(vararg terms: String) = terms.any { it in normalized }
    return when {
        mentions("what if","instead","alternate","had left") && !mentions("%","churn") -> FORK
        mentions("mother","father","family","taught","parents") || Regex("""\belin\b""").containsMatchIn(normalized) -> KINSHIP
        mentions("timeline","unfolds","when","how did","events") -> THREADLINE
        mentions("web","outside","research","look up") -> RESEARCH
        mentions("compare","across","other book") -> CONTRAST
        mentions("slide","presentation") -> SLIDES
        mentions("draft","plan","document","write") -> MANUSCRIPT
        mentions("quiz","teach","practice","course") -> LESSON
        mentions("challenge","overlook","risk","critique") -> CRITIQUE
        mentions("model","business","subscription","churn","%","price") -> SIMULATE
        mentions("jory","key") -> KINSHIP
        mentions("who","relationship","map") -> IDEAS
        mentions("source","passage","citation") -> PROOF
        else -> null
    }
}
