package wordperch.server.providers

import kotlinx.coroutines.Job
import wordperch.server.intelligence.AiTaskStore
import wordperch.server.intelligence.AiTaskProviders
import wordperch.study.AiTaskKind
import wordperch.study.AiTaskStatus
import wordperch.study.AiStepKind
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.response.respond
import io.ktor.server.routing.Route
import io.ktor.server.routing.get
import io.ktor.server.websocket.DefaultWebSocketServerSession
import io.ktor.server.websocket.webSocket
import io.ktor.websocket.CloseReason
import io.ktor.websocket.Frame
import io.ktor.websocket.close
import io.ktor.websocket.readText
import java.time.Instant
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ClosedReceiveChannelException
import kotlinx.coroutines.selects.onTimeout
import kotlinx.coroutines.selects.select
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import wordperch.intelligence.codex.CodexProblem
import wordperch.intelligence.codex.CodexRealtime
import wordperch.intelligence.codex.RealtimeEvent
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.Usage
import wordperch.server.ServerContext
import wordperch.server.http.error
import wordperch.server.http.privateResponse
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.library.ReaderFailure

/**
 * The operator's ChatGPT voice through Codex (#170): who may talk, and the session they open. Only the reader who
 * operates the server, and only while the owner has both the plan and its voice on, read on every check.
 */
internal class CodexVoice(
    val provider: CodexProvider,
    /** The operator while the owner has their voice on, else null (`ServerSettings.codexVoice`). */
    private val speaker: () -> String?,
    /** The operator while the owner has their plan on, else null (`ServerSettings.codexOperator`). */
    private val operator: () -> String?,
    /** What the voice declares (#202). Talk is offered only for a valid live conversation. */
    val declaration: ProviderDeclaration = CodexProvider.VOICE_DECLARATION,
) {
    /**
     * Whether the declaration is a live voice conversation core can offer (#202): valid, the conversation alone, and no
     * action, since this route offers none. Unknown or conflicting voice or action capabilities leave Talk unavailable.
     */
    val declared: Boolean = declaration.problems().isEmpty() &&
        declaration.tasks.map { it.task } == listOf(TaskCapability.CONVERSATION) && declaration.actions.isEmpty()

    /** Why [reader] can't talk now, as a code and the words to show; null when they can. */
    fun refusal(reader: String): Pair<String, String>? = when {
        !declared -> "codex_voice_unavailable" to UNAVAILABLE
        operator() != reader -> "codex_operator_only" to AccountRoutes.CODEX_NOT_FOR_YOU
        speaker() != reader -> "codex_voice_off" to OFF
        else -> null
    }

    companion object {
        const val OFF = "Talking with ChatGPT is off on this server. The owner can turn it on in Admin, AI and X-Ray."
        const val UNAVAILABLE = "Talking with ChatGPT isn't available on this server's version."
        const val SIGNED_OUT = "Connect ChatGPT in Settings, Your AI accounts, then try Talk again."
        /** Why a voice that can't start now is refused. */
        const val NOT_HERE = "ChatGPT's voice can't start on this server right now. Try again later."
        /** What the reader's history names a voice session. */
        const val MODEL = "ChatGPT voice"
        /** The longest one session lasts, and the longest it waits for the reader to speak or type. */
        const val MAX_SECONDS = 15 * 60L
        const val IDLE_SECONDS = 3 * 60L
        /** The longest one listening window stays open without the reader finishing a sentence. */
        const val LISTEN_SECONDS = 30L
    }
}

@Serializable
internal data class VoiceAvailability(val available: Boolean, val account: String, val reason: String? = null, val code: String? = null)

/**
 * Talk on a reader's own device (#170). `GET /api/v2/me/voice` says whether this reader may talk and why not; a
 * paired TV never may. `/api/v2/me/voice/live` is the session itself, as a WebSocket from a trusted origin:
 *
 * - The device opens with `{"type":"open","bookId","href","offset","replies":"spoken"|"text"}`. The server takes the
 *   passage from its own copy of the book, within what the reader has read, and starts Codex's voice in the sandbox.
 * - `{"type":"listen"}` opens one listening window. Only then is the reader's speech, sent as binary frames of 24 kHz
 *   16-bit mono PCM, passed on; the window closes when their words are heard in full, on `cancel`, or after
 *   [CodexVoice.LISTEN_SECONDS]. Speech outside a window is dropped here.
 * - `text`, `cancel`, `replies` and `end` do what they say. The server sends `connected`, `heard`, `answer`, the
 *   voice's speech as binary frames while replies are spoken, then `dropped` or `denied` with a reason, and `ended`.
 *
 * Nothing is recorded: audio passes through in memory. The reader's history keeps one receipt with its start and end.
 */
