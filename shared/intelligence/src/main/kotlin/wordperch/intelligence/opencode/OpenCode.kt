package wordperch.intelligence.opencode

import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.addJsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.intelligence.claude.ClaudeImage
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.ContainerProcess
import wordperch.intelligence.sandbox.EgressPolicy
import wordperch.intelligence.sandbox.EngineFailure
import wordperch.intelligence.sandbox.ImageLayout
import wordperch.intelligence.sandbox.RuntimeStatus
import wordperch.intelligence.sandbox.SandboxNetwork
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.SandboxRun
import wordperch.intelligence.sandbox.Tar
import wordperch.intelligence.sandbox.TarEntry

/**
 * OpenCode, the harness readers' OpenRouter keys run through (#157), on the agent runtime (#154). Each task runs two
 * containers on the provider's internal network and removes both afterwards:
 *
 * - **The key relay** (`tools/dev/opencode/relay`). The server writes the reader's key to its standard input and
 *   closes it, so the key never sits in a file, an image or a container's settings, and OpenCode never holds it (#162).
 *   The relay pins the one model and replaces the routing fields of every completion with the server's own (#160),
 *   reaches OpenRouter only through the egress proxy, and logs each completion's generation id and usage (#159).
 * - **OpenCode** itself, unmodified, speaking ACP on standard input and output. Its only proxy is the relay, which
 *   refuses `CONNECT`, so it reaches nothing else. Every tool, MCP server, skill, plugin and integration is denied, its
 *   helper agents are off, and updates and sharing are disabled. It has no volume: nothing of a reader's is in it.
 *
 * The settings follow the December 13 trial in `docs/v2.0/intelligence/provider-lab.md#opencode-sandbox-trial--december-13-2026`.
 */
enum class OpenCodeProblem { SANDBOX, MODEL, TOOL, RELAY, FAILED, CANCELLED, TIMEOUT, BUSY }

/**
 * [detail] is safe for an operator: it never holds a key, passage or model output. [relay] is what the key relay logged
 * before the run ended, so a caller can tell what reached OpenRouter. [OpenCodeProblem.BUSY] means OpenRouter answered
 * a completion with 429 and the run was stopped rather than left to OpenCode's own retries.
 */
class OpenCodeFailure(val problem: OpenCodeProblem, val detail: String, val relay: List<OpenCodeRelay.Line> = emptyList()) :
    Exception("$problem: $detail")

/** The release the recipe names, checked by the archive's SHA-256 as the release's `SHA256SUMS` lists it. */
object OpenCodeRelease {
    const val VERSION = "2.5.1"
    const val ARCHIVE = "opencode-linux-x64.tar.gz"
    const val SOURCE = "https://github.com/anomalyco/opencode/releases/download/v2.5.1/opencode-linux-x64.tar.gz"
    const val SHA256 = "44fb9fb3de611c98ea42a1f5b5fc016952044f69afafd392b86f867b64291def"
}

/** OpenCode's image: the unmodified program, the C library it links, a trust store and a user entry. */
object OpenCodeImage {
    const val BINARY = "/opt/opencode/opencode"
    const val LABEL = "dev.wordperch.opencode.sha256"
    private const val MAX_BINARY = 512 shl 20

    /** The one program in the release archive: a gzip'd tar holding exactly the regular file `opencode`. */
    fun unpack(archive: ByteArray): ByteArray {
        val tar = try {
            java.util.zip.GZIPInputStream(archive.inputStream()).use { it.readNBytes(MAX_BINARY + (1 shl 20)) }
        } catch (_: java.io.IOException) { throw SandboxRefused("The OpenCode archive is not a gzip'd tar") }
        val files = Tar.read(tar, MAX_BINARY)
        val program = files.singleOrNull()?.takeIf { it.path == "opencode" }
            ?: throw SandboxRefused("The OpenCode archive does not hold exactly one OpenCode program")
        return program.bytes
    }

    /** For a recipe whose source is the release archive. [glibc] holds the loader and the libraries OpenCode links. */
    fun archiveLayout(glibc: Path, trustStore: Path): (ByteArray) -> ImageLayout = { archive -> layout(glibc, trustStore)(unpack(archive)) }

