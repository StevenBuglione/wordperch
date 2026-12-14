package wordperch.server

import java.io.InputStream
import java.io.OutputStream
import java.net.URI
import java.net.http.HttpClient
import java.net.http.HttpRequest
import java.net.http.HttpResponse
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.intelligence.opencode.OpenCodeContainers
import wordperch.intelligence.opencode.OpenCodeImage
import wordperch.intelligence.opencode.OpenCodeRelay
import wordperch.intelligence.opencode.OpenCodeTools
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineApi
import wordperch.intelligence.sandbox.EngineFacts
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.FakeEngine
import wordperch.intelligence.sandbox.RuntimeStatus

/**
 * A stand-in OpenCode and key relay inside the stand-in engine (#157), so every task still goes through the sandbox's
 * gate, the relay's start line, its address, and ACP on standard input and output. The stand-in relay forwards
 * completions to [router], the stand-in OpenRouter, with the key it read on standard input and the server's pinned
 * fields, and logs what it saw as the real relay does. Nothing reaches OpenRouter, and no key is real.
 */
internal class OpenCodeStandIn(private val router: StandInRouter) : AutoCloseable {
    /** What the stand-in OpenCode does with the next prompt. */
    enum class Agent {
        ANSWER, TOOL, PERMISSION, OTHER_MODEL, SWITCH, TWO, NONE, STALL, WRONG_MODEL_REQUEST,
        /** Allowlist tasks (#157): read a passage with WordPerch's tools, propose a note, call a tool outside the list, or update a call never announced. */
        PASSAGE_TOOL, PROPOSE, SHELL, UNANNOUNCED,
        /** A chat turn (#215): call one of WordPerch's turn tools on the server, through the turn's bridge. */
        TURN_TOOL,
    }

