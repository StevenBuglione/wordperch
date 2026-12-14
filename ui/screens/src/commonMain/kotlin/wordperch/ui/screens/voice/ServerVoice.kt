package wordperch.ui.screens.voice

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import wordperch.client.VoiceAvailability
import wordperch.client.VoiceFrame
import wordperch.client.VoiceSession
import wordperch.client.WordPerchClient
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.study_voice_device_speaker

/**
 * The device's microphone and speaker for a live voice (#170): 24 kHz 16-bit mono PCM, little-endian. Nothing is
 * heard before [hear] and nothing after [stopHearing]; no audio is ever written anywhere.
 */
interface VoiceAudio {
    /** Starts hearing; each chunk goes to [chunk] until [stopHearing]. False when the microphone was refused. */
    suspend fun hear(chunk: (ByteArray) -> Unit): Boolean
    fun stopHearing()
    /** Queues speech; [drained] runs once everything queued so far has played. */
    fun play(pcm: ByteArray, drained: () -> Unit)
    /** Stops speech now and forgets what was queued. */
    fun stopPlaying()
    /** Lets go of the microphone and speaker. */
    fun release()
}

/**
 * Talk through the server the reader signed in to: the operator's ChatGPT voice through Codex (#170). It is ready
 * only while the server says this reader may use it, so other readers never see Talk. Speech is passed on only
 * while a listening window the reader opened is open.
 */
class ServerVoice(
    private val availability: suspend () -> VoiceAvailability?,
    /** Runs one session about the passage, with spoken answers or not, until the block returns. */
    private val talk: suspend (VoicePassage, Boolean, suspend VoiceSession.() -> Unit) -> Unit,
    private val audio: VoiceAudio,
    private val scope: CoroutineScope,
) : VoiceTransport {
    /** Talk through the server [client] names, as it is when each session starts. */
    constructor(client: () -> WordPerchClient?, audio: VoiceAudio, scope: CoroutineScope) : this(
        { client()?.voiceAvailability() },
        { at, spoken, session -> (client() ?: error("Not signed in")).talk(at.bookId, at.href, at.offset, spoken, session) },
        audio, scope,
    )

    override var account by mutableStateOf("ChatGPT")
        private set
    override val audioDestination get() = tr(Res.string.study_voice_device_speaker)
    override val canHear = true
    override var ready by mutableStateOf(false)
        private set

    override suspend fun refresh() {
        val answer = runCatching { availability() }.getOrNull()
        answer?.let { account = it.account }
        ready = answer?.available == true
    }

    override fun open(passage: VoicePassage, replies: VoiceReplies, events: (VoiceEvent) -> Unit): VoiceLink {
        val commands = Channel<suspend VoiceSession.() -> Unit>(Channel.UNLIMITED)
        val link = Link(commands, events, replies)
        link.job = scope.launch {
            var connected = false
            try {
                talk(passage, replies == VoiceReplies.SPOKEN) {
                    coroutineScope {
                        // One coroutine reads what the server says; this one sends what the reader does.
                        val reading = launch {
                            while (true) {
                                val frame = next() ?: break
                                if (frame is VoiceFrame.Connected) connected = true
                                if (!link.receive(frame)) break
                            }
                            commands.close()
                        }
                        for (command in commands) {
                            if (link.closed) break
                            command()
                        }
                        if (link.closed) runCatching { end() }
                        reading.cancel()
                    }
                }
            } catch (e: kotlinx.coroutines.CancellationException) {
                throw e
            } catch (_: Throwable) {
                // The connection failed: the conversation shows it and nothing plays.
            }
            link.stopAudio()
            if (!link.closed) events(if (connected) VoiceEvent.Dropped else VoiceEvent.Denied(microphone = false))
        }
        return link
    }

    private inner class Link(
        private val commands: Channel<suspend VoiceSession.() -> Unit>,
        private val events: (VoiceEvent) -> Unit,
        private var replies: VoiceReplies,
    ) : VoiceLink {
        var job: Job? = null
        var closed = false
        private var hearing: Job? = null
        private val heard = StringBuilder()
        private var answered = false
        private var playing = false
        /** Bumped by every cancel, so a drain from silenced audio never ends a later answer. */
        private var take = 0

        override fun listen() {
            if (closed) return
            stopHearing()
            heard.clear()
            commands.trySend { listen() }
            hearing = scope.launch {
                val allowed = audio.hear { pcm -> commands.trySend { audio(pcm) } }
                if (!allowed) { commands.trySend { cancel() }; events(VoiceEvent.Denied(microphone = true)) }
            }
        }

        override fun send(text: String) {
            if (closed) return
            commands.trySend { text(text) }
        }

        override fun cancel() {
            stopHearing()
            stopAudio()
            commands.trySend { cancel() }
        }

        override fun replies(mode: VoiceReplies) {
            if (mode == replies) return
            replies = mode
            if (mode == VoiceReplies.TEXT) stopAudio()
            commands.trySend { replies(mode == VoiceReplies.SPOKEN) }
        }

        override fun close() {
            if (closed) return
            closed = true
            stopHearing()
            stopAudio()
            audio.release()
            // Wakes the session so it says end and lets go.
            commands.trySend { }
        }

        fun stopAudio() {
            take++
            audio.stopPlaying()
            if (playing) { playing = false; events(VoiceEvent.AudioEnded) }
        }

        private fun stopHearing() {
            hearing?.cancel()
            hearing = null
            audio.stopHearing()
        }

        /** Passes one frame on as the conversation expects it; false once the session is over. */
        fun receive(frame: VoiceFrame): Boolean {
            if (closed) return false
            when (frame) {
                VoiceFrame.Connected -> events(VoiceEvent.Connected)
                is VoiceFrame.Denied -> { events(VoiceEvent.Denied(microphone = false)); closed = true; return false }
                is VoiceFrame.Heard -> if (frame.final) {
                    stopHearing()
                    heard.clear()
                    answered = false
                    events(VoiceEvent.Heard(frame.text, true))
                } else {
                    heard.append(frame.text)
                    events(VoiceEvent.Heard(heard.toString(), false))
                }
                is VoiceFrame.Answer -> if (frame.final) {
                    // The final frame repeats the whole answer; the conversation already has the pieces.
                    events(VoiceEvent.Answer(if (answered) "" else frame.text, true))
                    answered = false
                } else {
                    answered = true
                    events(VoiceEvent.Answer(frame.text, false))
                }
                is VoiceFrame.Audio -> if (replies == VoiceReplies.SPOKEN) {
                    if (!playing) { playing = true; events(VoiceEvent.AudioStarted) }
                    val mine = take
                    audio.play(frame.pcm) {
                        // The speaker may report from its own thread: the conversation's state changes on the app's.
                        scope.launch { if (mine == take && playing) { playing = false; events(VoiceEvent.AudioEnded) } }
                    }
                }
                is VoiceFrame.Dropped, is VoiceFrame.Ended -> return false
            }
            return true
        }
    }
}