    fun layout(glibc: Path, trustStore: Path): (ByteArray) -> ImageLayout = { binary ->
        val digest = sha256(binary)
        val files = listOf("lib", "lib64", "etc", "etc/ssl", "etc/ssl/certs", "opt", "opt/opencode", "profile", "work", "tmp", "var", "var/empty")
            .map { TarEntry(it, null, if (it == "tmp") 0x3ff else 0x1ed) } +
            TarEntry("lib64/ld-linux-x86-64.so.2", Files.readAllBytes(glibc.resolve("ld-linux-x86-64.so.2")), 0x1ed) +
            ClaudeImage.LIBRARIES.map { TarEntry("lib/$it", Files.readAllBytes(glibc.resolve(it)), 0x1ed) } +
            TarEntry(BINARY.removePrefix("/"), binary, 0x1ed) +
            TarEntry("etc/ssl/certs/ca-certificates.crt", Files.readAllBytes(trustStore), 0x1a4) +
            TarEntry("etc/passwd", "opencode:x:1000:1000::/tmp:/nonexistent\n".encodeToByteArray(), 0x1a4) +
            TarEntry("etc/group", "opencode:x:1000:\n".encodeToByteArray(), 0x1a4)
        ImageLayout(files, listOf(BINARY), mapOf(LABEL to digest))
    }

    internal fun sha256(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
}

/** OpenCode's fixed settings. Nothing a reader, device or model sends can change them. */
object OpenCodeConfig {
    /** WordPerch's own provider id: its one model is the session's only model (#160). */
    const val PROVIDER = "wordperch"
    /** OpenCode sends this in place of a key. The relay drops it and adds the reader's. */
    const val PLACEHOLDER = "wordperch-relay-adds-the-key"
    private const val PACKAGE = "@opencode/ai/providers/openrouter"
    private val HIDDEN_AGENTS = listOf("title", "summary", "compaction", "explore", "general", "plan")
    /** Every policy action OpenCode 2.5.1 knows, except provider use, which `enabled_providers` sets. */
    private val DENIED = listOf("tool.use", "mcp.use", "skill.use", "plugin.use", "websearch.use", "integration.connect",
        "integration.use", "experimental.tool.auto", "experimental.permission.save", "experimental.server.pair")
    private val MODEL = Regex("[a-zA-Z0-9][a-zA-Z0-9_.-]*/[a-zA-Z0-9][a-zA-Z0-9_.-]*(:[a-z0-9]+)?")
    private val RELAY = Regex("http://[0-9]{1,3}(\\.[0-9]{1,3}){3}:${OpenCodeRelay.PORT}/api/v1")

    /** The session model OpenCode reports: the provider's id and the reader's one model. */
    fun sessionModel(model: String) = "$PROVIDER/$model"

    fun config(model: String, relay: String): JsonObject {
        require(MODEL.matches(model)) { "model" }
        require(RELAY.matches(relay)) { "the relay is reached only at its internal address" }
        return buildJsonObject {
            put("model", sessionModel(model))
            putJsonArray("permissions") { addJsonObject { put("action", "*"); put("resource", "*"); put("effect", "deny") } }
            putJsonObject("providers") {
                putJsonObject(PROVIDER) {
                    put("name", "WordPerch")
                    put("package", PACKAGE)
                    putJsonObject("settings") { put("apiKey", PLACEHOLDER); put("baseURL", relay) }
                    putJsonObject("models") { putJsonObject(model) { put("name", model) } }
                }
            }
            putJsonArray("enabled_providers") { add(PROVIDER) }
            put("update", "disable")
            put("share", "disabled")
            put("formatter", false)
            put("snapshots", false)
            putJsonArray("plugins") {}
            putJsonArray("instructions") {}
            putJsonObject("agents") { HIDDEN_AGENTS.forEach { putJsonObject(it) { put("disabled", true) } } }
            putJsonArray("policies") {
                DENIED.forEach { action -> addJsonObject { put("action", action); put("resource", "*"); put("effect", "deny") } }
                // The model provider is itself an integration: deny-all would leave no model.
                addJsonObject { put("action", "integration.use"); put("resource", PROVIDER); put("effect", "allow") }
            }
        }
    }

