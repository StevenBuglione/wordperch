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
 * A task with an [OpenCodeAllowlist] adds a third container, **WordPerch's tools** (`tools/dev/opencode/tools`), which
 * serves that one reader's book over MCP at a path only this task knows, and allows OpenCode exactly those tools and
 * reads of the files staged in `/work`. Any other tool stops the task.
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

/** One note of the reader's, at a position in the book. */
class OpenCodeNote(val position: Int, val text: String)

/**
 * The one book an allowlist task may use, as WordPerch gives it: its passages up to the reader's confirmed reading
 * position and nothing after, and the reader's own notes for it. The tools never reach the server for more.
 */
class OpenCodeBook(val title: String, val passages: List<String>, val notes: List<OpenCodeNote> = emptyList()) {
    override fun toString() = "OpenCodeBook(${passages.size} passages, ${notes.size} notes)"
}

/**
 * What an allowlist task may use (#157, #109): WordPerch's tools for [book], and [work], files staged read-only in
 * `/work` by plain name. Shell, web, edits, subagents, skills, plugins and every other MCP server stay denied.
 */
class OpenCodeAllowlist(val book: OpenCodeBook, val work: Map<String, ByteArray> = emptyMap()) {
    init {
        require(work.keys.all { NAME.matches(it) }) { "a staged file has a plain name" }
        require(work.values.sumOf { it.size } <= MAX_WORK) { "the staged files are too large" }
    }

    override fun toString() = "OpenCodeAllowlist($book, ${work.size} files)"

    companion object {
        private val NAME = Regex("[A-Za-z0-9][A-Za-z0-9._-]{0,63}")
        private const val MAX_WORK = 4 shl 20
    }
}

/** WordPerch's tools for one task: their image, the tools they serve, and their log, as the server reads it. */
object OpenCodeTools {
    const val PORT = 8090
    const val BINARY = "/tools"
    const val LABEL = "dev.wordperch.tools.sha256"
    /** The MCP server's name in OpenCode's settings, which prefixes each of its tools. */
    const val SERVER = "wordperch"
    /** The tools OpenCode may call in an allowlist task: reading a staged file, and WordPerch's own. */
    val ALLOWED = setOf("read", "wordperch_get_passage", "wordperch_search_passages", "wordperch_list_notes", "wordperch_propose_note")

