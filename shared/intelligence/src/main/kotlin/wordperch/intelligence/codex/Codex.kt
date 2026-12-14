package wordperch.intelligence.codex

import java.net.URI
import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.add
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject
import wordperch.intelligence.PassagePlan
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
import wordperch.intelligence.sandbox.TurnTools

/**
 * OpenAI's unmodified Codex CLI on the agent runtime (#170, #154). Each reader's sign-in is Codex's own device sign-in;
 * the server keeps the `auth.json` it leaves in that reader's vault, never in a long-lived volume. Each step gets a new
 * volume: the sign-in is imported into it, Codex runs once, the possibly refreshed file is read back and the volume is
 * removed. See `docs/v2.0/intelligence/providers.md#chatgpt-and-codex-on-the-household-server`.
 *
 * Nothing here has run against OpenAI. The device sign-in's printed form, the shape of `auth.json` and Codex's wording
 * for a refused token come from OpenAI's documentation and must be confirmed by a live sandboxed run before the
 * route qualifies.
 */
enum class CodexProblem {
    SANDBOX, SIGNED_OUT, ACCOUNT, SIGN_IN, TOOL, EVIDENCE, FAILED, CANCELLED, TIMEOUT,
    /** The ChatGPT account or workspace hasn't turned on device code sign-in, so Codex can't offer one. */
    SIGN_IN_SETTING,
}

/** [detail] is safe for an operator: it never holds a token, code, passage or model output. */
class CodexFailure(val problem: CodexProblem, val detail: String) : Exception("$problem: $detail")

/** The release the recipe names, pinned by the archive's SHA-256 as GitHub reports it. The asset has no sigstore bundle. */
object CodexRelease {
    const val VERSION = "0.177.4"
    const val SOURCE = "https://github.com/openai/codex/releases/download/rust-v0.177.4/codex-x86_64-unknown-linux-musl.tar.gz"
    const val SHA256 = "ce7f935d57c42f85e579062da33705e99bd1f88dd174d2abd866db077e63d22c"
}

/** The fixed process boundary. Nothing a device or model sends can change a flag, path or variable. */
object CodexProcess {
    /** Inside the container. Nothing is inherited: no API key, endpoint or browser. The sandbox adds `HTTPS_PROXY`. */
    val environment: Map<String, String> = linkedMapOf(
        "HOME" to "/tmp",
        "CODEX_HOME" to "/profile",
        "TMPDIR" to "/tmp",
        "PATH" to "/var/empty",
        "LANG" to "C.UTF-8",
        "SSL_CERT_FILE" to "/etc/ssl/certs/ca-certificates.crt",
    )

    /** Keep the sign-in in `auth.json` inside the run's volume, never in a keyring the container doesn't have. */
    private val store = listOf("-c", "cli_auth_credentials_store=\"file\"")

    val loginArguments: List<String> = listOf("login", "--device-auth") + store

    /**
     * One structured answer and nothing else: no saved session, Codex's read-only sandbox, user config and rules
     * ignored, web search and the shell tool off, the answer held to a fixed schema. The prompt arrives on
     * standard input (`-`), never on the command line.
     */
    fun explainArguments(model: String?): List<String> = listOf(
        "exec", "--json", "--ephemeral", "--skip-git-repo-check", "--sandbox", "read-only",
        "--ignore-user-config", "--ignore-rules", "--output-schema", CodexImage.SCHEMA, "-C", "/work",
    ) + store + listOf("-c", "web_search=\"disabled\"", "-c", "features.shell_tool=false") +
        (model?.let { require(MODEL.matches(it)) { "model id" }; listOf("-m", it) } ?: emptyList()) + "-"

    /** The variable that holds a chat turn's token inside the container: never on the command line. */
    const val TURN_TOKEN = "WORDPERCH_TURN_TOKEN"