    /** Inside the container. Nothing is inherited; the sandbox adds the proxy, which is the relay. */
    fun environment(model: String, relay: String): Map<String, String> = linkedMapOf(
        "HOME" to "/tmp",
        "XDG_CONFIG_HOME" to "/tmp/.config",
        "XDG_DATA_HOME" to "/tmp/.local/share",
        "XDG_STATE_HOME" to "/tmp/.local/state",
        "XDG_CACHE_HOME" to "/tmp/.cache",
        "TMPDIR" to "/tmp",
        "PATH" to "/opt/opencode",
        // The image's C library is in /lib, which a Nix-built loader doesn't search by default.
        "LD_LIBRARY_PATH" to "/lib",
        "LANG" to "C.UTF-8",
        "SSL_CERT_FILE" to "/etc/ssl/certs/ca-certificates.crt",
        "OPENCODE_DISABLE_PROJECT_CONFIG" to "1",
        "OPENCODE_DISABLE_AUTOUPDATE" to "1",
        "OPENCODE_DISABLE_CLAUDE_CODE" to "1",
        "OPENCODE_DISABLE_CLAUDE_CODE_SKILLS" to "1",
        "OPENCODE_DISABLE_CLAUDE_CODE_PROMPT" to "1",
        "OPENCODE_DISABLE_FILEWATCHER" to "1",
        "OPENCODE_CONFIG_CONTENT" to config(model, relay).toString(),
    )
}

/** The key relay's image and its log, as the server reads it. */
object OpenCodeRelay {
    const val PORT = 8080
    const val BINARY = "/relay"
    const val LABEL = "dev.wordperch.relay.sha256"

    /** One line the relay wrote: a request it answered or refused, a generation record, or its start. Never text. */
    class Line(val json: JsonObject) {
        val event get() = json.text("event")
        val path get() = json.text("path")
        val decision get() = json.text("decision")
        val status get() = (json["status"] as? JsonPrimitive)?.longOrNull
        val generation get() = json.text("generation")
        val outcome get() = json.text("outcome")
        val finish get() = json.text("finish")
        val usage get() = json["usage"] as? JsonObject
        val completion get() = event == null && path in COMPLETIONS && json.text("method") == "POST"
    }

    val COMPLETIONS = setOf("/api/v1/chat/completions", "/api/v1/completions", "/api/v1/responses")

