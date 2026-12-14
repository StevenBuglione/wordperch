package wordperch.intelligence.codex

import java.io.InputStream
import java.io.OutputStream
import java.util.Base64
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

/** What a live voice session reports. Audio is 24 kHz 16-bit mono PCM, as App Server's realtime API carries it. */
sealed interface RealtimeEvent {
    /** The session is live and listening for appended audio. */
    data object Started : RealtimeEvent
    /** What the reader said, as the realtime model transcribed it. */
    data class Heard(val text: String, val final: Boolean) : RealtimeEvent
    /** What the voice is saying. */
    data class Answer(val text: String, val final: Boolean) : RealtimeEvent
    class Audio(val pcm: ByteArray) : RealtimeEvent {
        override fun toString() = "Audio(${pcm.size} bytes)"
    }
    /** The session ended: by [CodexRealtime.stop], by OpenAI, or because App Server exited. */
    data class Closed(val reason: String?) : RealtimeEvent
    data class Failed(val problem: CodexProblem, val detail: String) : RealtimeEvent
}

/**
 * Codex App Server's experimental realtime voice, over its JSON-RPC standard input and output (Codex 0.177.4,
 * `codex-rs/app-server-protocol` v2 `realtime.rs`). App Server keeps the connection to OpenAI itself
 * (`transport: websocket`), inside the sandbox, so the device never talks to OpenAI and no WebRTC is involved.
 *
 * The thread is ephemeral and read-only, with no tools, no startup context and no model fallback. Handoffs are left to
 * this client, which never makes one, so the voice never starts a Codex turn. The only context is the passage.
 */