internal fun Route.voiceRoutes(ctx: ServerContext) {
    fun active() = ctx.setup?.active ?: throw ReaderFailure("reader_unavailable")

    get("/api/v2/me/voice") {
        val token = call.request.cookies[readerCookie]
            ?: return@get call.error(HttpStatusCode.Unauthorized, "sign_in_required")
        val reader = active().readerId(token)
        val voice = ctx.codexVoice
        val refusal = when {
            voice == null -> "codex_voice_unavailable" to CodexVoice.OFF
            else -> voice.refusal(reader) ?: if (withContext(Dispatchers.IO) { voice.provider.status(reader) } != AccountStatus.CONNECTED)
                "signed_out" to CodexVoice.SIGNED_OUT else null
        }
        call.privateResponse()
        call.respond(VoiceAvailability(refusal == null, "ChatGPT", refusal?.second, refusal?.first))
    }

    webSocket("/api/v2/me/voice/live") {
        // A page on another site could open this with the reader's cookie, as browsers don't apply CORS to it:
        // such a connection closes before anything is read or sent.
        if (call.request.headers[HttpHeaders.Origin] !in ctx.config.origins)
            return@webSocket close(CloseReason(CloseReason.Codes.VIOLATED_POLICY, "untrusted_origin"))
        val token = call.request.cookies[readerCookie]
        val library = ctx.setup?.active
        val voice = ctx.codexVoice
        if (token == null || library == null || voice == null) return@webSocket deny("sign_in_required", CodexVoice.SIGNED_OUT)
        val reader = runCatching { library.readerId(token) }.getOrNull() ?: return@webSocket deny("sign_in_required", CodexVoice.SIGNED_OUT)
        voice.refusal(reader)?.let { (code, words) -> return@webSocket deny(code, words) }
        // Once the front door runs Intelligence (#268), no voice session starts here: no receipt, task or App Server.
        if (!ctx.runsIntelligence) return@webSocket deny("codex_voice_unavailable", CodexVoice.NOT_HERE)
        VoiceSocket(this, voice, ctx.store, reader).run { book, href, offset -> library.voicePassage(token, book, href, offset) }
    }
}

private suspend fun DefaultWebSocketServerSession.deny(code: String, words: String) {
    send(Frame.Text(buildJsonObject { put("type", "denied"); put("code", code); put("reason", words) }.toString()))
    close(CloseReason(CloseReason.Codes.VIOLATED_POLICY, code))
}