    private fun JsonObject.text(name: String) = (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.content
}

/** Builds the relay's image from its static build and [trustStore], `FROM scratch`. Nothing is pulled. */
fun AgentRuntime.buildRelayImage(bytes: ByteArray, trustStore: Path): String {
    val digest = OpenCodeImage.sha256(bytes)
    val files = listOf("etc", "etc/ssl", "etc/ssl/certs").map { TarEntry(it, null, 0x1ed) } +
        TarEntry("relay", bytes, 0x1ed) + TarEntry("etc/ssl/certs/ca-certificates.crt", Files.readAllBytes(trustStore), 0x1a4)
    return buildImage("localhost/wordperch-relay:${digest.take(16)}", files, SandboxRun.AGENT_USER,
        listOf(OpenCodeRelay.BINARY), mapOf(OpenCodeRelay.LABEL to digest))
}

/** The relay that ships with the server for the engine's architecture (`wordperch/agent/relay-linux-<arch>`). */
fun AgentRuntime.buildBundledRelayImage(trustStore: Path, classLoader: ClassLoader = OpenCodeRelay::class.java.classLoader): String {
    val architecture = ready().facts.architecture
    if (architecture !in setOf("amd64", "arm64")) throw SandboxRefused("The key relay is not built for $architecture engines")
    val bytes = classLoader.getResourceAsStream("wordperch/agent/relay-linux-$architecture")?.use { it.readBytes() }
        ?: throw SandboxRefused("This server was built without the key relay")
    return buildRelayImage(bytes, trustStore)
}

/** What one OpenCode task returned: the answer's text and every line the relay logged for it. */
class OpenCodeOutcome(val text: String, val relay: List<OpenCodeRelay.Line>) {
    /** The completions the relay forwarded. */
    val completions get() = relay.filter { it.completion && it.decision == "allow" }
}

/**
 * OpenCode's containers on the runtime, for one provider's internal network. [image] runs OpenCode, [relayImage] the
 * key relay; [proxy] is that provider's egress proxy, the relay's only way out.
 */
class OpenCodeContainers(
    private val runtime: AgentRuntime,
    val image: String,
    private val relayImage: String,
    private val proxy: () -> String,
    val provider: String = PROVIDER,
) {
    init {
        guarded { require(IMAGE_ID.matches(image) && IMAGE_ID.matches(relayImage)) }
    }

    override fun toString() = "OpenCodeContainers"

    /** The container that only reports OpenCode's version: no network, no relay. For the image's qualification. */
    fun versionRun(): SandboxRun = SandboxRun(SandboxRole.AGENT, image, listOf("--version"), entrypoint = listOf(OpenCodeImage.BINARY),
        environment = mapOf("HOME" to "/tmp", "PATH" to "/opt/opencode", "LD_LIBRARY_PATH" to "/lib", "OPENCODE_DISABLE_AUTOUPDATE" to "1"),
        memoryMiB = 512, processes = 64, provider = provider)

    /** The relay's container: the one model, the server's fields, and the key on standard input. */
    fun relayRun(model: String, body: JsonObject): SandboxRun = guarded {
        SandboxRun(SandboxRole.AGENT, relayImage, listOf("-listen", ":${OpenCodeRelay.PORT}", "-key", "-", "-model", model, "-body", body.toString()),
            entrypoint = listOf(OpenCodeRelay.BINARY), network = SandboxNetwork.Internal(runtime.internalNetwork(provider), proxy()),
            memoryMiB = 64, processes = 64, provider = provider)
    }

    /** OpenCode's container, whose only proxy is the relay at [relay]. */
    fun agentRun(model: String, relay: String): SandboxRun = guarded {
        SandboxRun(SandboxRole.AGENT, image, listOf("acp"), entrypoint = listOf(OpenCodeImage.BINARY),
            environment = OpenCodeConfig.environment(model, "$relay/api/v1"),
            network = SandboxNetwork.Internal(runtime.internalNetwork(provider), relay),
            memoryMiB = 1024, processes = 256, provider = provider)
    }

    /**
     * Runs one prompt: starts the relay with [key], then OpenCode, opens a session pinned to [model] and sends [prompt].
     * [stop] is checked while waiting and stops both containers when it returns true. Both are removed afterwards.
     */
    fun run(key: String, model: String, body: JsonObject, prompt: String, seconds: Long, stop: () -> Boolean = { false }): OpenCodeOutcome {
        val lines = CopyOnWriteArrayList<OpenCodeRelay.Line>()
        var relay: ContainerProcess? = null
        var agent: ContainerProcess? = null
        try {
            if (runtime.labels(image)[RuntimeStatus.PROGRAM_LABEL] != PROGRAM)
                throw OpenCodeFailure(OpenCodeProblem.SANDBOX, "The image is not an OpenCode recipe image")
            val started = guarded { runtime.start(relayRun(model, body)) }.also { relay = it }
            val listening = CountDownLatch(1)
            val reader = thread(isDaemon = true, name = "opencode-relay-log") {
                runCatching {
                    started.inputStream.bufferedReader().forEachLine { text ->
                        val json = runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull() ?: return@forEachLine
                        val line = OpenCodeRelay.Line(json)
                        lines += line
                        if (line.event == "start") listening.countDown()
                    }
                }
                listening.countDown()
            }
            thread(isDaemon = true, name = "opencode-relay-err") { runCatching { started.errorStream.readAllBytes() } }
            started.outputStream.use { it.write(buildJsonObject { put("bearer", key) }.toString().encodeToByteArray()) }
            if (!listening.await(30, TimeUnit.SECONDS) || lines.none { it.event == "start" })
                throw OpenCodeFailure(OpenCodeProblem.RELAY, "The key relay did not start")
            val address = guarded { runtime.addresses(started.container)[runtime.internalNetwork(provider)] }
                ?.takeIf { IPV4.matches(it) } ?: throw OpenCodeFailure(OpenCodeProblem.RELAY, "The key relay has no internal address")
            val process = guarded { runtime.start(agentRun(model, "http://$address:${OpenCodeRelay.PORT}")) }.also { agent = it }
            // OpenRouter refusing a completion for its rate limit ends the run at once: nothing ran, so nothing is retried.
            val busy = { lines.any { it.completion && it.status == 429L } }
            val text = try {
                Acp(process).use { acp -> acp.ask(OpenCodeConfig.sessionModel(model), prompt, seconds) { stop() || busy() } }
            } catch (failure: OpenCodeFailure) {
                // The relay logs a completion when its response ends; give its line a moment to arrive.
                val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(2)
                while (System.nanoTime() < until && lines.none { it.completion }) Thread.sleep(50)
                val problem = if (busy() && !stop()) OpenCodeProblem.BUSY else failure.problem
                val detail = if (problem == OpenCodeProblem.BUSY) "OpenRouter is rate limiting the model" else failure.detail
                throw OpenCodeFailure(problem, detail, lines.toList())
            }
            // The relay logs a completion when its response ends; give its line a moment to arrive.
            val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(5)
            while (System.nanoTime() < until && lines.none { it.completion }) Thread.sleep(50)
            process.destroy()
            started.destroy()
            reader.join(5_000)
            return OpenCodeOutcome(text, lines.toList())
        } finally {
            runCatching { agent?.destroy() }
            runCatching { relay?.destroy() }
        }
    }

    private inline fun <T> guarded(action: () -> T): T = try {
        action()
    } catch (failure: OpenCodeFailure) {
        throw failure
    } catch (failure: SandboxRefused) {
        throw OpenCodeFailure(OpenCodeProblem.SANDBOX, failure.message ?: "refused")
    } catch (failure: EngineFailure) {
        throw OpenCodeFailure(OpenCodeProblem.SANDBOX, failure.message ?: "engine")
    } catch (failure: IllegalArgumentException) {
        throw OpenCodeFailure(OpenCodeProblem.SANDBOX, failure.message ?: "refused")
    }

    companion object {
        /** The provider whose network, proxy and containers these are: readers' OpenRouter keys. */
        const val PROVIDER = "openrouter"
        /** The recipe's program, which names its image. */
        const val PROGRAM = "opencode"
        /** OpenRouter alone; the relay is the only container that reaches it. */
        val EGRESS = EgressPolicy(listOf("openrouter.ai"))
        private val IMAGE_ID = Regex("sha256:[0-9a-f]{64}")
        private val IPV4 = Regex("[0-9]{1,3}(\\.[0-9]{1,3}){3}")
    }
}

/**
 * A minimal ACP client for one OpenCode session (JSON-RPC 2.0, one message per line). It refuses every request the
 * agent makes of it: a permission request is answered with its reject option, anything else with an error. A tool
 * call, a model switch or a session on another model stops the task.
 */
internal class Acp(private val process: Process) : AutoCloseable {
    private val lock = Object()
    private val replies = HashMap<Long, JsonObject>()
    private val updates = ArrayList<JsonObject>()
    private var next = 0L
    private var ended = false
    private var refused: OpenCodeFailure? = null
    private val out = process.outputStream
    private var pinned: String? = null
    private var session: String? = null