    /**
     * One chat turn (#215): as [explainArguments] without the answer schema, with WordPerch's MCP server for this turn as
     * the only server and only the turn's tools enabled on it. The shell tool and web search stay off and the sandbox
     * stays read-only. The token comes from [TURN_TOKEN] in [turnEnvironment].
     */
    fun turnArguments(model: String?, tools: TurnTools): List<String> {
        val server = "mcp_servers.${TurnTools.SERVER}"
        return listOf(
            "exec", "--json", "--ephemeral", "--skip-git-repo-check", "--sandbox", "read-only",
            "--ignore-user-config", "--ignore-rules", "-C", "/work",
        ) + store + listOf("-c", "web_search=\"disabled\"", "-c", "features.shell_tool=false",
            "-c", "$server.url=\"${tools.url}\"",
            "-c", "$server.bearer_token_env_var=\"$TURN_TOKEN\"",
            "-c", "$server.enabled_tools=[${TurnTools.NAMES.joinToString(",") { "\"$it\"" }}]",
            "-c", "$server.required=true") +
            (model?.let { require(MODEL.matches(it)) { "model id" }; listOf("-m", it) } ?: emptyList()) + "-"
    }

    fun turnEnvironment(tools: TurnTools): Map<String, String> = environment + (TURN_TOKEN to tools.token)

    fun prompt(passage: String) = PassagePlan.instructions + "\n\nExcerpt:\n" + passage

    val schema: String = buildJsonObject {
        put("type", "object")
        putJsonObject("properties") {
            putJsonObject("meaning") { put("type", "string") }
            putJsonObject("evidence") { put("type", "string") }
        }
        putJsonArray("required") { add("meaning"); add("evidence") }
        put("additionalProperties", false)
    }.toString()

    private val MODEL = Regex("[A-Za-z0-9][A-Za-z0-9._:-]{0,99}")
}

/** Codex's image: the unmodified static program, the answer schema, a trust store and a user entry. */
object CodexImage {
    const val BINARY = "/opt/codex/codex"
    const val SCHEMA = "/opt/codex/explain.schema.json"
    const val LABEL = "dev.wordperch.codex.sha256"

    /** The most the program may unpack to. The 0.177.4 build is far smaller. */
    private const val MAX_BINARY = 512 shl 20

    /**
     * The program inside OpenAI's release archive: a gzip'd tar whose one regular file is the static Codex build.
     * [archive] has already matched the recipe's SHA-256. Anything else in it, a link or a second file, refuses.
     */
    fun unpack(archive: ByteArray): ByteArray {
        val tar = try {
            java.util.zip.GZIPInputStream(archive.inputStream()).use { it.readNBytes(MAX_BINARY + (1 shl 20)) }
        } catch (_: java.io.IOException) { throw SandboxRefused("The Codex archive is not a gzip'd tar") }
        val files = Tar.read(tar, MAX_BINARY)
        val program = files.singleOrNull()?.takeIf { it.path.substringAfterLast('/').startsWith("codex") }
            ?: throw SandboxRefused("The Codex archive does not hold exactly one Codex program")
        return program.bytes
    }

    /** For [wordperch.intelligence.sandbox.RecipeImages], from the release archive as the recipe names it. */
    fun archiveLayout(trustStore: Path): (ByteArray) -> ImageLayout = { archive -> layout(trustStore)(unpack(archive)) }

    /** For [wordperch.intelligence.sandbox.RecipeImages], once a source unpacks the program from its archive. */
    fun layout(trustStore: Path): (ByteArray) -> ImageLayout = { binary ->
        val digest = MessageDigest.getInstance("SHA-256").digest(binary).joinToString("") { "%02x".format(it) }
        val files = listOf("etc", "etc/ssl", "etc/ssl/certs", "opt", "opt/codex", "profile", "work", "tmp", "var", "var/empty")
            .map { TarEntry(it, null, if (it == "tmp") 0x3ff else 0x1ed) } +
            TarEntry(BINARY.removePrefix("/"), binary, 0x1ed) +
            TarEntry(SCHEMA.removePrefix("/"), CodexProcess.schema.encodeToByteArray(), 0x1a4) +
            TarEntry("etc/ssl/certs/ca-certificates.crt", Files.readAllBytes(trustStore), 0x1a4) +
            TarEntry("etc/passwd", "codex:x:1000:1000::/tmp:/nonexistent\n".encodeToByteArray(), 0x1a4) +
            TarEntry("etc/group", "codex:x:1000:\n".encodeToByteArray(), 0x1a4)
        ImageLayout(files, listOf(BINARY), mapOf(LABEL to digest))
    }
}

/**
 * Codex's containers on the runtime. [image] runs Codex; [prepareImage] holds `/bin/sh` and `/bin/tar` for the fixed
 * volume steps. Every reader volume here lives for one step only.
 */
