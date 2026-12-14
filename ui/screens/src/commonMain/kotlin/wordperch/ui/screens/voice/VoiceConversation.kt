package wordperch.ui.screens.voice

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_voice_account_denied
import wordperch.ui.screens.resources.study_voice_answering
import wordperch.ui.screens.resources.study_voice_answering_aloud
import wordperch.ui.screens.resources.study_voice_connecting
import wordperch.ui.screens.resources.study_voice_dropped
import wordperch.ui.screens.resources.study_voice_ended
import wordperch.ui.screens.resources.study_voice_follow_up_speak
import wordperch.ui.screens.resources.study_voice_follow_up_type
import wordperch.ui.screens.resources.study_voice_listening
import wordperch.ui.screens.resources.study_voice_mic_denied
import wordperch.ui.screens.resources.study_voice_no_answer
import wordperch.ui.screens.resources.study_voice_nothing_heard
import wordperch.ui.screens.resources.study_voice_paused
import wordperch.ui.screens.resources.study_voice_ready_speak
import wordperch.ui.screens.resources.study_voice_ready_type
import wordperch.ui.screens.resources.study_voice_thinking
import wordperch.ui.screens.i18n.tr

/** The passage on screen when the reader chose Talk. The conversation stays scoped to this book. */
data class VoicePassage(
    /** Who the conversation belongs to: the reader, or a paired display's pairing. */
    val readerId: String,
    val bookId: String,
    val bookTitle: String,
    val chapter: String?,
    val href: String,
    val offset: Int,
    val excerpt: String,
)

/** How answers arrive. Text only never plays audio; asking stays a separate, deliberate choice. */
enum class VoiceReplies { SPOKEN, TEXT }

/**
 * A conversation service for the reader. Shipping platforms supply none, so the reader shows no
 * Talk action. The catalog and tests use [SimulatedVoice]; a live transport stays opt-in until its
 * reliability and eligibility reviews pass.
 */
interface VoiceTransport {
    /** The account the conversation uses, as the reader knows it, such as "ChatGPT · Account 1". */
    val account: String
    /** Where spoken replies play, such as "This device's speaker" or "TV speakers". */
    val audioDestination: String
    /** Whether this device can hear the reader. Without it, the conversation is text only. */
    val canHear: Boolean
    /** Whether Talk is offered to this reader now; a server's voice is offered only to those it allows. */
    val ready: Boolean get() = true
    /** Asks again whether Talk is offered, when the reader opens a book. */
    suspend fun refresh() {}
    /** Opens a session for one passage. [events] may arrive late, after [VoiceLink.close]. */
    fun open(passage: VoicePassage, replies: VoiceReplies, events: (VoiceEvent) -> Unit): VoiceLink
}

/** One open session. Every call is a deliberate reader action relayed by [VoiceConversation]. */
interface VoiceLink {
    /** Opens one listening window. */
    fun listen()
    /** Sends a typed question. */
    fun send(text: String)
    /** Stops listening, any pending answer and any audio now. The session stays open. */
    fun cancel()
    /** Changes how later replies arrive; audio playing now stops first. */
    fun replies(mode: VoiceReplies)
    fun close()
}

sealed interface VoiceEvent {
    data object Connected : VoiceEvent
    /** The device or the account refused. [microphone] when only hearing was refused. */
    data class Denied(val microphone: Boolean) : VoiceEvent
    data class Heard(val text: String, val final: Boolean) : VoiceEvent
    data class Answer(val text: String, val final: Boolean) : VoiceEvent
    data object AudioStarted : VoiceEvent
    data object AudioEnded : VoiceEvent
    data object Dropped : VoiceEvent
}

enum class VoicePhase { CONNECTING, READY, LISTENING, THINKING, ANSWERING, TIMED_OUT, DROPPED, PAUSED, DENIED, ENDED }

/** One line of the conversation, kept in memory only while the panel is open. */
data class VoiceLine(val fromReader: Boolean, val text: String, val interrupted: Boolean = false)

/**
 * The reader's side of one conversation about a passage. Nothing listens, connects or plays unless the
 * reader asked for it in this session. Events from a closed or replaced link, and audio that was not
 * requested by the current question, are ignored and silenced.
 */