    private val reader = thread(isDaemon = true, name = "opencode-acp") {
        try {
            process.inputStream.bufferedReader().useLines { lines ->
                var size = 0L
                for (line in lines) {
                    size += line.length
                    if (size > MAX_OUTPUT) { refuse(OpenCodeFailure(OpenCodeProblem.FAILED, "OpenCode wrote too much")); break }
                    if (line.isBlank()) continue
                    val message = runCatching { Json.parseToJsonElement(line).jsonObject }.getOrNull() ?: continue
                    handle(message)
                }
            }
        } catch (_: java.io.IOException) {
        } finally {
            synchronized(lock) { ended = true; lock.notifyAll() }
        }
    }

    init { thread(isDaemon = true, name = "opencode-stderr") { runCatching { process.errorStream.readAllBytes() } } }

    private fun refuse(failure: OpenCodeFailure) = synchronized(lock) { if (refused == null) refused = failure; lock.notifyAll() }

    private fun send(message: JsonObject) = synchronized(out) {
        out.write((message.toString() + "\n").encodeToByteArray())
        out.flush()
    }

    private fun handle(message: JsonObject) {
        val method = message.text("method")
        val id = message["id"]
        if (method != null && id != null) {
            // The agent asks the client for something: every tool, file and terminal request is refused.
            if (method == "session/request_permission") {
                val options = (message["params"] as? JsonObject)?.get("options") as? JsonArray
                val reject = options?.mapNotNull { it as? JsonObject }?.firstOrNull { it.text("kind")?.startsWith("reject") == true }?.text("optionId")
                send(buildJsonObject {
                    put("jsonrpc", "2.0"); put("id", id)
                    putJsonObject("result") {
                        putJsonObject("outcome") { if (reject != null) { put("outcome", "selected"); put("optionId", reject) } else put("outcome", "cancelled") }
                    }
                })
            } else {
                send(buildJsonObject {
                    put("jsonrpc", "2.0"); put("id", id)
                    putJsonObject("error") { put("code", -32601); put("message", "refused by WordPerch") }
                })
            }
            refuse(OpenCodeFailure(OpenCodeProblem.TOOL, "OpenCode asked for a tool or a file"))
            return
        }
        if (method == "session/update") {
            val update = (message["params"] as? JsonObject)?.get("update") as? JsonObject ?: return
            when (update.text("sessionUpdate")) {
                "tool_call", "tool_call_update" -> refuse(OpenCodeFailure(OpenCodeProblem.TOOL, "OpenCode used a tool"))
                "config_option_update" -> {
                    val current = modelOption(update["configOptions"])?.text("currentValue")
                    if (current != null && current != pinned) refuse(OpenCodeFailure(OpenCodeProblem.MODEL, "OpenCode switched models"))
                }
            }
            synchronized(lock) { updates += update; lock.notifyAll() }
            return
        }
        val replyId = (id as? JsonPrimitive)?.longOrNull ?: return
        synchronized(lock) { replies[replyId] = message; lock.notifyAll() }
    }

