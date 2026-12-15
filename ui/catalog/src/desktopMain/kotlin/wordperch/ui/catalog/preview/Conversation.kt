package wordperch.ui.catalog.preview

import androidx.compose.runtime.*
import androidx.compose.ui.geometry.Offset
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd

/** Synthetic, in-memory scenes for choosing the interaction design. No AppModel, storage or transport. */
internal enum class Scene(val title: String) {
    HANDOFF("TV + phone study"), RECAP("Catch me up"), MOMENTS("Story · second beat"), SUMMARY("Short recap"), PEOPLE("Who’s who"),
    PERSON("Character"), LORE("Explore a clue"), CONNECTIONS("Relationships"), LIFE("Character timeline"), PASSAGE("Cited passage"), QUIZ("Quick quiz"), HINT("Try again"), FEEDBACK("Answer"),
    HELP("Side chat"), COACH("Voice coach"), PORTRAITS("Who said it?"), CLUE("Find the clue"),
    RESULT("Quiz result"), REVIEW("Review a miss"),
    EXPLORE("Book explorer"), BIO("Character biography"), BOND("Family & relationships"), INQUIRY("Character question"), ENTRY("Lore entry"),
    ASK("Ask about a book"), EXPLAIN("Explain a passage"), CHAT("Conversation"), SOURCE("View source"),
    VOICE("Voice"), LISTEN("Listening"), MODELS("Model picker"), CATALOG("All models"), HISTORY("Recent chats"), ADD("Add context"), DRAFT("Draft with a note"),
    NOTE("Saved note"),
    PAIR("Connect phone"), REMOTE("Phone remote");

    fun supports(frame: Viewport) = when (this) {
        HANDOFF, PAIR, REMOTE -> frame == Viewport.TV
        MODELS, CATALOG, ADD, NOTE -> frame != Viewport.TV
        else -> true
    }
}

internal enum class PhoneLink { OFF, INVITED, CONNECTED }

internal enum class Surface { ASK, CHAT, READING, EXPLAIN, VOICE }
internal enum class Panel(val title: String) {
    HISTORY("Chats"), CHAT_MENU("Chat options"), FILTERS("Sort and filter"), SOURCE("Source"), MODEL("Model"), ALL("All models"), EFFORT("Effort"),
    SCOPE("Reading context"), ADD("Add to chat"), VOICE("Voice settings"), NOTE("Notebook"),
    LIBRARY("Library"), HOME("Home"),
}

internal enum class Topic(val title: String, val prompt: String, val answer: String) {
    KEY("Mara and the key", "Why did Mara trust Jory?",
        "Jory had already kept a promise when no one was watching.\n\nIn Chapter 6 he stays at the gate after his shift ends. Giving him the key is Mara’s way of saying she noticed."),
    MAP("The harbour map", "Explain this passage",
        "She’s working out how long Jory has before the gate closes.\n\nEach tide line marks one hour. Her mother taught her to read the map like a clock."),
    RECAP("Before chapter seven", "Catch me up",
        "Mara reached the harbour just after the bell. Jory was still guarding the gate, so she gave him the key.\n\nNow the tide is rising. The marks on her map tell her how much time they have left."),
    QUIZ("A quick review", "Quiz me on the harbour", "What tells Mara how much time is left before the gate closes?"),
}

internal const val BOOK = "The River Gate"
internal const val PASSAGE = "Mara traced the tide lines on the map, counting the hours as her mother had taught her."
internal const val NOTE = "Trust is what you do when nobody asks."
internal val models = listOf(
    "Sonnet 5.5" to "Claude · Everyday reading",
    "Opus 5.5" to "Claude · In-depth analysis",
    "GPT-4.1" to "ChatGPT · Quick questions",
    "Haiku 5.5" to "Claude · Short summaries",
    "GPT-5" to "ChatGPT · Complex questions",
)

internal data class ChatSnapshot(
    val topic: Topic, val question: String? = null, val turns: List<String> = emptyList(),
    val draft: String = "", val context: String = ""
)