class CodexRealtime(
    private val stdout: InputStream,
    private val stdin: OutputStream,
    private val events: (RealtimeEvent) -> Unit,
    private val replySeconds: Long = 30,
) {
    private val ids = AtomicLong()
    private val pending = ConcurrentHashMap<Long, CompletableFuture<JsonElement>>()
    private val started = CompletableFuture<Unit>()
    private val closed = AtomicBoolean()
    @Volatile private var threadId: String? = null

    init {
        thread(isDaemon = true, name = "codex-realtime") { read() }
    }

    /**
     * Signs nothing in: the sign-in is already in the volume. Checks it is a ChatGPT account, starts the thread and the
     * realtime session for [passage] from [title], and returns once OpenAI accepted it. Throws [CodexFailure].
     */
    fun open(title: String, passage: String) {
        call("initialize", buildJsonObject {
            putJsonObject("clientInfo") { put("name", "wordperch"); put("title", "WordPerch"); put("version", "2") }
            putJsonObject("capabilities") { put("experimentalApi", true) }
        })
        send(buildJsonObject { put("method", "initialized") })
        val account = (call("account/read", buildJsonObject { put("refreshToken", false) }) as? JsonObject)?.get("account")
        when ((account as? JsonObject)?.get("type")?.jsonPrimitive?.contentOrNull) {
            null -> throw CodexFailure(CodexProblem.SIGNED_OUT, "Codex has no sign-in")
            "chatgpt" -> Unit
            else -> throw CodexFailure(CodexProblem.ACCOUNT, "Not a ChatGPT sign-in")
        }
        val thread = call("thread/start", buildJsonObject {
            put("ephemeral", true); put("cwd", "/work"); put("approvalPolicy", "never"); put("sandbox", "read-only")
            put("allowProviderModelFallback", false); putJsonArray("dynamicTools") {}; put("useSearchMcp", false)
            put("baseInstructions", "No tools. No file access. Talk only about the passage the reader chose.")
        })
        val id = ((thread as? JsonObject)?.get("thread") as? JsonObject)?.get("id")?.jsonPrimitive?.contentOrNull
            ?.takeIf { it.length in 1..128 } ?: throw CodexFailure(CodexProblem.FAILED, "App Server returned no thread")
        threadId = id
        call(PREFIX + "start", buildJsonObject {
            put("threadId", id); put("version", "v3"); put("outputModality", "audio")
            put("includeStartupContext", false); put("clientManagedHandoffs", true); put("delegationAckFiller", false)
            put("flushTranscriptTailOnSessionEnd", false); put("backendReasoningStatus", false)
            put("prompt", PROMPT)
            putJsonArray("initialItems") {
                addJsonObject { put("role", "developer"); put("text", "The reader is reading $title. The passage on their screen:\n\n$passage") }
            }
            putJsonObject("transport") { put("type", "websocket") }
        })
        try { started.get(replySeconds, TimeUnit.SECONDS) } catch (_: TimeoutException) {
            throw CodexFailure(CodexProblem.TIMEOUT, "The voice did not start")
        } catch (failed: ExecutionException) {
            throw failed.cause as? CodexFailure ?: CodexFailure(CodexProblem.FAILED, "The voice did not start")
        }
    }

    /** Appends the reader's speech: 24 kHz 16-bit mono PCM, at most [MAX_CHUNK] bytes a call. */
    fun audio(pcm: ByteArray) {
        require(pcm.size in 2..MAX_CHUNK && pcm.size % 2 == 0) { "audio chunk" }
        val id = threadId ?: return
        notifyCall(PREFIX + "appendAudio", buildJsonObject {
            put("threadId", id)
            putJsonObject("audio") {
                put("data", Base64.getEncoder().encodeToString(pcm)); put("sampleRate", RATE); put("numChannels", 1)
                put("samplesPerChannel", pcm.size / 2); put("itemId", null as String?)
            }
        })
    }

    /** A typed question, as the reader's own turn. */
    fun text(question: String) {
        val id = threadId ?: return
        notifyCall(PREFIX + "appendText", buildJsonObject { put("threadId", id); put("text", question.take(MAX_TEXT)); put("role", "user") })
    }

    /** Ends the realtime session. App Server stays up until its input closes. */
    fun stop() {
        val id = threadId ?: return
        if (closed.get()) return
        runCatching { call(PREFIX + "stop", buildJsonObject { put("threadId", id) }) }
    }

    private fun call(method: String, params: JsonObject): JsonElement? {
        val id = ids.incrementAndGet()
        val reply = CompletableFuture<JsonElement>().also { pending[id] = it }
        send(buildJsonObject { put("id", id); put("method", method); put("params", params) })
        val result = try { reply.get(replySeconds, TimeUnit.SECONDS) } catch (_: TimeoutException) {
            throw CodexFailure(CodexProblem.TIMEOUT, "App Server did not answer $method")
        } catch (failed: ExecutionException) {
            throw failed.cause as? CodexFailure ?: CodexFailure(CodexProblem.FAILED, "App Server refused $method")
        } finally { pending.remove(id) }
        return result as? JsonObject
    }

    /** A request whose reply only matters if it is an error, which ends the session. */
    private fun notifyCall(method: String, params: JsonObject) {
        val id = ids.incrementAndGet()
        pending[id] = CompletableFuture<JsonElement>().also { reply ->
            reply.whenComplete { _, error -> pending.remove(id); if (error != null) fail(classify(error.message ?: method)) }
        }
        send(buildJsonObject { put("id", id); put("method", method); put("params", params) })
    }

    private fun send(packet: JsonObject) = synchronized(stdin) {
        if (closed.get()) return@synchronized
        try {
            stdin.write((packet.toString() + "\n").encodeToByteArray()); stdin.flush()
        } catch (_: Exception) { fail(CodexFailure(CodexProblem.FAILED, "App Server stopped")) }
    }

    private fun read() {
        try {
            stdout.bufferedReader().useLines { lines ->
                for (line in lines) {
                    if (line.length > MAX_LINE) throw CodexFailure(CodexProblem.FAILED, "App Server sent an oversized message")
                    val packet = runCatching { Json.parseToJsonElement(line).jsonObject }.getOrNull() ?: continue
                    receive(packet)
                }
            }
            end(RealtimeEvent.Closed("App Server exited"))
        } catch (failure: CodexFailure) {
            fail(failure)
        } catch (_: Exception) {
            end(RealtimeEvent.Closed("App Server exited"))
        }
    }

    private fun receive(packet: JsonObject) {
        val id = (packet["id"] as? JsonPrimitive)?.contentOrNull?.toLongOrNull()
        val method = (packet["method"] as? JsonPrimitive)?.contentOrNull
        if (id != null && method == null) {
            val reply = pending[id] ?: return
            val error = packet["error"] as? JsonObject
            if (error != null) reply.completeExceptionally(classify((error["message"] as? JsonPrimitive)?.contentOrNull ?: "refused"))
            else reply.complete(packet["result"] ?: JsonObject(emptyMap()))
            return
        }
        if (method == null || id != null) return  // App Server asks nothing of a client that offers no tools.
        val params = packet["params"] as? JsonObject ?: return
        val thread = (params["threadId"] as? JsonPrimitive)?.contentOrNull
        if (thread != null && thread != threadId) return
        when (method) {
            PREFIX + "started" -> { started.complete(Unit); events(RealtimeEvent.Started) }
            PREFIX + "transcript/delta", PREFIX + "transcript/done" -> {
                val done = method.endsWith("done")
                val text = (params[if (done) "text" else "delta"] as? JsonPrimitive)?.contentOrNull ?: return
                when ((params["role"] as? JsonPrimitive)?.contentOrNull) {
                    "user" -> events(RealtimeEvent.Heard(text, done))
                    "assistant" -> events(RealtimeEvent.Answer(text, done))
                }
            }
            PREFIX + "outputAudio/delta" -> {
                val audio = params["audio"] as? JsonObject ?: return
                if ((audio["sampleRate"] as? JsonPrimitive)?.intOrNull != RATE || (audio["numChannels"] as? JsonPrimitive)?.intOrNull != 1) return
                val pcm = runCatching { Base64.getDecoder().decode((audio["data"] as JsonPrimitive).content) }.getOrNull() ?: return
                if (pcm.isNotEmpty() && pcm.size <= MAX_LINE) events(RealtimeEvent.Audio(pcm))
            }
            PREFIX + "error" -> fail(classify((params["message"] as? JsonPrimitive)?.contentOrNull ?: "error"))
            PREFIX + "closed" -> end(RealtimeEvent.Closed((params["reason"] as? JsonPrimitive)?.contentOrNull))
        }
    }

    private fun fail(failure: CodexFailure) {
        started.completeExceptionally(failure)
        end(RealtimeEvent.Failed(failure.problem, failure.detail))
    }

    private fun end(event: RealtimeEvent) {
        if (!closed.compareAndSet(false, true)) return
        started.completeExceptionally(CodexFailure(CodexProblem.FAILED, "The voice ended"))
        pending.values.forEach { it.completeExceptionally(CodexFailure(CodexProblem.FAILED, "The voice ended")) }
        events(event)
    }

    private fun classify(message: String): CodexFailure = CodexStream.classify(message)

    companion object {
        const val PREFIX = "thread/realtime/"
        const val RATE = 24_000
        /** Half a second of speech. */
        const val MAX_CHUNK = RATE
        const val MAX_TEXT = 2_000
        private const val MAX_LINE = 1 shl 20

        /** The voice's role. The passage arrives separately, as the session's only context. */
        const val PROMPT = "You are WordPerch's reading companion, talking with the reader about the passage they chose. " +
            "Answer from that passage only, briefly and in the reader's language. If the passage doesn't say, say so. " +
            "Never take actions, hand off, or claim to have done anything. No greeting or follow-up question unless asked."
    }
}

/** The arguments that start App Server in Codex's sandbox: standard input and output only, sign-in from the volume. */
object CodexRealtimeProcess {
    val arguments: List<String> = listOf(
        "-c", "cli_auth_credentials_store=\"file\"", "-c", "web_search=\"disabled\"", "-c", "features.shell_tool=false",
        "app-server", "--listen", "stdio://",
    )
}
