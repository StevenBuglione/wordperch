package wordperch.plugin.testing.provider

import wordperch.plugin.api.ActionCapability
import wordperch.plugin.api.ExperimentalModalities
import wordperch.plugin.api.ProposedAction
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.RealtimeVoiceProvider
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.Usage
import wordperch.plugin.api.VoiceAudio
import wordperch.plugin.api.VoiceEvent
import wordperch.plugin.api.VoiceRequest
import wordperch.plugin.api.VoiceSession

/**
 * The synthetic speech the voice stand-ins hear (#202): one 16-bit sample per character, then [PAUSE] silent samples
 * when the reader finishes, as a voice detector would hear a pause. It makes no sound and carries only the test's words.
 */
object SyntheticSpeech {
    /** A tenth of a second of silence, at [VoiceAudio.SAMPLE_RATE]. */
    @OptIn(ExperimentalModalities::class)
    const val PAUSE = VoiceAudio.SAMPLE_RATE / 10

    fun of(words: String, finished: Boolean = true): ByteArray {
        val samples = words.map { it.code.coerceIn(1, Short.MAX_VALUE.toInt()) } + if (finished) List(PAUSE) { 0 } else emptyList()
        return ByteArray(samples.size * 2).also { bytes ->
            samples.forEachIndexed { index, sample ->
                bytes[2 * index] = (sample and 0xff).toByte()
                bytes[2 * index + 1] = (sample shr 8).toByte()
            }
        }
    }
}

/**
 * A stand-in live voice for the conversation (#170, #202). It hears [SyntheticSpeech], reports each word as a piece of
 * the reader's turn and the whole line when they pause, then answers from the passage's first sentence, in pieces and
 * whole, with silent audio. Declared with [actions], it proposes one when a finished turn asks for it and core offered
 * it: "bookmark" without "don't", "do not" or "never". Copy its shape for a real voice and run [RealtimeVoiceContract]
 * against it, and [ActionContract] once it declares actions.
 */
@ExperimentalModalities
open class StandInRealtimeVoice(actions: List<String> = emptyList()) : StandInModality(), RealtimeVoiceProvider {
    override val declaration = declaration(
        if (actions.isEmpty()) "standin-voice" else "standin-voice-actions",
        if (actions.isEmpty()) "Stand-in voice chat" else "Stand-in voice with actions",
        TaskCapability.CONVERSATION, actions,
    )
    private val live = java.util.concurrent.atomic.AtomicInteger()
    /** Conversations open now at the stand-in. */
    val open get() = live.get()

    override suspend fun open(request: VoiceRequest, events: (VoiceEvent) -> Unit): VoiceSession {
        if (request.language != "en") throw ProviderFailure(ProviderProblem.UNSUPPORTED, "language")
        if (request.model != null && request.model != MODEL) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "another model")
        val declared = declaration.actions.map(ActionCapability::action)
        if (request.actions.any { it !in declared }) throw ProviderFailure(ProviderProblem.UNSUPPORTED, "an action it doesn't declare")
        // A minute is the ceiling a session is priced at; the stand-in charges it when it opens.
        val usage = send(MINUTE, request.maxCost)
        live.incrementAndGet()
        return Session(request, usage, events)
    }

    /** One conversation. The contract never calls it from two places at once, so it keeps no lock. */
    private inner class Session(private val request: VoiceRequest, private val usage: Usage, private val events: (VoiceEvent) -> Unit) : VoiceSession {
        private val words = StringBuilder()
        private var quiet = 0
        private var turns = 0
        private var ended = false

        override suspend fun audio(pcm: ByteArray) {
            if (ended) return
            for (index in 0 until pcm.size / 2) {
                val sample = (pcm[2 * index].toInt() and 0xff) or (pcm[2 * index + 1].toInt() shl 8)
                if (sample == 0) {
                    if (++quiet >= SyntheticSpeech.PAUSE && words.isNotEmpty()) finish()
                    continue
                }
                quiet = 0
                words.append(sample.toChar())
                if (sample.toChar() == ' ') events(VoiceEvent.Heard(words.toString(), false, turn()))
            }
        }

        override suspend fun text(words: String) {
            if (ended || words.isBlank()) return
            this.words.clear()
            this.words.append(words)
            finish()
        }

        private fun turn() = "turn-${turns + 1}"

        private fun finish() {
            val line = words.toString().trim()
            val turn = turn()
            turns++
            words.clear()
            quiet = 0
            events(VoiceEvent.Heard(line, true, turn))
            val asked = request.actions.firstOrNull { action -> asks(line, action) }
            if (asked != null) events(VoiceEvent.Proposed(ProposedAction(asked, turn)))
            val answer = if (asked != null) "Done." else "In the passage: " + request.passage.substringBefore('.').trim() + "."
            answer.split(' ').runningReduce { a, b -> "$a $b" }.dropLast(1).forEach { events(VoiceEvent.Answer(it, false)) }
            events(VoiceEvent.Audio(ByteArray(960)))
            events(VoiceEvent.Answer(answer, true))
        }

        override suspend fun end(): Usage {
            if (!ended) {
                ended = true
                live.decrementAndGet()
                events(VoiceEvent.Ended())
            }
            return usage
        }
    }

    companion object {
        const val MINUTE = 60

        /** Whether [line] asks for [action]: it names it and doesn't refuse it. */
        fun asks(line: String, action: String): Boolean {
            val said = line.lowercase()
            return action in said && listOf("don't", "do not", "never", "not ").none { it in said }
        }
    }
}

/** The stand-in live voice that declares the bookmark action, for [ActionContract] (#202). */
@ExperimentalModalities
class StandInVoiceActions : StandInRealtimeVoice(listOf(ActionCapability.BOOKMARK))