    val engine = FakeEngine(EngineKind.PODMAN)
    private val image = "sha256:" + "c".repeat(64)
    private val relayImage = "sha256:" + "d".repeat(64)
    val toolsImage = "sha256:" + "e".repeat(64)
    /** WordPerch's tools for each running task, by the path only that task knows. */
    private val tools = ConcurrentHashMap<String, Tools>()
    /** What each task's tools read on standard input: its path, and the reader's book. */
    val bundles = CopyOnWriteArrayList<JsonObject>()
    private val running = ConcurrentHashMap<String, StandIn>()
    private val http = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).build()

    @Volatile var agent = Agent.ANSWER
    /** The key record each relay read on its standard input. */
    val keys = CopyOnWriteArrayList<String>()
    /** OpenCode's environment, for each run. */
    val environments = CopyOnWriteArrayList<Map<String, String>>()
    /** The server's `/mcp` for chat turns, as the turn's bridge reaches it: `Authorization` and body in, status and body out. */
    @Volatile var turnServer: ((String, String) -> Pair<Int, String>)? = null
    /** Each chat turn's bridge (#215) started in this engine. A turn's OpenCode reaches the server through the latest. */
    private val bridges = CopyOnWriteArrayList<Bridge>()
    /** A call through the latest bridge, as a harness on the internal network makes it. */
    fun bridgeCall(authorization: String, body: String) = bridges.last().call(authorization, body)
    /** What the client answered to each permission request. */
    val answers = CopyOnWriteArrayList<JsonObject>()
    /** Each prompt OpenCode was sent. */
    val prompts = CopyOnWriteArrayList<String>()
    @Volatile private var relay: Relay? = null

    init {
        engine.images["opencode-image"] = image
        engine.images["relay-image"] = relayImage
        engine.images["tools-image"] = toolsImage
        engine.imageLabels[image] = mapOf(RuntimeStatus.PROGRAM_LABEL to "opencode", RuntimeStatus.VERSION_LABEL to "2.5.1")
        engine.onAttach = { id, spec -> FakeEngine.processStream(launch(spec).also { running[id] = it }) }
        engine.onWait = { id -> running[id]?.let { if (it.waitFor(30, TimeUnit.SECONDS)) it.exitValue() else 137 } ?: engine.exitCode }
        engine.onKill = { id -> running.remove(id)?.destroy() }
    }

    val runtime = AgentRuntime(EngineStatus.Ready(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", true), EngineApi(engine), null), ByteArray(32) { 7 })
    val containers = OpenCodeContainers(runtime, image, relayImage, { "http://10.89.0.3:3128" }, toolsImage = toolsImage)

    /** Every container created for an agent run: relays and OpenCode alike. */
    val created: List<JsonObject> get() = engine.created.toList()
    val alive: Int get() = running.values.count { it.isAlive }

    private fun launch(spec: JsonObject): StandIn {
        val command = (spec["Entrypoint"]?.jsonArray.orEmpty() + spec["Cmd"]!!.jsonArray).map { it.jsonPrimitive.content }
        val env = spec["Env"]!!.jsonArray.map { it.jsonPrimitive.content }.associate { it.substringBefore('=') to it.substringAfter('=') }
        return when (command.first()) {
            OpenCodeRelay.BINARY -> Relay(command).also { relay = it }
            OpenCodeTools.BINARY -> if (command.getOrNull(1) == "-bridge") Bridge().also { bridges += it } else Tools()
            OpenCodeImage.BINARY -> {
                environments += env
                OpenCode(env)
            }
            else -> error("unexpected container ${command.first()}")
        }
    }

    override fun close() {
        running.values.forEach { it.destroy() }
    }

    /** A process whose standard streams are in-memory channels. */
    private abstract class StandIn : Process() {
        val stdin = Channel()
        val stdout = Channel()
        private val exit = CompletableFuture<Int>()
        override fun getOutputStream(): OutputStream = stdin.output
        override fun getInputStream(): InputStream = stdout.input
        override fun getErrorStream(): InputStream = InputStream.nullInputStream()
        override fun waitFor(): Int = exit.get()
        override fun waitFor(timeout: Long, unit: TimeUnit) = runCatching { exit.get(timeout, unit) }.isSuccess
        override fun exitValue(): Int = exit.getNow(null) ?: throw IllegalThreadStateException()
        override fun isAlive() = !exit.isDone
        override fun destroy() { end(143) }
        fun end(code: Int) {
            if (exit.complete(code)) { stdout.close(); stdin.close() }
        }
        fun line(json: JsonObject) = stdout.output.write((json.toString() + "\n").encodeToByteArray())
    }

    /** The relay: reads the key record, says it started, then forwards what OpenCode sends until it is stopped. */
    private inner class Relay(command: List<String>) : StandIn() {
        val model = command[command.indexOf("-model") + 1]
        val pinned = Json.parseToJsonElement(command[command.indexOf("-body") + 1]).jsonObject
        @Volatile var key: String? = null

        init {
            thread(isDaemon = true) {
                val record = stdin.input.readAllBytes().decodeToString()
                keys += record
                key = Json.parseToJsonElement(record).jsonObject["bearer"]!!.jsonPrimitive.content
                line(buildJsonObject { put("event", "start"); put("model", model); put("pinned", true); put("proxied", true) })
            }
        }

        /** One completion as OpenCode sends it; returns the answer's text, or null when the relay refused it. */
        fun complete(body: JsonObject): String? {
            val entry = linkedMapOf<String, kotlinx.serialization.json.JsonElement>("method" to JsonPrimitive("POST"),
                "path" to JsonPrimitive("/api/v1/chat/completions"))
            if (body["model"]?.jsonPrimitive?.content != model) {
                line(JsonObject(entry + mapOf("decision" to JsonPrimitive("deny"), "reason" to JsonPrimitive("model"))))
                return null
            }
            val sent = JsonObject(body + pinned)
            val reply = http.send(HttpRequest.newBuilder(URI("${router.base}/chat/completions"))
                .header("Authorization", "Bearer $key").header("Content-Type", "application/json")
                .POST(HttpRequest.BodyPublishers.ofString(sent.toString())).build(), HttpResponse.BodyHandlers.ofString())
            var id: String? = null
            var usage: JsonObject? = null
            var finish: String? = null
            val text = StringBuilder()
            for (event in reply.body().lineSequence().filter { it.startsWith("data:") }.map { it.removePrefix("data:").trim() }) {
                if (event == "[DONE]") continue
                val chunk = Json.parseToJsonElement(event).jsonObject
                chunk["id"]?.jsonPrimitive?.content?.let { if (id == null) id = it }
                (chunk["usage"] as? JsonObject)?.let { usage = it }
                chunk["choices"]?.jsonArray?.firstOrNull()?.jsonObject?.let { choice ->
                    (choice["delta"] as? JsonObject)?.get("content")?.jsonPrimitive?.content?.let(text::append)
                    (choice["finish_reason"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.let { finish = it }
                }
            }
            line(JsonObject(entry + buildJsonObject {
                put("decision", "allow"); put("status", reply.statusCode()); put("pinned", true)
                id?.let { put("generation", it) }
                finish?.let { put("finish", it) }
                usage?.let { put("usage", JsonObject(it.filterKeys { k -> k in setOf("prompt_tokens", "completion_tokens", "cost") })) }
                put("outcome", "complete")
            }))
            return text.toString()
        }
    }

    /** WordPerch's tools for one task: reads the bundle, says it started, and answers only at the task's own path. */
    private inner class Tools : StandIn() {
        @Volatile var bundle: JsonObject? = null

        init {
            thread(isDaemon = true) {
                val read = Json.parseToJsonElement(stdin.input.readAllBytes().decodeToString()).jsonObject
                bundle = read
                bundles += read
                tools[read["token"]!!.jsonPrimitive.content] = this
                line(buildJsonObject { put("event", "start") })
            }
        }

        /** One call as OpenCode's MCP client makes it, at [path]; the text it returns, or null when refused. */
        fun call(path: String, name: String, position: Int, text: String? = null): String? {
            val book = bundle ?: return null
            if (path != book["token"]!!.jsonPrimitive.content) {
                line(buildJsonObject { put("event", "refused"); put("reason", "not this task's path") })
                return null
            }
            val passages = book["passages"]!!.jsonArray.map { it.jsonPrimitive.content }
            if (position !in 1..passages.size) {
                line(buildJsonObject { put("tool", name); put("outcome", "refused") })
                return null
            }
            return when (name) {
                "propose_note" -> {
                    line(buildJsonObject {
                        put("tool", name); put("outcome", "pending")
                        putJsonObject("proposal") { put("id", "proposal-1"); put("position", position); put("text", text.orEmpty()) }
                    })
                    "pending_reader_approval"
                }
                else -> passages[position - 1].also { line(buildJsonObject { put("tool", name); put("outcome", "returned") }) }
            }
        }
    }

    /**
     * A chat turn's bridge (#215): as the tools binary's bridge mode, passes each request out on standard output and
     * gives back the answer that comes in on standard input. It refuses what isn't a turn token, as the real one does.
     */
    private inner class Bridge : StandIn() {
        private val waiting = ConcurrentHashMap<Long, CompletableFuture<JsonObject>>()
        private val serial = java.util.concurrent.atomic.AtomicLong()

        init {
            thread(isDaemon = true) {
                line(buildJsonObject { put("event", "start") })
                runCatching {
                    stdin.input.bufferedReader().forEachLine { text ->
                        val answer = Json.parseToJsonElement(text).jsonObject
                        waiting.remove(answer["request"]!!.jsonPrimitive.content.toLong())?.complete(answer)
                    }
                }
            }
        }

        fun call(authorization: String, body: String): Pair<Int, String> {
            if (!Regex("Bearer wpt_[A-Za-z0-9_-]{43}").matches(authorization)) return 401 to ""
            val id = serial.incrementAndGet()
            val answer = CompletableFuture<JsonObject>().also { waiting[id] = it }
            line(buildJsonObject { put("request", id); put("authorization", authorization); put("body", body) })
            val reply = runCatching { answer.get(10, TimeUnit.SECONDS) }.getOrNull() ?: return 504 to ""
            return reply["status"]!!.jsonPrimitive.content.toInt() to reply["body"]!!.jsonPrimitive.content
        }
    }

    /** OpenCode speaking ACP: one session, pinned to the model its settings name, and one prompt. */
    private inner class OpenCode(env: Map<String, String>) : StandIn() {
        private val config = Json.parseToJsonElement(env.getValue("OPENCODE_CONFIG_CONTENT")).jsonObject
        private val model = config["model"]!!.jsonPrimitive.content
        /** The path of WordPerch's tools in an allowlist task's settings. */
        private val toolsPath = (config["mcp"] as? JsonObject)?.get("servers")?.jsonObject?.get("wordperch")?.jsonObject
            ?.get("url")?.jsonPrimitive?.content?.substringAfterLast('/')
        private val turnAuthorization = (config["mcp"] as? JsonObject)?.get("servers")?.jsonObject?.get("wordperch")?.jsonObject
            ?.get("headers")?.jsonObject?.get("Authorization")?.jsonPrimitive?.content
        private val waiting = ConcurrentHashMap<Long, CompletableFuture<JsonObject>>()
        private var serial = 1000L

        init {
            thread(isDaemon = true) {
                runCatching {
                    stdin.input.bufferedReader().forEachLine { text ->
                        val message = Json.parseToJsonElement(text).jsonObject
                        val method = message["method"]?.jsonPrimitive?.content
                        val id = message["id"]
                        when {
                            method == null && id != null -> waiting.remove(id.jsonPrimitive.content.toLong())?.complete(message)
                            method == "initialize" -> reply(id!!, buildJsonObject { put("protocolVersion", 1) })
                            method == "session/new" -> reply(id!!, session())
                            method == "session/prompt" -> thread(isDaemon = true) { prompt(id!!, message["params"]!!.jsonObject) }
                            method == "session/cancel" -> end(143)
                        }
                    }
                }
            }
        }

        private fun reply(id: kotlinx.serialization.json.JsonElement, result: JsonObject) =
            line(buildJsonObject { put("jsonrpc", "2.0"); put("id", id); put("result", result) })

        private fun update(update: JsonObject) = line(buildJsonObject {
            put("jsonrpc", "2.0"); put("method", "session/update")
            putJsonObject("params") { put("sessionId", "ses_standin"); put("update", update) }
        })

        private fun modelOption(current: String, vararg values: String) = buildJsonObject {
            put("id", "model"); put("category", "model"); put("currentValue", current)
            putJsonArray("options") { values.forEach { v -> addJsonObject { put("value", v); put("name", v) } } }
        }

        private fun session() = buildJsonObject {
            put("sessionId", "ses_standin")
            putJsonArray("configOptions") {
                when (agent) {
                    Agent.OTHER_MODEL -> add(modelOption(model, model, "wordperch/another"))
                    else -> add(modelOption(model, model))
                }
            }
        }

        private fun prompt(id: kotlinx.serialization.json.JsonElement, params: JsonObject) {
            val text = params["prompt"]!!.jsonArray.single().jsonObject["text"]!!.jsonPrimitive.content
            prompts += text
            val mode = agent.also { agent = Agent.ANSWER }
            val body = buildJsonObject {
                put("model", if (mode == Agent.WRONG_MODEL_REQUEST) "synthetic/other" else model.removePrefix("wordperch/"))
                put("stream", true)
                putJsonArray("messages") {
                    addJsonObject { put("role", "system"); put("content", "You are OpenCode.") }
                    addJsonObject { put("role", "user"); put("content", text) }
                }
                // OpenCode's own choices, which the relay replaces.
                put("max_tokens", 32000)
                putJsonObject("provider") { put("allow_fallbacks", true) }
            }
            when (mode) {
                Agent.STALL -> return
                Agent.NONE -> Unit
                Agent.SWITCH -> update(buildJsonObject {
                    put("sessionUpdate", "config_option_update")
                    putJsonArray("configOptions") { add(modelOption("wordperch/another", model, "wordperch/another")) }
                })
                Agent.TOOL -> update(buildJsonObject { put("sessionUpdate", "tool_call"); put("toolCallId", "t1"); put("title", "read") })
                Agent.PASSAGE_TOOL, Agent.PROPOSE -> {
                    val name = if (mode == Agent.PROPOSE) "propose_note" else "get_passage"
                    update(buildJsonObject {
                        put("sessionUpdate", "tool_call"); put("toolCallId", "t1"); put("name", "wordperch_$name")
                        put("title", "wordperch_$name"); put("kind", "other"); put("status", "pending")
                    })
                    val path = toolsPath.orEmpty()
                    val result = tools[path]?.call(path, name, 1, "Mara trusts Jory.")
                    update(buildJsonObject {
                        put("sessionUpdate", "tool_call_update"); put("toolCallId", "t1")
                        put("status", if (result != null) "completed" else "failed")
                    })
                }
                Agent.TURN_TOOL -> {
                    update(buildJsonObject {
                        put("sessionUpdate", "tool_call"); put("toolCallId", "t1"); put("name", "wordperch_list_chapters")
                        put("title", "wordperch_list_chapters"); put("kind", "other"); put("status", "pending")
                    })
                    val call = """{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"list_chapters","arguments":{}}}"""
                    val (status, reply) = bridges.lastOrNull()?.takeIf { it.isAlive }?.call(turnAuthorization.orEmpty(), call)
                        ?: turnServer?.invoke(turnAuthorization.orEmpty(), call) ?: (401 to "")
                    val ok = status == 200 && !reply.contains("\"isError\":true")
                    update(buildJsonObject {
                        put("sessionUpdate", "tool_call_update"); put("toolCallId", "t1"); put("status", if (ok) "completed" else "failed")
                    })
                }
                Agent.SHELL -> update(buildJsonObject {
                    put("sessionUpdate", "tool_call"); put("toolCallId", "t1"); put("name", "bash"); put("title", "bash"); put("status", "pending")
                })
                Agent.UNANNOUNCED -> update(buildJsonObject { put("sessionUpdate", "tool_call_update"); put("toolCallId", "t9"); put("status", "completed") })
                Agent.PERMISSION -> {
                    val asked = CompletableFuture<JsonObject>().also { waiting[serial] = it }
                    line(buildJsonObject {
                        put("jsonrpc", "2.0"); put("id", serial++); put("method", "session/request_permission")
                        putJsonObject("params") {
                            put("sessionId", "ses_standin")
                            putJsonArray("options") {
                                addJsonObject { put("optionId", "allow"); put("kind", "allow_once"); put("name", "Allow") }
                                addJsonObject { put("optionId", "reject"); put("kind", "reject_once"); put("name", "Reject") }
                            }
                        }
                    })
                    runCatching { answers += asked.get(10, TimeUnit.SECONDS) }
                }
                else -> Unit
            }
            val answer = when (mode) {
                Agent.NONE, Agent.SWITCH, Agent.TOOL, Agent.PERMISSION, Agent.SHELL, Agent.UNANNOUNCED -> ""
                Agent.TWO -> { relay!!.complete(body); relay!!.complete(body).orEmpty() }
                else -> relay!!.complete(body).orEmpty()
            }
            answer.chunked(16).forEach { piece ->
                update(buildJsonObject {
                    put("sessionUpdate", "agent_message_chunk")
                    putJsonObject("content") { put("type", "text"); put("text", piece) }
                })
            }
            reply(id, buildJsonObject { put("stopReason", "end_turn") })
        }
    }
}

/** A byte channel between two threads: writes never block, reads wait for data or the end. */
internal class Channel {
    private val lock = Object()
    private val buffer = java.io.ByteArrayOutputStream()
    private var position = 0
    private var closed = false

    fun close() = synchronized(lock) { closed = true; lock.notifyAll() }

    val output = object : OutputStream() {
        override fun write(b: Int) = write(byteArrayOf(b.toByte()), 0, 1)
        override fun write(b: ByteArray, off: Int, len: Int) = synchronized(lock) {
            if (closed) throw java.io.IOException("closed")
            buffer.write(b, off, len); lock.notifyAll()
        }
        override fun close() = this@Channel.close()
    }

    val input = object : InputStream() {
        override fun read(): Int {
            val one = ByteArray(1)
            return if (read(one, 0, 1) < 0) -1 else one[0].toInt() and 0xff
        }
        override fun read(b: ByteArray, off: Int, len: Int): Int = synchronized(lock) {
            while (position >= buffer.size() && !closed) lock.wait()
            if (position >= buffer.size()) return -1
            val bytes = buffer.toByteArray()
            val n = minOf(len, bytes.size - position)
            System.arraycopy(bytes, position, b, off, n)
            position += n
            n
        }
    }
}