internal class Conversation(scene: Scene) {
    val ask = AskSession()
    val walk = ReadingWalk()
    val journey = Journey()
    val lab = Brainstorm()
    val study = StudySession(scene)
    // Coordinates in the Playground window, where each device frame can have a different scale.
    var origin by mutableStateOf(Offset.Zero)
    var composer by mutableStateOf(Offset.Zero)
    var surface by mutableStateOf(when (scene) {
        Scene.ASK, Scene.HISTORY, Scene.ADD, Scene.DRAFT, Scene.PAIR, Scene.REMOTE -> Surface.ASK
        Scene.EXPLAIN -> Surface.EXPLAIN
        Scene.VOICE, Scene.LISTEN -> Surface.VOICE
        else -> if (study.active) Surface.ASK else Surface.CHAT
    })
    var panel by mutableStateOf(when (scene) {
        Scene.SOURCE -> Panel.SOURCE
        Scene.MODELS -> Panel.MODEL
        Scene.CATALOG -> Panel.ALL
        Scene.HISTORY -> Panel.HISTORY
        Scene.ADD -> Panel.ADD
        Scene.NOTE -> Panel.NOTE
        else -> null
    })
    var topic by mutableStateOf(when (scene) {
        Scene.EXPLAIN -> Topic.MAP
        else -> Topic.KEY
    })
    var model by mutableIntStateOf(0)
    var effort by mutableStateOf("Medium")
    var scope by mutableStateOf("Through Chapter 7")
    var link by mutableStateOf(when (scene) {
        Scene.PAIR -> PhoneLink.INVITED
        Scene.REMOTE, Scene.HANDOFF -> PhoneLink.CONNECTED
        else -> PhoneLink.OFF
    })
    var typing by mutableStateOf(false)
    var displayQuestion by mutableStateOf<String?>(null)
    val tvInput = TextFieldState()
    val phoneDraft = TextFieldState()
    var phoneSaved by mutableStateOf(false)
    var muted by mutableStateOf(false)
    var speaking by mutableStateOf(scene != Scene.LISTEN)
    var showText by mutableStateOf(true)
    val inbox get() = journey.current == Place.CHATS && !lab.visible
    var returnToThread by mutableStateOf(false)
    var activeThread by mutableIntStateOf(if (scene == Scene.CHAT) 0 else -1)
    var temporary by mutableStateOf(false)
    var readPreview by mutableStateOf<String?>(null)
    fun rememberThread() {
        if (activeThread < 0 || temporary || lab.visible) return
        journey.sessions[activeThread] = ChatSnapshot(topic, question, turns.toList(),
            chatInput.text.toString(), threadContext)
    }

    fun openSession(index: Int) {
        val j = journey
        rememberThread()
        val entry = j.session(index)
        j.thread = index
        if (j.enabled("unread$index")) j.toggle("unread$index")
        if (j.visible) discuss(entry.topic) else open(entry.topic)
        if (study.active) return
        ask.select(index)
        activeThread = index
        question = entry.question
        turns.addAll(entry.turns)
        draft = entry.draft
        context = entry.context
    }

    fun startTemporary() {
        val books = askBooks
        discuss()
        askThread.books = books
        temporary = true
    }

    var focusSearch by mutableStateOf(false)
    private val newMessage = TextFieldState()
    private var newContext by mutableStateOf("")
    private var threadContext by mutableStateOf(if (scene == Scene.DRAFT) NOTE else "")
    val input get() = when {
        lab.visible -> lab.input
        inbox -> newMessage
        else -> chatInput
    }
    private val chatInput = TextFieldState(if (scene == Scene.DRAFT) "How does this change the way Mara sees Jory?" else "")
    var draft: String
        get() = input.text.toString()
        set(value) = input.setTextAndPlaceCursorAtEnd(value)
    var question by mutableStateOf<String?>(null)
    var sourceReturn by mutableStateOf(Surface.CHAT)
    var context: String
        get() = if (inbox) newContext else threadContext
        set(value) { if (inbox) newContext = value else threadContext = value }
    val saved = mutableStateListOf<Topic>().apply { if (scene == Scene.NOTE) add(Topic.KEY) }
    val turns = mutableStateListOf<String>()
    var fromReader by mutableStateOf(scene == Scene.EXPLAIN)
    var readingSource by mutableStateOf(false)

    fun open(next: Topic? = null) {
        rememberThread()
        returnToThread = false
        temporary = false
        activeThread = -1
        ask.select()
        if (lab.visible) leaveThread()
        lab.inChat = false
        panel = null
        if (next == Topic.RECAP || next == Topic.QUIZ) {
            study.show(if (next == Topic.RECAP) StudyPage.MOMENTS else StudyPage.QUIZ)
            return
        }
        study.close()
        phoneSaved = false
        displayQuestion = null
        typing = false
        surface = if (next == null) Surface.ASK else Surface.CHAT
        topic = next ?: Topic.KEY
        turns.clear()
        question = null
        readingSource = false
        context = ""
        draft = ""
        fromReader = false
    }