class CodexContainers(
    private val runtime: AgentRuntime,
    val image: String,
    private val prepareImage: String,
    private val proxy: () -> String,
) {
    init {
        sandboxed { require(IMAGE_ID.matches(image) && IMAGE_ID.matches(prepareImage)) }
    }

    override fun toString() = "CodexContainers"

    /** A new, empty volume for [reader], after removing any a stopped server left behind. */
    fun freshVolume(reader: String): String = sandboxed {
        if (runtime.hasVolume(PROVIDER, reader)) runtime.removeVolume(PROVIDER, reader)
        runtime.volume(PROVIDER, reader, prepareImage)
    }

    /** A new volume holding [auth] as `auth.json` (`0600`), unpacked inside the sandbox by the agent's own user. */
    fun volumeWith(reader: String, auth: ByteArray): String = sandboxed {
        if (runtime.hasVolume(PROVIDER, reader)) runtime.removeVolume(PROVIDER, reader)
        runtime.importVolume(PROVIDER, reader, prepareImage, Tar.write(listOf(TarEntry(AUTH, auth, 0x180))))
    }

    /** Codex's `auth.json` in [reader]'s volume, or null. Read without running anything. */
    fun readAuth(reader: String): ByteArray? = sandboxed { runtime.readFile(PROVIDER, reader, image, AUTH, MAX_AUTH) }

    fun removeVolume(reader: String) = sandboxed { if (runtime.hasVolume(PROVIDER, reader)) runtime.removeVolume(PROVIDER, reader) }

    /** The exact container one step uses. Nothing here comes from a reader or the model. */
    fun sandboxRun(volume: String, arguments: List<String>, tools: TurnTools? = null): SandboxRun = sandboxed {
        SandboxRun(SandboxRole.AGENT, image, arguments, entrypoint = listOf(CodexImage.BINARY),
            environment = tools?.let(CodexProcess::turnEnvironment) ?: CodexProcess.environment, volume = volume,
            // A chat turn's tools (#215) are reached directly on the internal network; everything else goes through the proxy.
            network = SandboxNetwork.Internal(runtime.internalNetwork(PROVIDER), proxy(), listOfNotNull(tools?.address)),
            memoryMiB = 1024, processes = 256, provider = PROVIDER)
    }

    fun start(volume: String, arguments: List<String>, tools: TurnTools? = null): ContainerProcess = sandboxed {
        if (runtime.labels(image)[RuntimeStatus.PROGRAM_LABEL] != PROVIDER)
            throw CodexFailure(CodexProblem.SANDBOX, "The image is not a Codex recipe image")
        runtime.start(sandboxRun(volume, arguments, tools))
    }

    private inline fun <T> sandboxed(action: () -> T): T = try {
        action()
    } catch (failure: CodexFailure) {
        throw failure
    } catch (failure: SandboxRefused) {
        throw CodexFailure(CodexProblem.SANDBOX, failure.message ?: "refused")
    } catch (failure: EngineFailure) {
        throw CodexFailure(CodexProblem.SANDBOX, failure.message ?: "engine")
    } catch (failure: IllegalArgumentException) {
        throw CodexFailure(CodexProblem.SANDBOX, failure.message ?: "refused")
    }

    companion object {
        const val PROVIDER = "codex"
        const val AUTH = "auth.json"
        /** Fits the vault's largest secret. */
        const val MAX_AUTH = 8192
        /** OpenAI's sign-in and API hosts, as the recipe declares them. */
        val EGRESS = EgressPolicy(listOf("openai.com", "*.openai.com", "chatgpt.com", "*.chatgpt.com"))
        private val IMAGE_ID = Regex("sha256:[0-9a-f]{64}")
    }
}

/** What `codex login --device-auth` asks the reader to do: open [url] and type [code]. */
class DevicePrompt(val url: String, val code: String) {
    val host: String get() = URI(url).host
    override fun toString() = "DevicePrompt(redacted)"
}

object CodexSignIn {
    private val ANSI = Regex("\u001b\\[[0-9;?]*[A-Za-z]|\u001b\\][^\u0007]*\u0007")
    private val URL = Regex("https://[A-Za-z0-9.-]+(/[A-Za-z0-9._~%/?&=+-]*)?")
    private val CODE = Regex("(?<![A-Za-z0-9-])[A-Z0-9]{4,8}(-[A-Z0-9]{4,8})+(?![A-Za-z0-9-])")
    private val HOSTS = Regex("(auth\\.openai\\.com|([a-z0-9-]+\\.)*openai\\.com|([a-z0-9-]+\\.)*chatgpt\\.com)")

    /** The address and code in Codex's output so far, or null until both have appeared. Only OpenAI's hosts count. */
    fun prompt(output: String): DevicePrompt? {
        val text = output.replace(ANSI, "")
        val url = URL.findAll(text).map { it.value.trimEnd('.', ',', ')') }
            .firstOrNull { runCatching { HOSTS.matches(URI(it).host) }.getOrDefault(false) } ?: return null
        val code = CODE.findAll(text.replace(url, " ")).map { it.value }.firstOrNull() ?: return null
        return DevicePrompt(url, code)
    }