    private fun request(method: String, params: JsonObject, until: Long, stop: () -> Boolean): JsonObject {
        val id = synchronized(lock) { next++ }
        send(buildJsonObject { put("jsonrpc", "2.0"); put("id", id); put("method", method); put("params", params) })
        synchronized(lock) {
            while (true) {
                refused?.let { throw it }
                replies.remove(id)?.let { reply ->
                    (reply["error"] as? JsonObject)?.let { throw OpenCodeFailure(OpenCodeProblem.FAILED, "OpenCode refused $method") }
                    return reply["result"] as? JsonObject ?: JsonObject(emptyMap())
                }
                if (ended) throw OpenCodeFailure(OpenCodeProblem.FAILED, "OpenCode ended during $method")
                if (stop()) {
                    session?.let { s -> runCatching { send(buildJsonObject { put("jsonrpc", "2.0"); put("method", "session/cancel"); putJsonObject("params") { put("sessionId", s) } }) } }
                    throw OpenCodeFailure(OpenCodeProblem.CANCELLED, "the task was cancelled")
                }
                val left = until - System.nanoTime()
                if (left <= 0) throw OpenCodeFailure(OpenCodeProblem.TIMEOUT, "OpenCode did not answer in time")
                lock.wait(minOf(TimeUnit.NANOSECONDS.toMillis(left) + 1, 200))
            }
        }
    }

    /** Opens a session that must be on [model] alone, sends [prompt] and returns the agent's reply. */
    fun ask(model: String, prompt: String, seconds: Long, stop: () -> Boolean): String {
        pinned = model
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(seconds)
        request("initialize", buildJsonObject {
            put("protocolVersion", 1)
            putJsonObject("clientCapabilities") {
                putJsonObject("fs") { put("readTextFile", false); put("writeTextFile", false) }
                put("terminal", false)
            }
            putJsonObject("clientInfo") { put("name", "wordperch"); put("version", "1") }
        }, until, stop)
        val opened = request("session/new", buildJsonObject { put("cwd", "/work"); putJsonArray("mcpServers") {} }, until, stop)
        val id = opened.text("sessionId") ?: throw OpenCodeFailure(OpenCodeProblem.FAILED, "OpenCode opened no session")
        session = id
        // #160: the session must be on the pinned model and offer no other. Checked before anything is sent.
        val option = modelOption(opened["configOptions"]) ?: throw OpenCodeFailure(OpenCodeProblem.MODEL, "the session has no model setting")
        if (option.text("currentValue") != model || values(option) != listOf(model))
            throw OpenCodeFailure(OpenCodeProblem.MODEL, "the session is not on the one pinned model")
        val start = synchronized(lock) { updates.size }
        val result = request("session/prompt", buildJsonObject {
            put("sessionId", id)
            putJsonArray("prompt") { addJsonObject { put("type", "text"); put("text", prompt) } }
        }, until, stop)
        synchronized(lock) { refused?.let { throw it } }
        if (result.text("stopReason") != "end_turn") throw OpenCodeFailure(OpenCodeProblem.FAILED, "the turn did not end normally")
        return synchronized(lock) {
            updates.drop(start).filter { it.text("sessionUpdate") == "agent_message_chunk" }
                .mapNotNull { (it["content"] as? JsonObject)?.takeIf { c -> c.text("type") == "text" }?.text("text") }.joinToString("")
        }
    }

    override fun close() {
        runCatching { out.close() }
        process.destroy()
        reader.join(5_000)
    }

    companion object {
        private const val MAX_OUTPUT = 4L shl 20

        private fun JsonObject.text(name: String) = (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull

        fun modelOption(options: JsonElement?): JsonObject? = (options as? JsonArray)?.mapNotNull { it as? JsonObject }
            ?.firstOrNull { it.text("category") == "model" || it.text("id") == "model" }

        fun values(option: JsonObject): List<String> = (option["options"] as? JsonArray).orEmpty().flatMap { entry ->
            val item = entry as? JsonObject ?: return@flatMap emptyList()
            item.text("value")?.let { listOf(it) }
                ?: (item["options"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonObject)?.text("value") }
        }
    }
}