/** One reader's live session, from its `open` to its end. Every audio and text frame is a deliberate reader action. */
private class VoiceSocket(
    private val socket: DefaultWebSocketServerSession,
    private val voice: CodexVoice,
    private val store: Store,
    private val reader: String,
) {
    private val events = Channel<RealtimeEvent>(512)
    private var listeningUntil = 0L
    private var muted = false
    private var spoken = true
    /** This session as an AI task (#212): Activity shows it while it runs, and its Stop ends the session. */
    private var task: AiTaskStore.Handle? = null

    suspend fun run(passage: suspend (String, String, Int) -> wordperch.server.library.VoicePassageText) {
        val open = withTimeoutOrNull(10_000) { (socket.incoming.receive() as? Frame.Text)?.let(::parse) }
        if (open?.string("type") != "open") return socket.deny("invalid_question", "Open the session with the passage first.")
        val book = open.string("bookId")?.takeIf { it.length in 1..128 } ?: return socket.deny("invalid_question", "No book")
        spoken = open.string("replies") != "text"
        val text = try {
            passage(book, open.string("href").orEmpty(), open["offset"]?.jsonPrimitive?.intOrNull ?: -1)
        } catch (refused: ReaderFailure) {
            return socket.deny(refused.reason, WORDS[refused.reason] ?: "This passage can't be talked about here.")
        }
        val receipt = LedgerReceipt(store, reader, book, "voice", CodexVoice.MODEL, "codex", "allowance", { Instant.now().epochSecond })
        try { receipt.sending() } catch (limit: ReaderFailure) { return socket.deny(limit.reason, "You've reached your AI limit for now.") }
        val started = System.nanoTime()
        val session = try {
            voice.provider.voice(reader, text.title, text.text) { events.trySend(it) }
        } catch (refused: ProviderFailure) {
            val signedOut = refused.problem == ProviderProblem.SIGNED_OUT || refused.problem == ProviderProblem.ACCOUNT
            receipt.settle(if (signedOut) TaskReceipt.Outcome.REFUSED else TaskReceipt.Outcome.UNSENT)
            return socket.deny(if (signedOut) "signed_out" else "codex_voice_unavailable",
                if (signedOut) CodexVoice.SIGNED_OUT else CodexVoice.NOT_HERE)
        }
        var ending: String? = null
        val stop = Job()
        val task = store.aiTasks.start(reader, java.util.UUID.randomUUID().toString(), AiTaskKind.TALK, "Talk",
            book = book, bookTitle = text.title,
            provider = AiTaskProviders.of(voice.declaration, AccountRoute.PREFIX + voice.provider.declaration.id, CodexVoice.MODEL,
                AiTaskProviders.account("allowance")))
        task.job = stop
        this.task = task
        task.sent(wordperch.study.AiSent(passages = 1, destination = AiTaskProviders.destination(voice.provider.declaration.recipient)))
        try {
            socket.send(Frame.Text("""{"type":"connected"}"""))
            task.step(AiStepKind.LISTENING, "Listening")
            var idleUntil = now() + CodexVoice.IDLE_SECONDS
            val endAt = now() + CodexVoice.MAX_SECONDS
            while (ending == null) {
                val wait = minOf(idleUntil, endAt, if (listeningUntil > 0) listeningUntil else Long.MAX_VALUE) - now()
                select {
                    socket.incoming.onReceiveCatching { result ->
                        val frame = result.getOrNull()
                        if (frame == null) { ending = "closed"; return@onReceiveCatching }
                        if (frame is Frame.Binary) {
                            if (listeningUntil > 0) runCatching { withContext(Dispatchers.IO) { session.audio(frame.data) } }
                            return@onReceiveCatching
                        }
                        val message = (frame as? Frame.Text)?.let(::parse) ?: return@onReceiveCatching
                        when (message.string("type")) {
                            "listen" -> { listeningUntil = now() + CodexVoice.LISTEN_SECONDS; muted = false; idleUntil = now() + CodexVoice.IDLE_SECONDS }
                            "text" -> message.string("text")?.trim()?.takeIf { it.isNotEmpty() }?.let { q ->
                                muted = false; listeningUntil = 0; idleUntil = now() + CodexVoice.IDLE_SECONDS
                                withContext(Dispatchers.IO) { session.text(q.take(CodexRealtime.MAX_TEXT)) }
                            }
                            "cancel" -> { listeningUntil = 0; muted = true }
                            "replies" -> spoken = message.string("mode") != "text"
                            "end" -> ending = "ended"
                        }
                    }
                    events.onReceive { event -> ending = forward(event) }
                    stop.onJoin { ending = "stopped" }
                    onTimeout(maxOf(1, wait) * 1000) {
                        when {
                            now() >= endAt -> ending = "time_limit"
                            now() >= idleUntil -> ending = "idle"
                            listeningUntil in 1..now() -> { listeningUntil = 0; send("""{"type":"heard","text":"","final":true}""") }
                        }
                    }
                }
            }
        } catch (_: ClosedReceiveChannelException) {
            ending = "closed"
        } finally {
            session.close()
            receipt.settle(TaskReceipt.Outcome.Finished(Usage()))
            when (ending) {
                "stopped" -> task.end(AiTaskStatus.STOPPED)
                "dropped" -> task.end(AiTaskStatus.FAILED, "codex_voice_dropped")
                else -> task.end(AiTaskStatus.DONE)
            }
            val seconds = (System.nanoTime() - started) / 1_000_000_000
            runCatching {
                socket.send(Frame.Text(buildJsonObject { put("type", "ended"); put("reason", ending ?: "ended"); put("seconds", seconds) }.toString()))
                socket.close(CloseReason(CloseReason.Codes.NORMAL, "ended"))
            }
        }
    }

    /** Passes one event on as the reader's choices allow; returns why the session ends, or null to go on. */
    private suspend fun forward(event: RealtimeEvent): String? {
        when (event) {
            is RealtimeEvent.Heard -> {
                task?.step(AiStepKind.LISTENING, "Listening")
                if (event.final) listeningUntil = 0
                send(buildJsonObject { put("type", "heard"); put("text", event.text); put("final", event.final) }.toString())
            }
            is RealtimeEvent.Answer -> if (!muted) {
                task?.step(AiStepKind.SPEAKING, "Answering")
                send(buildJsonObject { put("type", "answer"); put("text", event.text); put("final", event.final) }.toString())
            }
            is RealtimeEvent.Audio -> if (spoken && !muted) socket.send(Frame.Binary(true, event.pcm))
            is RealtimeEvent.Failed -> {
                val signedOut = event.problem == CodexProblem.SIGNED_OUT
                send(buildJsonObject {
                    put("type", "dropped"); put("code", if (signedOut) "signed_out" else "codex_voice_dropped")
                    put("reason", if (signedOut) CodexVoice.SIGNED_OUT else "ChatGPT's voice stopped. Tap Reconnect to try again.")
                }.toString())
                return "dropped"
            }
            is RealtimeEvent.Closed -> {
                send("""{"type":"dropped","code":"codex_voice_dropped","reason":"ChatGPT's voice stopped. Tap Reconnect to try again."}""")
                return "dropped"
            }
            RealtimeEvent.Started -> Unit
        }
        return null
    }

    private suspend fun send(text: String) = socket.send(Frame.Text(text))
    private fun now() = System.nanoTime() / 1_000_000_000

    companion object {
        private fun parse(frame: Frame.Text): JsonObject? = runCatching { Json.parseToJsonElement(frame.readText()).jsonObject }.getOrNull()
        private fun JsonObject.string(name: String) = this[name]?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
        private val WORDS = mapOf(
            "book_private" to "You keep this book private from AI. Change that in the book's AI settings to talk about it.",
            "passage_out_of_reach" to "Talk covers only what you've read so far. Go to the passage and try again.",
            "book_not_prepared" to "This book isn't ready yet. Open it once, then try Talk again.",
        )
    }
}