    private val SETTING_OFF = Regex("(?i)device[ -]?(code|auth)[^\n]{0,80}(not (enabled|allowed|available)|disabled|turned off)|" +
        "(enable|turn on|allow) device[ -]?code")

    /**
     * Whether Codex ended a device sign-in because the account or workspace hasn't turned device code sign-in on.
     * OpenAI documents the setting but not Codex's wording, so this reads it loosely; a live run must confirm it (#170).
     */
    fun settingOff(output: String): Boolean = SETTING_OFF.containsMatchIn(output.replace(ANSI, ""))

    /** The ChatGPT account [auth] belongs to (`tokens.account_id`), or null when it names none. Never logged. */
    fun account(auth: ByteArray): String? = runCatching {
        ((Json.parseToJsonElement(auth.decodeToString()).jsonObject["tokens"] as JsonObject)["account_id"] as JsonPrimitive).contentOrNull
    }.getOrNull()?.takeIf { it.isNotBlank() }

    /**
     * Checks that [auth] is a ChatGPT sign-in Codex wrote: a JSON object with access and refresh tokens and no API
     * key. Returns null when it is, or a reason safe for an operator.
     */
    fun refusal(auth: ByteArray): String? {
        if (auth.size > CodexContainers.MAX_AUTH) return "the sign-in file is larger than the vault keeps"
        val json = runCatching { Json.parseToJsonElement(auth.decodeToString()).jsonObject }.getOrNull()
            ?: return "the sign-in file is not a JSON object"
        val key = json["OPENAI_API_KEY"]
        if (key != null && key !is kotlinx.serialization.json.JsonNull) return "the sign-in holds an API key, not a ChatGPT sign-in"
        val tokens = json["tokens"] as? JsonObject ?: return "the sign-in has no ChatGPT tokens"
        for (name in listOf("access_token", "refresh_token")) {
            val value = (tokens[name] as? JsonPrimitive)?.contentOrNull
            if (value.isNullOrBlank()) return "the sign-in has no $name"
        }
        return null
    }
}

/** One Explain read from `codex exec --json`: the grounded answer and what Codex reported about the run. */
class CodexAnswer(val answer: PassagePlan.Answer, val thread: String?, val inputTokens: Long?, val outputTokens: Long?)

object CodexStream {
    /** Items an Explain may hold. Anything else is a tool, a command, a file change or a web search. */
    private val ALLOWED = setOf("agent_message", "reasoning")
    private val EVENTS = setOf("thread.started", "turn.started", "turn.completed", "turn.failed", "item.started",
        "item.updated", "item.completed", "error")
    private val SIGNED_OUT = Regex("(?i)\\b401\\b|unauthori[sz]ed|refresh[ _]token|token (has )?expired|sign(ed)? ?in again|log ?in again|not (logged|signed) in|re-?authenticate")
    private val ACCOUNT = Regex("(?i)usage limit|rate limit|quota|\\b429\\b|upgrade your plan|not (available|included) (on|in) your plan")

    /** What a failure message means. The message itself is never kept. */
    fun classify(message: String): CodexFailure = when {
        SIGNED_OUT.containsMatchIn(message) -> CodexFailure(CodexProblem.SIGNED_OUT, "Codex reported the sign-in was refused")
        ACCOUNT.containsMatchIn(message) -> CodexFailure(CodexProblem.ACCOUNT, "Codex reported a plan limit")
        else -> CodexFailure(CodexProblem.FAILED, "Codex reported a failure")
    }

