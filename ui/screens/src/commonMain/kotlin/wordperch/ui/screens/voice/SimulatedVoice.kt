package wordperch.ui.screens.voice

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

/**
 * What a [SimulatedVoice] does: synthetic speech and scripted answers, with no microphone, network or
 * provider. Each switch rehearses one way a live session can go wrong.
 */
data class VoiceScript(
    val account: String = "Claude · your plan", // i18n-ignore: a stand-in for the transport's own account name
    val audioDestination: String = "This device's speaker", // i18n-ignore: a stand-in for the transport's own text
    val canHear: Boolean = true,
    /** What the synthetic listener "hears" for each listening window, in turn; the last repeats. */
    val questions: List<String> = listOf("Who is Mara waiting for?", "Why the river?"), // i18n-ignore: the synthetic reader's questions
    /** The scripted answer to a question, delivered in pieces. */
    val answer: (String) -> List<String> = { listOf("Mara is waiting for Jory. ", "She left the iron key with him by the river.") }, // i18n-ignore: a scripted stand-in for an AI answer
    val denyMicrophone: Boolean = false,
    val denyAccount: Boolean = false,
    /** A listening window hears nothing, so the conversation times out. */
    val silent: Boolean = false,
    /** A question gets no answer, so the conversation times out. */
    val unanswered: Boolean = false,
    /** The connection drops after the first piece of the first answer. */
    val dropDuringAnswer: Boolean = false,
    /** Synthetic audio never finishes, to hold the answering state on screen. */
    val holdAudio: Boolean = false,
    /** A closed or cancelled session still reports audio starting, as a slow platform can. */
    val lateAudio: Boolean = false,
    val connectMillis: Long = 300,
    val stepMillis: Long = 250,
    val audioMillis: Long = 1_200,
)

/** A [VoiceTransport] for the catalog and tests. [log] records every request it received. */
class SimulatedVoice(private val scope: CoroutineScope, var script: VoiceScript = VoiceScript()) : VoiceTransport {
    override val account get() = script.account
    override val audioDestination get() = script.audioDestination
    override val canHear get() = script.canHear
    val log = mutableListOf<String>()
    /** Whether synthetic audio is playing now. It must be false whenever the reader stopped it. */
    var audible = false
        private set
    /** Whether the synthetic microphone is open now. */
    var hearing = false
        private set
    var opened = 0
        private set
    private var dropped = false

    override fun open(passage: VoicePassage, replies: VoiceReplies, events: (VoiceEvent) -> Unit): VoiceLink {
        opened++
        log.add("open ${passage.bookId}@${passage.href}#${passage.offset} $replies") // i18n-ignore: the test log
        return Link(replies, events)
    }

    private inner class Link(private var mode: VoiceReplies, private val events: (VoiceEvent) -> Unit) : VoiceLink {
        private var closed = false
        private var work: Job? = null
        private var asked = 0
        private var late = false
        /** One late report of audio per session, after the reader stopped it. */
        private fun lateOnce() {
            if (!s.lateAudio || late) return
            late = true
            scope.launch { delay(s.stepMillis); audible = true; log.add("late audio"); events(VoiceEvent.AudioStarted) } // i18n-ignore: the test log
        }
        private val s get() = script

        init {
            work = scope.launch {
                delay(s.connectMillis)
                if (closed) return@launch
                events(if (s.denyAccount) VoiceEvent.Denied(microphone = false) else VoiceEvent.Connected)
            }
        }

        override fun listen() {
            if (closed) return
            log.add("listen")
            work?.cancel()
            if (s.denyMicrophone) { scope.launch { delay(s.stepMillis); if (!closed) events(VoiceEvent.Denied(microphone = true)) }; return }
            hearing = true
            val question = s.questions[minOf(asked++, s.questions.lastIndex)]
            work = scope.launch {
                if (s.silent) return@launch
                val words = question.split(' ')
                for (i in 1..words.size) {
                    delay(s.stepMillis)
                    if (i == words.size) hearing = false
                    events(VoiceEvent.Heard(words.take(i).joinToString(" "), final = i == words.size))
                }
                answer(question)
            }
        }

        override fun send(text: String) {
            if (closed) return
            log.add("send")
            work?.cancel()
            work = scope.launch { answer(text) }
        }

        private suspend fun answer(question: String) {
            if (s.unanswered) return
            val pieces = s.answer(question)
            delay(s.stepMillis)
            if (mode == VoiceReplies.SPOKEN) { audible = true; log.add("audio"); events(VoiceEvent.AudioStarted) }
            pieces.forEachIndexed { i, piece ->
                if (i > 0) delay(s.stepMillis)
                events(VoiceEvent.Answer(piece, final = i == pieces.lastIndex))
                if (i == 0 && s.dropDuringAnswer && !dropped) {
                    dropped = true
                    audible = false
                    closed = true
                    events(VoiceEvent.Dropped)
                    return
                }
            }
            if (mode == VoiceReplies.SPOKEN) {
                if (s.holdAudio) return
                delay(s.audioMillis)
                audible = false
                events(VoiceEvent.AudioEnded)
            }
        }

        override fun cancel() {
            log.add("cancel")
            work?.cancel()
            audible = false
            hearing = false
            if (!closed) lateOnce()
        }

        override fun replies(mode: VoiceReplies) {
            log.add("replies $mode")
            this.mode = mode
            if (mode == VoiceReplies.TEXT) audible = false
        }

        override fun close() {
            if (closed) return
            log.add("close")
            closed = true
            work?.cancel()
            audible = false
            hearing = false
            lateOnce()
        }
    }
}