    /** One line the tools wrote: their start, a refused request, or a call with its outcome. Never a passage or a note, except a proposal's own text. */
    class Line(val json: JsonObject) {
        val event get() = (json["event"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        val tool get() = (json["tool"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        val outcome get() = (json["outcome"] as? JsonPrimitive)?.takeIf { it.isString }?.content
        val proposal get() = json["proposal"] as? JsonObject
    }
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
    private val TOOLS = Regex("http://[0-9]{1,3}(\\.[0-9]{1,3}){3}:${OpenCodeTools.PORT}/mcp/[A-Za-z0-9_-]{43}")
    /** OpenCode 2.5.1's tools an allowlist task never has, denied by policy as well as by the permission rules. */
    private val DENIED_TOOLS = listOf("shell", "bash", "task", "subagent", "edit", "write", "apply_patch", "patch", "multiedit",
        "webfetch", "websearch", "codesearch", "skill", "lsp", "todowrite", "todoread")

    /** The session model OpenCode reports: the provider's id and the reader's one model. */
    fun sessionModel(model: String) = "$PROVIDER/$model"

    /**
     * Deny-all, or with [tools] (WordPerch's tools for one task, at their internal address and that task's path) the
     * allowlist: reads inside `/work` and WordPerch's tools, nothing else. Permission rules are ordered and the last
     * match wins, so the deny-all comes first; `external_directory`, which it denies, keeps reads inside `/work`.
     * Policies are the hard layer under them: a denied policy removes the capability whatever the rules say.
     */
    fun config(model: String, relay: String, tools: String? = null): JsonObject {
        require(MODEL.matches(model)) { "model" }
        require(RELAY.matches(relay)) { "the relay is reached only at its internal address" }
        require(tools == null || TOOLS.matches(tools)) { "WordPerch's tools are reached only at their internal address" }
        return buildJsonObject {
            put("model", sessionModel(model))
            putJsonArray("permissions") {
                addJsonObject { put("action", "*"); put("resource", "*"); put("effect", "deny") }
                if (tools != null) listOf("read", "${OpenCodeTools.SERVER}_*").forEach { action ->
                    addJsonObject { put("action", action); put("resource", "*"); put("effect", "allow") }
                }
            }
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
                // With tools, `tool.use` is denied per tool and `mcp.use` per server instead; denying
                // `experimental.tool.auto` would turn every allowed tool into an approval prompt.
                val actions = if (tools == null) DENIED else DENIED - setOf("tool.use", "mcp.use", "experimental.tool.auto")
                actions.forEach { action -> addJsonObject { put("action", action); put("resource", "*"); put("effect", "deny") } }
                // The model provider is itself an integration: deny-all would leave no model.
                addJsonObject { put("action", "integration.use"); put("resource", PROVIDER); put("effect", "allow") }
                if (tools != null) {
                    addJsonObject { put("action", "mcp.use"); put("resource", "*"); put("effect", "deny") }
                    addJsonObject { put("action", "mcp.use"); put("resource", OpenCodeTools.SERVER); put("effect", "allow") }
                    DENIED_TOOLS.forEach { tool -> addJsonObject { put("action", "tool.use"); put("resource", "$tool*"); put("effect", "deny") } }
                }
            }
            if (tools != null) putJsonObject("mcp") {
                putJsonObject("servers") {
                    putJsonObject(OpenCodeTools.SERVER) { put("type", "remote"); put("url", tools); put("oauth", false); put("codemode", false) }
                }
            }
        }
    }

    /** Inside the container. Nothing is inherited; the sandbox adds the proxy, which is the relay. */
    fun environment(model: String, relay: String, tools: String? = null): Map<String, String> = linkedMapOf(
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
        "OPENCODE_CONFIG_CONTENT" to config(model, relay, tools).toString(),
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

    /**
     * How long the relay has, once stopped, to finish the requests in flight before the engine kills it (#270). Its own
     * limit (`-drain`, five seconds) is shorter.
     */
    const val GRACE_SECONDS = 10L
    /** The line a relay that finished every request writes last, before it exits. */
    const val DRAINED = "drained"
    /** Why an outcome can't be known when the relay's log did not end with [DRAINED]. */
    const val UNDRAINED = "The key relay's log did not end"
    /** How long the relay's log may take to end once the relay has stopped. */
    internal const val LOG_END_MILLIS = 5_000L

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

/** Builds the image of WordPerch's tools for one task from their static build, `FROM scratch`. Nothing is pulled. */
fun AgentRuntime.buildToolsImage(bytes: ByteArray): String {
    val digest = OpenCodeImage.sha256(bytes)
    return buildImage("localhost/wordperch-tools:${digest.take(16)}", listOf(TarEntry("tools", bytes, 0x1ed)), SandboxRun.AGENT_USER,
        listOf(OpenCodeTools.BINARY), mapOf(OpenCodeTools.LABEL to digest))
}

/** WordPerch's tools as they ship with the server for the engine's architecture (`wordperch/agent/tools-linux-<arch>`). */
fun AgentRuntime.buildBundledToolsImage(classLoader: ClassLoader = OpenCodeTools::class.java.classLoader): String {
    val architecture = ready().facts.architecture
    if (architecture !in setOf("amd64", "arm64")) throw SandboxRefused("WordPerch's tools are not built for $architecture engines")
    val bytes = classLoader.getResourceAsStream("wordperch/agent/tools-linux-$architecture")?.use { it.readBytes() }
        ?: throw SandboxRefused("This server was built without WordPerch's tools")
    return buildToolsImage(bytes)
}

/** One tool OpenCode called in an allowlist task, by name, and how its last update left it. */
class OpenCodeToolCall(val name: String, val status: String?) {
    override fun toString() = "$name:$status"
}

/**
 * What one OpenCode task returned: the answer's text and every line the relay logged for it. An allowlist task also
 * has the lines WordPerch's tools logged and each tool OpenCode called.
 */
class OpenCodeOutcome(
    val text: String,
    val relay: List<OpenCodeRelay.Line>,
    val tools: List<OpenCodeTools.Line> = emptyList(),
    val calls: List<OpenCodeToolCall> = emptyList(),
) {
    /** The completions the relay forwarded. */
    val completions get() = relay.filter { it.completion && it.decision == "allow" }
    /** The notes OpenCode proposed, for the reader to review. Nothing was saved. */
    val proposals get() = tools.mapNotNull { it.proposal }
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
    /** WordPerch's tools, for allowlist tasks. Without them only deny-all tasks run. */
    private val toolsImage: String? = null,
) {
    init {
        guarded { require(IMAGE_ID.matches(image) && IMAGE_ID.matches(relayImage) && (toolsImage == null || IMAGE_ID.matches(toolsImage))) }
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

    /**
     * OpenCode's container, whose only proxy is the relay at [relay]. With [tools], WordPerch's tools for one task at
     * [toolsAddress] on the same internal network, reached directly: the relay forwards nothing but completions.
     */
    fun agentRun(model: String, relay: String, tools: String? = null, toolsAddress: String? = null): SandboxRun = guarded {
        SandboxRun(SandboxRole.AGENT, image, listOf("acp"), entrypoint = listOf(OpenCodeImage.BINARY),
            environment = OpenCodeConfig.environment(model, "$relay/api/v1", tools),
            network = SandboxNetwork.Internal(runtime.internalNetwork(provider), relay, listOfNotNull(toolsAddress)),
            memoryMiB = 1024, processes = 256, provider = provider)
    }

    /**
     * WordPerch's tools for one task, with the reader's book on standard input. They never dial out; like every agent on
     * the internal network they are given only the egress proxy, which admits OpenRouter alone.
     */
    fun toolsRun(): SandboxRun = guarded {
        val tools = toolsImage ?: throw OpenCodeFailure(OpenCodeProblem.SANDBOX, "This server has no image of WordPerch's tools")
        SandboxRun(SandboxRole.AGENT, tools, listOf("-listen", ":${OpenCodeTools.PORT}"), entrypoint = listOf(OpenCodeTools.BINARY),
            network = SandboxNetwork.Internal(runtime.internalNetwork(provider), proxy()), memoryMiB = 64, processes = 32, provider = provider)
    }

    /**
     * Runs one prompt: starts the relay with [key], then OpenCode, opens a session pinned to [model] and sends [prompt].
     * [stop] is checked while waiting and stops the containers when it returns true. All are removed afterwards.
     *
     * Without [allowlist] the task is deny-all: any tool stops it. With one, WordPerch's tools start first with the
     * reader's book and a path made for this task alone, the staged files are copied into `/work` before the session
     * opens, and OpenCode may call only [OpenCodeTools.ALLOWED].
     */
    fun run(key: String, model: String, body: JsonObject, prompt: String, seconds: Long, allowlist: OpenCodeAllowlist? = null,
            stop: () -> Boolean = { false }): OpenCodeOutcome {
        val lines = CopyOnWriteArrayList<OpenCodeRelay.Line>()
        val toolLines = CopyOnWriteArrayList<OpenCodeTools.Line>()
        var relay: ContainerProcess? = null
        var agent: ContainerProcess? = null
        var tools: ContainerProcess? = null
        try {
            if (runtime.labels(image)[RuntimeStatus.PROGRAM_LABEL] != PROGRAM)
                throw OpenCodeFailure(OpenCodeProblem.SANDBOX, "The image is not an OpenCode recipe image")
            val served = allowlist?.let { allowed ->
                val path = ByteArray(32).also(RANDOM::nextBytes).let { java.util.Base64.getUrlEncoder().withoutPadding().encodeToString(it) }
                val process = guarded { runtime.start(toolsRun()) }.also { tools = it }
                val ready = CountDownLatch(1)
                thread(isDaemon = true, name = "opencode-tools-log") {
                    runCatching {
                        process.inputStream.bufferedReader().forEachLine { text ->
                            val json = runCatching { Json.parseToJsonElement(text).jsonObject }.getOrNull() ?: return@forEachLine
                            toolLines += OpenCodeTools.Line(json)
                            if (json["event"] == JsonPrimitive("start")) ready.countDown()
                        }
                    }
                    ready.countDown()
                }
                thread(isDaemon = true, name = "opencode-tools-err") { runCatching { process.errorStream.readAllBytes() } }
                process.outputStream.use { it.write(bundle(path, allowed.book).toString().encodeToByteArray()) }
                if (!ready.await(30, TimeUnit.SECONDS) || toolLines.none { it.event == "start" })
                    throw OpenCodeFailure(OpenCodeProblem.SANDBOX, "WordPerch's tools did not start")
                val address = guarded { runtime.addresses(process.container)[runtime.internalNetwork(provider)] }
                    ?.takeIf { IPV4.matches(it) } ?: throw OpenCodeFailure(OpenCodeProblem.SANDBOX, "WordPerch's tools have no internal address")
                address to "http://$address:${OpenCodeTools.PORT}/mcp/$path"
            }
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
            val process = guarded { runtime.start(agentRun(model, "http://$address:${OpenCodeRelay.PORT}", served?.second, served?.first)) }
                .also { agent = it }
            allowlist?.work?.takeIf { it.isNotEmpty() }?.let { files ->
                // Read-only regular files by plain name: nothing staged can point outside /work.
                guarded { runtime.stage(process.container, Tar.write(files.toSortedMap().map { (name, bytes) -> TarEntry(name, bytes, 0x124) })) }
            }
            // OpenRouter refusing a completion for its rate limit ends the run at once: nothing ran, so nothing is retried.
            val busy = { lines.any { it.completion && it.status == 429L } }
            val calls = ArrayList<OpenCodeToolCall>()
            val asked: Result<String> = try {
                Result.success(Acp(process, if (allowlist != null) OpenCodeTools.ALLOWED else emptySet()).use { acp ->
                    try { acp.ask(OpenCodeConfig.sessionModel(model), prompt, seconds) { stop() || busy() } } finally { calls += acp.calls() }
                })
            } catch (failure: OpenCodeFailure) {
                Result.failure(failure)
            }
            // The relay writes a completion's line just after OpenCode has its response: only its whole log counts.
            tools?.destroy()
            val drained = drain(process, started, reader, lines)
            val (problem, detail) = when {
                asked.isSuccess && drained -> return OpenCodeOutcome(asked.getOrThrow(), lines.toList(), toolLines.toList(), calls)
                asked.isSuccess -> OpenCodeProblem.FAILED to OpenCodeRelay.UNDRAINED
                // Only a whole log shows that OpenRouter refused every completion.
                busy() && !stop() && !drained -> OpenCodeProblem.FAILED to OpenCodeRelay.UNDRAINED
                busy() && !stop() -> OpenCodeProblem.BUSY to "OpenRouter is rate limiting the model"
                else -> (asked.exceptionOrNull() as OpenCodeFailure).let { it.problem to it.detail }
            }
            throw OpenCodeFailure(problem, detail, lines.toList())
        } finally {
            runCatching { agent?.destroy() }
            runCatching { relay?.destroy() }
            runCatching { tools?.destroy() }
        }
    }

    /**
     * Stops the relay once OpenCode is gone (#270): it takes no new request, lets each one in flight finish and write its
     * line, and ends its log with [OpenCodeRelay.DRAINED]. True only when that line came and the log ended within the
     * bounds; a relay that hangs is killed after [OpenCodeRelay.GRACE_SECONDS].
     */
    private fun drain(agent: ContainerProcess, relay: ContainerProcess, reader: Thread, lines: List<OpenCodeRelay.Line>): Boolean {
        agent.destroy()
        relay.stop(OpenCodeRelay.GRACE_SECONDS)
        reader.join(OpenCodeRelay.LOG_END_MILLIS)
        return !reader.isAlive && lines.any { it.event == OpenCodeRelay.DRAINED }
    }

    /** What WordPerch's tools read on standard input: this task's path, and the reader's book. */
    private fun bundle(path: String, book: OpenCodeBook) = buildJsonObject {
        put("token", path)
        put("title", book.title)
        putJsonArray("passages") { book.passages.forEach { add(it) } }
        putJsonArray("notes") { book.notes.forEach { note -> addJsonObject { put("position", note.position); put("text", note.text) } } }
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
        private val RANDOM = java.security.SecureRandom()
    }
}

/**
 * A minimal ACP client for one OpenCode session (JSON-RPC 2.0, one message per line). It refuses every request the
 * agent makes of it: a permission request is answered with its reject option, anything else with an error. A tool
 * call outside [allowed], an update for a call it never announced, a model switch or a session on another model stops
 * the task. Without [allowed], any tool call stops it.
 */
internal class Acp(private val process: Process, private val allowed: Set<String> = emptySet()) : AutoCloseable {
    /** Each tool call OpenCode announced, by its id: its name and its last status. */
    private val tools = LinkedHashMap<String, Pair<String, String?>>()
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
                "tool_call", "tool_call_update" -> if (!allowedTool(update)) {
                    refuse(OpenCodeFailure(OpenCodeProblem.TOOL, if (allowed.isEmpty()) "OpenCode used a tool" else "OpenCode used a tool outside the allowlist"))
                }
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

    /** A call is named once, when OpenCode announces it; every later update must be for a call already allowed. */
    private fun allowedTool(update: JsonObject): Boolean = synchronized(lock) {
        val id = update.text("toolCallId") ?: return false
        val status = update.text("status")
        if (update.text("sessionUpdate") == "tool_call") {
            val name = update.text("name") ?: update.text("title") ?: return false
            if (id in tools || name !in allowed) return false
            tools[id] = name to status
            return true
        }
        val known = tools[id] ?: return false
        tools[id] = known.first to (status ?: known.second)
        true
    }

    /** Each tool OpenCode called, in order, with its last status. */
    fun calls(): List<OpenCodeToolCall> = synchronized(lock) { tools.values.map { (name, status) -> OpenCodeToolCall(name, status) } }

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