    /** Reads every event. Throws [CodexFailure] for a failure, a tool item, an unknown event or an ungrounded answer. */
    fun answer(stream: String, passage: String): CodexAnswer {
        var thread: String? = null
        var completed: JsonObject? = null
        var message: String? = null
        for (line in stream.lineSequence().filter(String::isNotBlank)) {
            val event = runCatching { Json.parseToJsonElement(line).jsonObject }.getOrNull()
                ?: throw CodexFailure(CodexProblem.FAILED, "Codex printed a line that is not an event")
            val type = event["type"]?.jsonPrimitive?.contentOrNull
            if (type !in EVENTS) throw CodexFailure(CodexProblem.FAILED, "Codex printed an unexpected event")
            when (type) {
                "thread.started" -> thread = event["thread_id"]?.jsonPrimitive?.contentOrNull?.takeIf { THREAD.matches(it) }
                "turn.failed" -> throw classify((event["error"] as? JsonObject)?.get("message")?.jsonPrimitive?.contentOrNull.orEmpty())
                "error" -> throw classify(event["message"]?.jsonPrimitive?.contentOrNull.orEmpty())
                "turn.completed" -> completed = event
                "item.started", "item.updated", "item.completed" -> {
                    val item = event["item"] as? JsonObject ?: throw CodexFailure(CodexProblem.FAILED, "an item without a body")
                    val kind = (item["type"] ?: item["item_type"])?.jsonPrimitive?.contentOrNull
                    if (kind == "error") throw classify(item["message"]?.jsonPrimitive?.contentOrNull.orEmpty())
                    if (kind !in ALLOWED) throw CodexFailure(CodexProblem.TOOL, "Codex used something other than a reply")
                    if (type == "item.completed" && kind == "agent_message") message = item["text"]?.jsonPrimitive?.contentOrNull
                }
            }
        }
        val usage = completed?.get("usage") as? JsonObject ?: throw CodexFailure(CodexProblem.FAILED, "the turn did not complete")
        val answer = message?.let { PassagePlan.answer(it, passage) } ?: throw CodexFailure(CodexProblem.EVIDENCE, "the answer was not grounded in the passage")
        return CodexAnswer(answer, thread, usage["input_tokens"]?.jsonPrimitive?.longOrNull, usage["output_tokens"]?.jsonPrimitive?.longOrNull)
    }

    private val THREAD = Regex("[A-Za-z0-9_-]{1,120}")

    /** What one chat turn's Codex run said, and each of WordPerch's tools it called, in order. */
    class Turn(val text: String, val calls: List<String>, val thread: String?, val inputTokens: Long?, val outputTokens: Long?)

    /**
     * Reads a chat turn's events (#215). Replies, reasoning and calls to WordPerch's turn tools on its own server may
     * appear; a command, a file change, a web search or any other server's or tool's call stops the turn.
     */
    fun turn(stream: String): Turn {
        var thread: String? = null
        var completed: JsonObject? = null
        var message: String? = null
        val calls = ArrayList<String>()
        for (line in stream.lineSequence().filter(String::isNotBlank)) {
            val event = runCatching { Json.parseToJsonElement(line).jsonObject }.getOrNull()
                ?: throw CodexFailure(CodexProblem.FAILED, "Codex printed a line that is not an event")
            val type = event["type"]?.jsonPrimitive?.contentOrNull
            if (type !in EVENTS) throw CodexFailure(CodexProblem.FAILED, "Codex printed an unexpected event")
            when (type) {
                "thread.started" -> thread = event["thread_id"]?.jsonPrimitive?.contentOrNull?.takeIf { THREAD.matches(it) }
                "turn.failed" -> throw classify((event["error"] as? JsonObject)?.get("message")?.jsonPrimitive?.contentOrNull.orEmpty())
                "error" -> throw classify(event["message"]?.jsonPrimitive?.contentOrNull.orEmpty())
                "turn.completed" -> completed = event
                "item.started", "item.updated", "item.completed" -> {
                    val item = event["item"] as? JsonObject ?: throw CodexFailure(CodexProblem.FAILED, "an item without a body")
                    when ((item["type"] ?: item["item_type"])?.jsonPrimitive?.contentOrNull) {
                        "error" -> throw classify(item["message"]?.jsonPrimitive?.contentOrNull.orEmpty())
                        "agent_message" -> if (type == "item.completed") message = item["text"]?.jsonPrimitive?.contentOrNull
                        "reasoning" -> Unit
                        "mcp_tool_call" -> {
                            val server = item["server"]?.jsonPrimitive?.contentOrNull
                            val tool = item["tool"]?.jsonPrimitive?.contentOrNull
                            if (server != TurnTools.SERVER || tool !in TurnTools.NAMES)
                                throw CodexFailure(CodexProblem.TOOL, "Codex called a tool outside WordPerch's turn tools")
                            if (type == "item.started") calls += tool!!
                        }
                        else -> throw CodexFailure(CodexProblem.TOOL, "Codex used something other than a reply or WordPerch's tools")
                    }
                }
            }
        }
        val usage = completed?.get("usage") as? JsonObject ?: throw CodexFailure(CodexProblem.FAILED, "the turn did not complete")
        val text = message?.takeIf { it.isNotBlank() } ?: throw CodexFailure(CodexProblem.FAILED, "the turn had no answer")
        return Turn(text, calls, thread, usage["input_tokens"]?.jsonPrimitive?.longOrNull, usage["output_tokens"]?.jsonPrimitive?.longOrNull)
    }
}
