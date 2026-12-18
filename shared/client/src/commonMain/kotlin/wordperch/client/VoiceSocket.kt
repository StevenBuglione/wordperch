package wordperch.client

import io.ktor.client.plugins.websocket.DefaultClientWebSocketSession
import io.ktor.websocket.Frame
import io.ktor.websocket.readText
import kotlinx.coroutines.channels.ClosedReceiveChannelException
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put

/** Whether this reader may talk with the operator's ChatGPT voice now, and if not, why (#170). */
@Serializable
data class VoiceAvailability(val available: Boolean, val account: String, val reason: String? = null, val code: String? = null)

/**
 * What the server says during a live voice session (#170). Transcript pieces arrive as they are heard or said; the
 * `final` frame of a line carries the whole line. Speech is 24 kHz 16-bit mono PCM, little-endian.
 */
sealed interface VoiceFrame {
    data object Connected : VoiceFrame
    /** The server refused before the session began. */
    data class Denied(val code: String, val reason: String) : VoiceFrame
    data class Heard(val text: String, val final: Boolean) : VoiceFrame
    data class Answer(val text: String, val final: Boolean) : VoiceFrame
    class Audio(val pcm: ByteArray) : VoiceFrame
    /** The voice stopped on its own side; the reader may reconnect. */
    data class Dropped(val code: String, val reason: String) : VoiceFrame
    data class Ended(val reason: String, val seconds: Long) : VoiceFrame
}

/**
 * One live voice session. Nothing is heard unless [listen] opened a window, which closes when the sentence is heard,
 * on [cancel] or after 30 seconds. Every call is a deliberate reader action.
 */
interface VoiceSession {
    suspend fun listen()
    /** Speech for the open listening window; the server drops it otherwise. */
    suspend fun audio(pcm: ByteArray)
    suspend fun text(question: String)
    /** Stops listening and silences the answer under way. The session stays open. */
    suspend fun cancel()
    suspend fun replies(spoken: Boolean)
    suspend fun end()
    /** The next frame, or null once the session has closed. */
    suspend fun next(): VoiceFrame?
}

/** A [VoiceSession] over the server's WebSocket. */
class VoiceSocket internal constructor(private val socket: DefaultClientWebSocketSession) : VoiceSession {
    internal suspend fun open(bookId: String, href: String, offset: Int, spoken: Boolean) = command("open") {
        put("bookId", bookId); put("href", href); put("offset", offset); put("replies", if (spoken) "spoken" else "text")
    }

    override suspend fun listen() = command("listen")
    override suspend fun audio(pcm: ByteArray) = send(Frame.Binary(true, pcm))
    override suspend fun text(question: String) = command("text") { put("text", question) }
    override suspend fun cancel() = command("cancel")
    override suspend fun replies(spoken: Boolean) = command("replies") { put("mode", if (spoken) "spoken" else "text") }
    override suspend fun end() = command("end")

    override suspend fun next(): VoiceFrame? {
        while (true) {
            val frame = try { socket.incoming.receive() } catch (_: ClosedReceiveChannelException) { return null }
            when (frame) {
                is Frame.Binary -> return VoiceFrame.Audio(frame.data)
                is Frame.Text -> parse(frame.readText())?.let { return it }
                else -> Unit
            }
        }
    }

    private suspend fun command(type: String, more: kotlinx.serialization.json.JsonObjectBuilder.() -> Unit = {}) =
        send(Frame.Text(buildJsonObject { put("type", type); more() }.toString()))

    /**
     * Sends [frame], or drops it when the server has already closed the session: a refused session is denied and
     * closed at once, and [next] still hands over what the server sent. Cancelling the caller still cancels.
     */
    private suspend fun send(frame: Frame) {
        try {
            socket.send(frame)
        } catch (_: kotlinx.coroutines.channels.ClosedSendChannelException) {
        } catch (gone: kotlinx.coroutines.CancellationException) {
            if (kotlinx.coroutines.currentCoroutineContext()[kotlinx.coroutines.Job]?.isActive == false) throw gone
        }
    }

    internal companion object {
        fun parse(text: String): VoiceFrame? {
            val o = runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull() ?: return null
            fun s(name: String) = o.string(name).orEmpty()
            val final = o["final"]?.let { runCatching { it.jsonPrimitive.booleanOrNull }.getOrNull() } == true
            return when (o.string("type")) {
                "connected" -> VoiceFrame.Connected
                "denied" -> VoiceFrame.Denied(s("code"), s("reason"))
                "heard" -> VoiceFrame.Heard(s("text"), final)
                "answer" -> VoiceFrame.Answer(s("text"), final)
                "dropped" -> VoiceFrame.Dropped(s("code"), s("reason"))
                "ended" -> VoiceFrame.Ended(s("reason"), o["seconds"]?.let { runCatching { it.jsonPrimitive.longOrNull }.getOrNull() } ?: 0)
                else -> null
            }
        }

        private fun JsonObject.string(name: String) = this[name]?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
    }
}
