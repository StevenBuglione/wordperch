package wordperch.ui.screens

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlin.test.*
import wordperch.client.VoiceAvailability
import wordperch.client.VoiceFrame
import wordperch.client.VoiceSession
import wordperch.ui.screens.voice.*

/**
 * Talk through the server (#170) with a stand-in session and audio: Talk only for a reader the server allows, the
 * microphone only inside a listening window, pieces of speech and answers shown as the conversation expects them, and
 * audio silenced by Stop, text-only replies and End.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class ServerVoiceTest {
    private val passage = VoicePassage("one", "book", "The key", null, "a.xhtml", 0, "Mara left the old iron key with Jory.")

    /** The server's side: what the device sent, and frames to say. */
    private class Server : VoiceSession {
        val sent = mutableListOf<String>()
        val audio = mutableListOf<Int>()
        val frames = Channel<VoiceFrame?>(Channel.UNLIMITED)
        val done = CompletableDeferred<Unit>()
        override suspend fun listen() { sent += "listen" }
        override suspend fun audio(pcm: ByteArray) { audio += pcm.size }
        override suspend fun text(question: String) { sent += "text $question" }
        override suspend fun cancel() { sent += "cancel" }
        override suspend fun replies(spoken: Boolean) { sent += "replies $spoken" }
        override suspend fun end() { sent += "end"; frames.trySend(null) }
        override suspend fun next(): VoiceFrame? = frames.receive()
        fun say(vararg frame: VoiceFrame) = frame.forEach { frames.trySend(it) }
    }

    private class Audio : VoiceAudio {
        var allowed = true
        var hearing: ((ByteArray) -> Unit)? = null
        val played = mutableListOf<Int>()
        var drained: (() -> Unit)? = null
        var stops = 0
        var released = false
        override suspend fun hear(chunk: (ByteArray) -> Unit): Boolean { if (allowed) hearing = chunk; return allowed }
        override fun stopHearing() { hearing = null }
        override fun play(pcm: ByteArray, drained: () -> Unit) { played += pcm.size; this.drained = drained }
        override fun stopPlaying() { stops++; drained = null }
        override fun release() { released = true }
    }

    private class Rig(val server: Server, val audio: Audio, val transport: ServerVoice, val talk: VoiceConversation, val opened: MutableList<String>)

    private fun TestScope.rig(allowed: Boolean = true): Rig {
        val server = Server()
        val audio = Audio()
        val opened = mutableListOf<String>()
        val transport = ServerVoice(
            { VoiceAvailability(allowed, "ChatGPT · your plan", if (allowed) null else "Only the operator", if (allowed) null else "codex_operator_only") },
            { at, spoken, session -> opened += "${at.bookId}@${at.href}#${at.offset} $spoken"; server.session(); server.done.complete(Unit) },
            audio, backgroundScope,
        )
        return Rig(server, audio, transport, VoiceConversation(transport, backgroundScope), opened)
    }

    private fun TestScope.settle() { advanceTimeBy(10); runCurrent() }

    private fun TestScope.ready(r: Rig) {
        r.talk.start(passage)
        settle()
        r.server.say(VoiceFrame.Connected)
        settle()
        assertEquals(VoicePhase.READY, r.talk.phase)
    }

    @Test fun onlyAReaderTheServerAllowsIsOfferedTalk() = runTest {
        val other = rig(allowed = false)
        assertFalse(other.transport.ready)
        other.transport.refresh()
        assertFalse(other.transport.ready)
        val operator = rig()
        operator.transport.refresh()
        assertTrue(operator.transport.ready)
        assertEquals("ChatGPT · your plan", operator.talk.account)
    }

    @Test fun theMicrophoneIsLiveOnlyInsideAListeningWindow() = runTest {
        val r = rig()
        ready(r)
        assertEquals(listOf("book@a.xhtml#0 true"), r.opened)
        assertNull(r.audio.hearing)

        r.talk.speak()
        settle()
        assertEquals(VoicePhase.LISTENING, r.talk.phase)
        assertEquals(listOf("listen"), r.server.sent)
        r.audio.hearing!!(ByteArray(960))
        settle()
        assertEquals(listOf(960), r.server.audio)

        // Pieces of what was heard build up; the whole sentence closes the window and the microphone.
        r.server.say(VoiceFrame.Heard("Who keeps ", false), VoiceFrame.Heard("the key?", false))
        settle()
        assertEquals("Who keeps the key?", r.talk.hearing)
        r.server.say(VoiceFrame.Heard("Who keeps the key?", true))
        settle()
        assertNull(r.audio.hearing)
        assertEquals(VoicePhase.THINKING, r.talk.phase)

        // The answer's pieces are shown once, and its final frame, which repeats it whole, adds nothing.
        r.server.say(VoiceFrame.Answer("Jory ", false), VoiceFrame.Audio(ByteArray(480)), VoiceFrame.Answer("keeps it.", false),
            VoiceFrame.Answer("Jory keeps it.", true))
        settle()
        assertEquals("Jory keeps it.", r.talk.lines.last().text)
        assertTrue(r.talk.playing)
        assertEquals(listOf(480), r.audio.played)
        r.audio.drained!!()
        settle()
        assertFalse(r.talk.playing)
        assertEquals(VoicePhase.READY, r.talk.phase)
    }

    @Test fun stopTextOnlyAndEndSilenceTheVoice() = runTest {
        val r = rig()
        ready(r)
        r.talk.type("Where is the river?")
        settle()
        assertEquals("text Where is the river?", r.server.sent.last())
        r.server.say(VoiceFrame.Audio(ByteArray(480)))
        settle()
        assertTrue(r.talk.playing)
        val drainedBefore = r.audio.drained!!
        r.talk.interrupt()
        settle()
        assertEquals("cancel", r.server.sent.last())
        assertFalse(r.talk.playing)
        // A drain from audio Stop silenced never ends a later answer.
        r.talk.type("And the lantern?")
        settle()
        r.server.say(VoiceFrame.Audio(ByteArray(480)))
        settle()
        drainedBefore()
        settle()
        assertTrue(r.talk.playing)

        r.talk.choose(VoiceReplies.TEXT)
        settle()
        assertEquals("replies false", r.server.sent.last())
        assertFalse(r.talk.playing)
        r.server.say(VoiceFrame.Audio(ByteArray(480)))
        settle()
        assertEquals(2, r.audio.played.size)

        r.talk.end()
        settle()
        assertEquals("end", r.server.sent.last())
        assertTrue(r.server.done.isCompleted)
        assertTrue(r.audio.released)
    }

    @Test fun aRefusedMicrophoneOrServerAndADropEachShowAndPlayNothing() = runTest {
        val r = rig()
        r.audio.allowed = false
        ready(r)
        r.talk.speak()
        settle()
        assertTrue(r.talk.microphoneDenied)
        assertEquals(VoicePhase.DENIED, r.talk.phase)
        assertEquals("cancel", r.server.sent.last())

        r.server.say(VoiceFrame.Dropped("codex_voice_dropped", "ChatGPT's voice stopped."))
        settle()
        assertEquals(VoicePhase.DROPPED, r.talk.phase)

        val refused = rig()
        refused.talk.start(passage)
        settle()
        refused.server.say(VoiceFrame.Denied("codex_voice_off", "Off"))
        settle()
        assertEquals(VoicePhase.DENIED, refused.talk.phase)
        assertFalse(refused.talk.microphoneDenied)
    }
}