    fun startScene(frame: Viewport, scene: Scene) = apply {
        if (scene == Scene.HISTORY && frame.device == wordperch.ui.tokens.Device.PHONE) {
            journey.tab(Place.CHATS)
        }
        if (frame == Viewport.TV) {
            forDisplay()
            if (scene == Scene.DRAFT) {
                typing = true
                tvInput.setTextAndPlaceCursorAtEnd(Topic.KEY.prompt)
            }
        }
    }

    fun forDisplay() = apply {
        typing = false
        if (journey.catalogSearch.includeNotes) journey.catalogSearch.resetPrivate()
        if (surface == Surface.VOICE) link = PhoneLink.CONNECTED
    }

    fun disconnect() {
        ask.sharePreview = null
        ask.pairedSource = false
        if (journey.catalogSearch.phone) {
            journey.catalogSearch.back()
            link = PhoneLink.OFF
            return
        }
        link = PhoneLink.OFF
        tvInput.setTextAndPlaceCursorAtEnd("")
        phoneDraft.setTextAndPlaceCursorAtEnd("")
        phoneSaved = false
        typing = false
        open()
    }

    /** Start from the chat list without reusing a previous thread's draft or turns. */
    fun beginMessage() {
        if (!inbox) return
        val text = draft
        val books = askBooks
        val attached = context
        draft = ""
        context = ""
        discuss()
        draft = text
        context = attached
        askThread.books = books
    }

    fun talk(preview: String? = null) {
        if (journey.inAsk && !lab.visible && preview == null) return askVoice()
        beginMessage()
        readPreview = preview
        muted = false
        speaking = false
        panel = null
        surface = Surface.VOICE
    }

    fun send() {
        val text = draft.trim()
        if (text.isEmpty()) return
        if (askFromInput(text)) return
        beginMessage()
        val message = if (context.isEmpty()) text else "$context\n$text"
        if (lab.visible) {
            lab.ask(text, message)
            if (lab.tray != Tray.PROMPTS) context = ""
            return
        }
        if (visualQuestion(text, message)) {
            chatInput.setTextAndPlaceCursorAtEnd("")
            context = ""
            return
        }
        if (surface == Surface.ASK) {
            question = message
            if (!temporary) {
                activeThread = journey.history.size
                journey.history.add(text.lineSequence().first().take(80))
            }
        } else turns.add(message)
        draft = ""
        context = ""
        surface = Surface.CHAT
        panel = null
        rememberThread()
        if (activeThread >= 0) journey.recentThread = activeThread
    }

    fun back() {
        if (journey.current?.shelf == Shelf.WRITE && !study.active && !journey.profileOpen && journey.journal.close(journey.current)) return
        if (askBack()) return
        when {
            (lab.visible || inbox) && panel != null -> panel = when (panel) {
                Panel.ALL, Panel.EFFORT -> Panel.MODEL
                else -> null
            }
            lab.visible && (lab.tray != null || lab.page == Place.PROOF) -> lab.back()
            lab.visible && (lab.reader || lab.inChat) -> leaveThread()
            lab.visible -> lab.back()
            journey.selecting -> journey.selecting = false
            journey.profileOpen -> if (journey.switching) journey.switching = false else journey.closeMenu()
            study.active -> study.back()
            journey.visible -> {
                if (journey.privateTask == null && journey.current?.privateOnTv() == true) link = PhoneLink.OFF
                if (journey.current == Place.FIND && journey.catalogSearch.phone) link = PhoneLink.OFF
                journey.back()
            }
            typing -> typing = false
            link == PhoneLink.INVITED -> link = PhoneLink.OFF
            panel == Panel.ALL || panel == Panel.EFFORT -> panel = Panel.MODEL
            panel != null -> panel = null
            surface == Surface.VOICE -> surface = Surface.CHAT
            surface == Surface.READING && readingSource -> {
                readingSource = false
                surface = sourceReturn
            }
            journey.away && fromReader -> { fromReader = false; journey.back() }
            surface == Surface.EXPLAIN || (surface == Surface.CHAT && fromReader) -> surface = Surface.READING
            journey.away -> { rememberThread(); journey.back() }
            else -> open()
        }
    }
}

internal val Conversation.spoken get() = when (topic) {
    Topic.KEY -> "He stayed at the gate long after his watch ended. She knew he’d keep his word."
    else -> topic.answer.substringBefore("\n")
}

internal val Conversation.citation get() = if (topic == Topic.MAP) "Chapter 2 · Her mother’s lesson" else "Chapter 6 · The river gate"