class VoiceConversation(
    private val transport: VoiceTransport,
    private val scope: CoroutineScope,
    /** How long a listening window waits for the reader to finish speaking. */
    private val listenTimeoutMillis: Long = 8_000,
    /** How long a question waits for the start of an answer. */
    private val answerTimeoutMillis: Long = 20_000,
) {
    var phase by mutableStateOf(VoicePhase.ENDED)
        private set
    var replies by mutableStateOf(VoiceReplies.SPOKEN)
        private set
    var passage by mutableStateOf<VoicePassage?>(null)
        private set
    /** Words heard so far in the current listening window. */
    var hearing by mutableStateOf("")
        private set
    var playing by mutableStateOf(false)
        private set
    /** Whether hearing was refused on this device; Speak stays unavailable until a new conversation. */
    var microphoneDenied by mutableStateOf(false)
        private set
    val lines = mutableStateListOf<VoiceLine>()
    val account get() = transport.account
    val audioDestination get() = transport.audioDestination
    val canHear get() = transport.canHear && !microphoneDenied

    private var link: VoiceLink? = null
    private var generation = 0
    private var timer: Job? = null
    private var answer = StringBuilder()
    private var answerOpen = false

    val active get() = phase != VoicePhase.ENDED

    /** The one deliberate entry: connects for [at] and waits. It never starts listening. */
    fun start(at: VoicePassage) {
        if (active) end()
        passage = at
        microphoneDenied = false
        connect()
    }

    private fun connect() {
        val at = passage ?: return
        val mine = ++generation
        phase = VoicePhase.CONNECTING
        var opened: VoiceLink? = null
        opened = transport.open(at, replies) { event ->
            when {
                mine == generation -> receive(event)
                // A link this conversation has left may never resume anything: silence it again.
                event is VoiceEvent.AudioStarted -> { lateAudio++; opened?.cancel() }
            }
        }
        link = opened
    }

    /** Audio events that arrived from a link after it was closed or replaced, each silenced. */
    var lateAudio = 0
        private set
    /** Why the last wait ended: no answer to a question, rather than nothing heard. */
    private var noAnswer = false
    private val asking get() = phase in setOf(VoicePhase.READY, VoicePhase.TIMED_OUT) ||
        phase == VoicePhase.DENIED && microphoneDenied

    /** Opens one listening window for a question or follow-up. */
    fun speak() {
        if (phase !in setOf(VoicePhase.READY, VoicePhase.TIMED_OUT) || !canHear) return
        hearing = ""
        phase = VoicePhase.LISTENING
        link?.listen()
        countdown(listenTimeoutMillis)
    }

    /** Sends a typed question or follow-up. */
    fun type(text: String) {
        val words = text.trim().take(2_000)
        if (words.isEmpty() || !asking) return
        lines.add(VoiceLine(true, words))
        ask()
        link?.send(words)
    }

    /** Stops the answer being said or prepared, or the listening window, and waits for the reader. */
    fun interrupt() {
        when (phase) {
            VoicePhase.LISTENING -> { hearing = ""; link?.cancel() }
            VoicePhase.THINKING, VoicePhase.ANSWERING -> { closeAnswer(interrupted = true); link?.cancel() }
            else -> return
        }
        playing = false
        timer?.cancel()
        phase = VoicePhase.READY
    }

    /** Changing to text only silences any audio at once. Changing back plays nothing until the next answer. */
    fun choose(mode: VoiceReplies) {
        if (mode == replies) return
        replies = mode
        if (mode == VoiceReplies.TEXT && playing) playing = false
        link?.replies(mode)
    }

    /** After a drop, a timeout or a pause, only the reader's choice continues. Nothing plays again. */
    fun resume() {
        when (phase) {
            VoicePhase.DROPPED -> { link?.close(); link = null; connect() }
            VoicePhase.PAUSED, VoicePhase.TIMED_OUT -> phase = VoicePhase.READY
            else -> Unit
        }
    }

    /** The app went to the background: stop hearing and playing, and wait for the reader to return. */
    fun background() {
        if (phase in setOf(VoicePhase.LISTENING, VoicePhase.THINKING, VoicePhase.ANSWERING)) {
            interrupt()
            phase = VoicePhase.PAUSED
        }
    }

    /** Ends the conversation and forgets it: the passage, the words and the session. */
    fun end() {
        generation++
        timer?.cancel()
        link?.close()
        link = null
        playing = false
        phase = VoicePhase.ENDED
        passage = null
        hearing = ""
        answer = StringBuilder()
        answerOpen = false
        lines.clear()
    }

    private fun ask() {
        phase = VoicePhase.THINKING
        answer = StringBuilder()
        answerOpen = false
        countdown(answerTimeoutMillis)
    }

    private fun countdown(millis: Long) {
        timer?.cancel()
        val mine = generation
        val waiting = phase
        timer = scope.launch {
            delay(millis)
            if (mine != generation || phase != waiting) return@launch
            link?.cancel()
            hearing = ""
            noAnswer = waiting == VoicePhase.THINKING
            if (noAnswer) closeAnswer(interrupted = true)
            phase = VoicePhase.TIMED_OUT
        }
    }

    private fun closeAnswer(interrupted: Boolean) {
        if (!answerOpen) return
        answerOpen = false
        val last = lines.lastIndex
        if (last >= 0 && !lines[last].fromReader) lines[last] = lines[last].copy(interrupted = interrupted)
    }

    private fun receive(event: VoiceEvent) {
        when (event) {
            VoiceEvent.Connected -> if (phase == VoicePhase.CONNECTING) phase = VoicePhase.READY
            is VoiceEvent.Denied -> {
                timer?.cancel()
                if (event.microphone) {
                    microphoneDenied = true
                    hearing = ""
                }
                phase = VoicePhase.DENIED
            }
            is VoiceEvent.Heard -> {
                if (phase != VoicePhase.LISTENING) return
                hearing = event.text.take(2_000)
                if (event.final) {
                    val words = hearing.trim()
                    hearing = ""
                    if (words.isEmpty()) { timer?.cancel(); noAnswer = false; phase = VoicePhase.TIMED_OUT; return }
                    lines.add(VoiceLine(true, words))
                    ask()
                }
            }
            is VoiceEvent.Answer -> {
                if (phase != VoicePhase.THINKING && phase != VoicePhase.ANSWERING) return
                if (!answerOpen) { answerOpen = true; lines.add(VoiceLine(false, "")) }
                answer.append(event.text)
                lines[lines.lastIndex] = VoiceLine(false, answer.toString().take(4_000))
                if (phase == VoicePhase.THINKING) { timer?.cancel(); phase = VoicePhase.ANSWERING }
                if (event.final) { answerOpen = false; if (!playing) phase = VoicePhase.READY }
            }
            VoiceEvent.AudioStarted -> {
                // Audio plays only for the question being answered, and only when spoken replies are on.
                if (replies == VoiceReplies.SPOKEN && (phase == VoicePhase.THINKING || phase == VoicePhase.ANSWERING)) {
                    playing = true
                    if (phase == VoicePhase.THINKING) { timer?.cancel(); phase = VoicePhase.ANSWERING }
                } else link?.cancel()
            }
            VoiceEvent.AudioEnded -> {
                if (!playing) return
                playing = false
                if (phase == VoicePhase.ANSWERING && !answerOpen) phase = VoicePhase.READY
            }
            VoiceEvent.Dropped -> {
                if (phase == VoicePhase.ENDED) return
                timer?.cancel()
                closeAnswer(interrupted = true)
                hearing = ""
                playing = false
                generation++
                link?.close()
                phase = VoicePhase.DROPPED
            }
        }
    }

    /** What the panel announces when the phase changes. */
    fun status(): String = when (phase) {
        VoicePhase.CONNECTING -> tr(Res.string.study_voice_connecting, transport.account)
        VoicePhase.READY -> when {
            lines.isEmpty() && canHear -> tr(Res.string.study_voice_ready_speak)
            lines.isEmpty() -> tr(Res.string.study_voice_ready_type)
            canHear -> tr(Res.string.study_voice_follow_up_speak)
            else -> tr(Res.string.study_voice_follow_up_type)
        }
        VoicePhase.LISTENING -> tr(Res.string.study_voice_listening)
        VoicePhase.THINKING -> tr(Res.string.study_voice_thinking)
        VoicePhase.ANSWERING -> if (playing) tr(Res.string.study_voice_answering_aloud) else tr(Res.string.study_voice_answering)
        VoicePhase.TIMED_OUT -> if (noAnswer) tr(Res.string.study_voice_no_answer)
            else tr(Res.string.study_voice_nothing_heard)
        VoicePhase.DROPPED -> tr(Res.string.study_voice_dropped)
        VoicePhase.PAUSED -> tr(Res.string.study_voice_paused)
        VoicePhase.DENIED -> if (microphoneDenied) tr(Res.string.study_voice_mic_denied)
            else tr(Res.string.study_voice_account_denied, transport.account)
        VoicePhase.ENDED -> tr(Res.string.study_voice_ended)
    }
}
