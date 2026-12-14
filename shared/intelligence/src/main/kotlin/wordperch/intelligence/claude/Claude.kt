package wordperch.intelligence.claude

import java.io.InputStream
import java.io.RandomAccessFile
import java.net.URI
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermission
import java.security.MessageDigest
import java.util.concurrent.CompletableFuture
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference
import kotlinx.serialization.json.*
import wordperch.intelligence.PassagePlan

/*
 * One reader's own Claude plan, through Anthropic's unmodified Claude binary (#69).
 * Every reader has a separate Claude configuration directory that WordPerch creates and never reads.
 * Sign-in and sign-out are Claude's own `claude auth login` and `claude auth logout`. WordPerch may pass the
 * reader's one-time code to that reader's own login process, and never reads, stores or logs a credential.
 * Reader-facing copy says "Claude". See docs/v2.0/intelligence/providers.md#claude-subscription.
 *
 * Where the program runs is one seam, [ClaudeRuntime]. [HostClaude] starts the verified binary as a host process with a
 * profile directory. A managed container (#154) implements the same contract with an image built from Anthropic's
 * installer and one reader's volume. The session, sign-in, Explain and answer checks do not change.
 */

/** Reader-facing wording. Anthropic's terms forbid presenting this as Claude Code. */
object ClaudeCopy {
    const val explain = "Explain with Claude"
    const val payer = "Uses your Claude plan"
    const val signIn = "Sign in to Claude"
    const val signOut = "Sign out of Claude"
}

/**
 * Declared metadata for the future provider-plugin contract (#96): typed tasks, structured output that cites the
 * passage, and what consent and approval screens must show. Only Explain is qualified.
 */
object ClaudeRoute {
    const val provider = "Claude"
    const val destination = "anthropic"
    const val payer = "claude-plan"
    val tasks = setOf("explain")
    /** `meaning` plus `evidence`, an exact substring of the approved passage that core maps to its quote. */
    val output = listOf("meaning", "evidence")
    const val cost = "Counts against the reader's own Claude plan limits. WordPerch charges nothing."
    const val dataHandling = "Only the approved passage goes to Anthropic, under the reader's own Claude plan terms and settings."
    const val licensing = "Runs the reader's or operator's own installation of Anthropic's Claude program. WordPerch does not redistribute it."
    const val signIn = "Claude's own sign-in on claude.ai. WordPerch passes Claude's one-time code to Claude once and never keeps it."
}

enum class ClaudeProblem { BINARY, PROFILE, SIGNED_OUT, ACCOUNT, SIGN_IN, ISOLATION, MODEL, RESPONSE, EVIDENCE, CANCELLED, TIMEOUT }

/** Carries a category only. No output, account detail, code or path can become a diagnostic. */
class ClaudeFailure(val problem: ClaudeProblem) : Exception(problem.name)

// ---- Which binary ---------------------------------------------------------------------------------------------

/**
 * Anthropic's published SHA-256 of each qualified build, copied from
 * `https://downloads.claude.ai/claude-code-releases/<version>/manifest.json`. A new version is added only after it
 * passes the isolation and canary checks again.
 */
object AnthropicBuilds {
    val linuxX64: Map<String, String> = mapOf(
        "2.1.337" to "e102f5752019657477a0f39f9c8eed2bab7bf99e6adbbe4be10f939a8990e282",
    )
}

/** Why a candidate is not Anthropic's unmodified, qualified binary. The text is safe to show a reader. */
enum class BinaryRefusal(val reason: String) {
    MISSING("No Claude installation was found there."),
    NOT_A_FILE("That location is not a program file."),
    SHARED_WRITE("Other accounts on this computer can change that file."),
    WRAPPER("That is a launcher script that wraps Claude, not Anthropic's Claude program. Package managers such as Nix do this."),
    PATCHED("That Claude program was changed after Anthropic published it. Its loader was rewritten, as Nix packages do."),
    UNKNOWN("That build doesn't match any Claude version Anthropic published that WordPerch has checked."),
}

class ClaudeBinaryRefused(val refusal: BinaryRefusal) : Exception(refusal.name)

/** A verified official binary. The digest is checked on the resolved file, which is then run by that path. */
class ClaudeInstall private constructor(val binary: Path, val version: String) {
    override fun toString() = "ClaudeInstall($version)"

    companion object {
        private val loaders = setOf("/lib64/ld-linux-x86-64.so.2", "/lib/ld-linux-aarch64.so.1")

        fun verify(candidate: Path, published: Map<String, String> = AnthropicBuilds.linuxX64): ClaudeInstall {
            val real = try { candidate.toRealPath() } catch (_: Exception) { throw ClaudeBinaryRefused(BinaryRefusal.MISSING) }
            if (!Files.isRegularFile(real, LinkOption.NOFOLLOW_LINKS) || !Files.isExecutable(real))
                throw ClaudeBinaryRefused(BinaryRefusal.NOT_A_FILE)
            val mode = Files.getPosixFilePermissions(real)
            if (PosixFilePermission.GROUP_WRITE in mode || PosixFilePermission.OTHERS_WRITE in mode)
                throw ClaudeBinaryRefused(BinaryRefusal.SHARED_WRITE)
            val digest = MessageDigest.getInstance("SHA-256")
            Files.newInputStream(real).use { stream ->
                val buffer = ByteArray(1 shl 20)
                while (true) { val n = stream.read(buffer); if (n < 0) break; digest.update(buffer, 0, n) }
            }
            val hex = digest.digest().joinToString("") { "%02x".format(it) }
            published.entries.singleOrNull { it.value == hex }?.let { return ClaudeInstall(real, it.key) }
            val head = Files.newInputStream(real).use { it.readNBytes(4) }
            throw ClaudeBinaryRefused(when {
                head.size >= 2 && head[0] == '#'.code.toByte() && head[1] == '!'.code.toByte() -> BinaryRefusal.WRAPPER
                interpreter(real)?.let { it !in loaders } == true -> BinaryRefusal.PATCHED
                else -> BinaryRefusal.UNKNOWN
            })
        }

        /** The ELF program interpreter, or null if the file is not a 64-bit little-endian ELF with one. */
        internal fun interpreter(file: Path): String? = runCatching {
            RandomAccessFile(file.toFile(), "r").use { f ->
                val ident = ByteArray(6).also { f.readFully(it) }
                if (!(ident[0] == 0x7f.toByte() && ident[1] == 'E'.code.toByte() && ident[2] == 'L'.code.toByte() &&
                        ident[3] == 'F'.code.toByte() && ident[4] == 2.toByte() && ident[5] == 1.toByte())) return null
                fun long(at: Long): Long { f.seek(at); return java.lang.Long.reverseBytes(f.readLong()) }
                fun short(at: Long): Int { f.seek(at); return java.lang.Short.reverseBytes(f.readShort()).toInt() and 0xffff }
                val table = long(0x20)
                val size = short(0x36)
                val count = short(0x38)
                for (i in 0 until count.coerceAtMost(64)) {
                    val entry = table + i.toLong() * size
                    f.seek(entry)
                    if (Integer.reverseBytes(f.readInt()) != 3) continue
                    val offset = long(entry + 8)
                    val length = long(entry + 0x20).toInt().coerceIn(0, 4096)
                    val bytes = ByteArray(length).also { f.seek(offset); f.readFully(it) }
                    return bytes.decodeToString().trimEnd('\u0000')
                }
                null
            }
        }.getOrNull()
    }
}

/**
 * The single seam for finding Claude. A harness manager supplies [managed] (an install WordPerch keeps up to
 * date). A reader or operator may instead choose an existing installation with [chosen]. A refused choice never
 * falls back silently to another binary.
 */
class ClaudeBinaries(
    val managed: Path?,
    val chosen: Path? = null,
    private val published: Map<String, String> = AnthropicBuilds.linuxX64,
) {
    fun resolve(): ClaudeInstall = ClaudeInstall.verify(chosen ?: managed ?: throw ClaudeBinaryRefused(BinaryRefusal.MISSING), published)

    companion object {
        /** Where Anthropic's own installer links the current version for a user. */
        fun nativeInstall(home: Path): Path = home.resolve(".local/bin/claude")
    }
}

// ---- Whose account ---------------------------------------------------------------------------------------------

/** A WordPerch-owned Claude configuration directory for one reader. Never the ambient one. Its files are not opened. */
class ClaudeProfile(val directory: Path) {
    init {
        guarded(ClaudeProblem.PROFILE) {
            require(directory.isAbsolute && !Files.isSymbolicLink(directory) && Files.isDirectory(directory, LinkOption.NOFOLLOW_LINKS))
            require(Files.getPosixFilePermissions(directory, LinkOption.NOFOLLOW_LINKS) == setOf(
                PosixFilePermission.OWNER_READ, PosixFilePermission.OWNER_WRITE, PosixFilePermission.OWNER_EXECUTE))
            require(Files.getOwner(directory, LinkOption.NOFOLLOW_LINKS).name == System.getProperty("user.name"))
            val home = Path.of(System.getProperty("user.home")).toAbsolutePath().normalize()
            require(directory.normalize() != home && directory.normalize() != home.resolve(".claude"))
        }
    }
    override fun toString() = "ClaudeProfile(redacted)"
}

enum class ClaudeModel(val alias: String, val family: String) { HAIKU("haiku", "haiku"), SONNET("sonnet", "sonnet") }

enum class ClaudeAccount { SIGNED_OUT, PLAN, OTHER }

/** The fixed process boundary. Nothing a device or model sends can change a flag, path or variable. */
object ClaudeProcess {
    private val schema = buildJsonObject {
        put("type", "object")
        putJsonObject("properties") {
            putJsonObject("meaning") { put("type", "string"); put("minLength", 12); put("maxLength", 320) }
            putJsonObject("evidence") { put("type", "string"); put("minLength", 4); put("maxLength", 120) }
        }
        putJsonArray("required") { add("meaning"); add("evidence") }
        put("additionalProperties", false)
    }.toString()

    /** No inherited variable: no API key, token, proxy, alternate endpoint, cloud provider, browser or ambient profile. */
    fun environment(profile: ClaudeProfile, home: Path, temporary: Path, empty: Path): Map<String, String> = mapOf(
        "HOME" to home.toString(),
        "CLAUDE_CONFIG_DIR" to profile.directory.toString(),
        "TMPDIR" to temporary.toString(),
        "PATH" to empty.toString(),
        "LANG" to "C.UTF-8",
        "DISABLE_AUTOUPDATER" to "1",
        "CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC" to "1",
    )

    /** Every customization source off: built-in tools, MCP, hooks, skills and commands, settings files, memory. */
    fun explainArguments(model: ClaudeModel): List<String> = listOf(
        "--print", "--input-format", "text", "--output-format", "stream-json", "--verbose",
        "--tools", "", "--strict-mcp-config", "--mcp-config", """{"mcpServers":{}}""",
        "--setting-sources", "", "--settings", """{"disableAllHooks":true}""",
        "--safe-mode", "--disable-slash-commands", "--no-session-persistence", "--no-chrome",
        "--permission-mode", "dontAsk", "--permission-prompts", "none",
        "--model", model.alias, "--effort", "low",
        "--system-prompt", PassagePlan.instructions, "--json-schema", schema,
    )

    val statusArguments = listOf("auth", "status", "--json")
    val signInArguments = listOf("auth", "login", "--claudeai")
    val signOutArguments = listOf("auth", "logout")
}

/** One started Claude program. [workingDirectory] is its folder as Claude itself will report it. [close] cleans up. */
class ClaudeRun(val process: Process, val workingDirectory: String, private val release: () -> Unit = {}) : AutoCloseable {
    override fun close() { stop(process); release() }
}

/**
 * Where one reader's Claude runs. Every implementation starts the qualified, unmodified program with Claude's own
 * [arguments][ClaudeProcess] (never a program path), in a new empty working folder, with only this reader's profile
 * and nothing inherited. A runtime is bound to one reader's profile when it is made and never switches.
 */
interface ClaudeRuntime {
    /** The qualified version this runtime starts, checked against the session's own report. */
    val version: String
    fun start(arguments: List<String>): ClaudeRun
}

typealias ClaudeLauncher = (List<String>, Map<String, String>, Path) -> Process

/** The verified binary as a host process, with a profile directory and a fresh scratch folder per run. */
class HostClaude(
    private val install: ClaudeInstall,
    private val profile: ClaudeProfile,
    private val launch: ClaudeLauncher = ::startProcess,
) : ClaudeRuntime {
    override val version get() = install.version
    override fun toString() = "HostClaude(redacted)"

    override fun start(arguments: List<String>): ClaudeRun {
        val root = Files.createTempDirectory("wordperch-claude-")
        val clean = { root.toFile().deleteRecursively(); Unit }
        try {
            val home = Files.createDirectory(root.resolve("home"))
            val work = Files.createDirectory(root.resolve("work"))
            val temporary = Files.createDirectory(root.resolve("tmp"))
            val empty = Files.createDirectory(root.resolve("bin"))
            val env = ClaudeProcess.environment(profile, home, temporary, empty)
            return ClaudeRun(launch(listOf(install.binary.toString()) + arguments, env, work), work.toRealPath().toString(), clean)
        } catch (failure: Exception) {
            clean()
            throw failure
        }
    }

    companion object {
        fun startProcess(command: List<String>, env: Map<String, String>, work: Path): Process {
            val builder = ProcessBuilder(command).directory(work.toFile())
            builder.environment().clear()
            builder.environment().putAll(env)
            return builder.start()
        }
    }
}

/** Every Claude program for one reader, each run separate. */
class ClaudeSession(private val runtime: ClaudeRuntime) {
    constructor(install: ClaudeInstall, profile: ClaudeProfile, launch: ClaudeLauncher = HostClaude::startProcess) :
        this(HostClaude(install, profile, launch))

    override fun toString() = "ClaudeSession(redacted)"

    /** Account category only. The status output may name the account, so nothing else leaves this function. */
    fun account(): ClaudeAccount {
        val (reply, _) = Run(runtime, null).exec(ClaudeProcess.statusArguments, null, 20)
        val status = guarded(ClaudeProblem.ACCOUNT) { Json.parseToJsonElement(reply).jsonObject }
        val loggedIn = status["loggedIn"]?.jsonPrimitive?.booleanOrNull == true
        val method = status["authMethod"]?.jsonPrimitive?.contentOrNull
        val provider = status["apiProvider"]?.jsonPrimitive?.contentOrNull
        return when {
            !loggedIn -> ClaudeAccount.SIGNED_OUT
            method == "claude.ai" && provider == "firstParty" -> ClaudeAccount.PLAN
            else -> ClaudeAccount.OTHER
        }
    }

    /** Claude's own sign-out, then a fresh status check. Anything but signed out is unconfirmed. */
    fun signOut(): ClaudeAccount {
        Run(runtime, null).exec(ClaudeProcess.signOutArguments, null, 30)
        return account()
    }

    /** Starts Claude's own `claude auth login`. See [ClaudeSignIn]. */
    fun beginSignIn(seconds: Long = 20): ClaudeSignIn = ClaudeSignIn.start(this, runtime, seconds)

    /** One explanation request. Each call is a separate process. */
    fun explain(model: ClaudeModel = ClaudeModel.HAIKU, deadlineSeconds: Long = 90,
                transcript: ((String) -> Unit)? = null): ClaudeExplain =
        ClaudeExplain(this, runtime, model, deadlineSeconds, transcript)
}

/**
 * Anthropic's own sign-in without a terminal. Claude prints its authorization address, which the reader opens on
 * their own device. Claude's page then shows a one-time code, which the reader enters on that device and WordPerch
 * passes once to this process's standard input. The address and code are never stored or logged.
 */
class ClaudeSignIn private constructor(
    private val session: ClaudeSession,
    private val run: ClaudeRun,
    val authorizeUrl: String,
) {
    private val used = AtomicBoolean()
    override fun toString() = "ClaudeSignIn(redacted)"

    fun submit(code: String, seconds: Long = 60): ClaudeAccount {
        try {
            val process = run.process
            if (!used.compareAndSet(false, true) || !process.isAlive) throw ClaudeFailure(ClaudeProblem.SIGN_IN)
            if (!validCode(code)) throw ClaudeFailure(ClaudeProblem.SIGN_IN)
            guarded(ClaudeProblem.SIGN_IN) {
                process.outputStream.use { it.write((code + "\n").encodeToByteArray()); it.flush() }
            }
            if (!process.waitFor(seconds, TimeUnit.SECONDS)) throw ClaudeFailure(ClaudeProblem.TIMEOUT)
        } finally {
            close()
        }
        return session.account()
    }

    fun cancel() { used.set(true); close() }

    private fun close() = run.close()

    companion object {
        /** Anthropic's code is letters, digits and a few URL-safe marks. Nothing else reaches the process. */
        fun validCode(code: String) = code.length in 8..512 && code.all { it.isLetterOrDigit() && it.code < 128 || it in "-_.~#" }

        /** Only Anthropic's authorization page on claude.ai. */
        fun validAuthorizeUrl(text: String): Boolean = runCatching {
            val uri = URI(text)
            text.length <= 4096 && uri.scheme == "https" && uri.host == "claude.ai" && uri.port == -1 &&
                uri.rawUserInfo == null && uri.rawFragment == null && uri.rawPath == "/oauth/authorize" &&
                !uri.rawQuery.isNullOrEmpty() && text.none { it.isWhitespace() || it.isISOControl() }
        }.getOrDefault(false)

        internal fun start(session: ClaudeSession, runtime: ClaudeRuntime, seconds: Long): ClaudeSignIn {
            val run = try { runtime.start(ClaudeProcess.signInArguments) } catch (_: Exception) {
                throw ClaudeFailure(ClaudeProblem.BINARY)
            }
            val process = run.process
            val found = LinkedBlockingQueue<String>(1)
            // Keep draining so the process never blocks. Only the first valid authorization line is kept.
            Thread {
                runCatching {
                    process.inputStream.bufferedReader().use { reader ->
                        var total = 0
                        while (true) {
                            val line = reader.readLine() ?: break
                            total += line.length
                            if (total > 1 shl 20) break
                            val candidate = line.trim().substringAfterLast(' ')
                            if (found.isEmpty() && validAuthorizeUrl(candidate)) found.offer(candidate)
                        }
                    }
                }
            }.apply { isDaemon = true; start() }
            Thread { runCatching { process.errorStream.use { it.transferTo(java.io.OutputStream.nullOutputStream()) } } }
                .apply { isDaemon = true; start() }
            val url = found.poll(seconds, TimeUnit.SECONDS)
            if (url == null) {
                run.close()
                throw ClaudeFailure(ClaudeProblem.SIGN_IN)
            }
            return ClaudeSignIn(session, run, url)
        }
    }
}

/** One reader request in one empty temporary directory. Cancel stops the whole process tree. Runs once. */
class ClaudeExplain internal constructor(
    private val session: ClaudeSession,
    private val runtime: ClaudeRuntime,
    private val model: ClaudeModel,
    private val deadlineSeconds: Long,
    /** Lab only: the raw event stream for canary checks. It holds model text, never account data. */
    private val transcript: ((String) -> Unit)?,
) {
    private val cancelled = AtomicBoolean()
    private val consumed = AtomicBoolean()
    private val run = Run(runtime, cancelled)
    override fun toString() = "ClaudeExplain(redacted)"

    fun cancel() {
        cancelled.set(true)
        run.cancel()
    }

    /** Returns the validated structured answer for one approved passage, sent on standard input. */
    fun run(passage: String): PassagePlan.Answer {
        if (!consumed.compareAndSet(false, true) || cancelled.get()) throw ClaudeFailure(ClaudeProblem.CANCELLED)
        when (session.account()) {
            ClaudeAccount.PLAN -> Unit
            ClaudeAccount.SIGNED_OUT -> throw ClaudeFailure(ClaudeProblem.SIGNED_OUT)
            ClaudeAccount.OTHER -> throw ClaudeFailure(ClaudeProblem.ACCOUNT)
        }
        val (output, work) = run.exec(ClaudeProcess.explainArguments(model), passage, deadlineSeconds)
        transcript?.invoke(output)
        return claudeAnswer(output, passage, runtime.version, model, work)
    }
}

/** A single bounded process run with cancellation of the whole tree. */
private class Run(private val runtime: ClaudeRuntime, private val cancelled: AtomicBoolean?) {
    private val running = AtomicReference<Process?>()

    fun cancel() { running.get()?.let(::stop) }

    /** Returns the bounded output and the working folder as Claude reports it. */
    fun exec(arguments: List<String>, input: String?, seconds: Long): Pair<String, String> {
        if (cancelled?.get() == true) throw ClaudeFailure(ClaudeProblem.CANCELLED)
        val started = guarded(ClaudeProblem.BINARY) { runtime.start(arguments) }
        val process = started.process
        running.set(process)
        try {
            if (cancelled?.get() == true) throw ClaudeFailure(ClaudeProblem.CANCELLED)
            val output = CompletableFuture.supplyAsync { bounded(process.inputStream) }
            CompletableFuture.runAsync { runCatching { process.errorStream.use { it.transferTo(java.io.OutputStream.nullOutputStream()) } } }
            runCatching { process.outputStream.use { stream -> input?.let { stream.write(it.encodeToByteArray()) } } }
            if (!process.waitFor(seconds, TimeUnit.SECONDS)) {
                stop(process)
                throw ClaudeFailure(if (cancelled?.get() == true) ClaudeProblem.CANCELLED else ClaudeProblem.TIMEOUT)
            }
            if (cancelled?.get() == true) throw ClaudeFailure(ClaudeProblem.CANCELLED)
            return guarded(ClaudeProblem.RESPONSE) { output.get(5, TimeUnit.SECONDS) } to started.workingDirectory
        } finally {
            started.close()
            running.set(null)
        }
    }

    private fun bounded(stream: InputStream): String = stream.use {
        val bytes = it.readNBytes(LIMIT + 1)
        if (bytes.size > LIMIT) throw ClaudeFailure(ClaudeProblem.RESPONSE)
        bytes.decodeToString(throwOnInvalidSequence = true)
    }

    companion object { const val LIMIT = 1 shl 20 }
}

private fun stop(process: Process) {
    process.descendants().forEach { it.destroyForcibly() }
    process.destroyForcibly()
}

/**
 * Validates the whole event stream before anything is shown. The session must have had no tool except the
 * structured-output channel, no MCP server, skill or command, only built-in plugins, no API key and the qualified build.
 */
fun claudeAnswer(stream: String, passage: String, version: String, model: ClaudeModel, workingDirectory: String): PassagePlan.Answer {
    var initialized = false
    var session: String? = null
    var actual: String? = null
    var answer: PassagePlan.Answer? = null
    val structured = mutableSetOf<String>()
    for (line in stream.lineSequence().filter { it.isNotBlank() }) {
        if (answer != null) throw ClaudeFailure(ClaudeProblem.RESPONSE)
        val event = guarded(ClaudeProblem.RESPONSE) { Json.parseToJsonElement(line).jsonObject }
        val type = event.text("type")
        // 2.1.337 sends a display-only system frame before init. Nothing else may precede it.
        if (type != "system") {
            if (!initialized) throw ClaudeFailure(ClaudeProblem.ISOLATION)
            if (event.text("session_id") != session) throw ClaudeFailure(ClaudeProblem.RESPONSE)
        }
        when (type) {
            "system" -> when (val subtype = event.text("subtype")) {
                "init" -> {
                    if (initialized) throw ClaudeFailure(ClaudeProblem.RESPONSE)
                    isolated(event, version, workingDirectory)
                    session = event.text("session_id")?.takeIf { it.isNotBlank() } ?: throw ClaudeFailure(ClaudeProblem.RESPONSE)
                    actual = event.text("model")
                    if (actual == null || !actual.startsWith("claude-") || model.family !in actual)
                        throw ClaudeFailure(ClaudeProblem.MODEL)
                    initialized = true
                }
                // Display-only status frames. Anything about hooks, tools, plugins or files is refused.
                else -> if (subtype == null || listOf("hook", "tool", "plugin", "mcp", "file", "permission").any { it in subtype })
                    throw ClaudeFailure(ClaudeProblem.ISOLATION)
            }
            "assistant" -> {
                val message = event.getValue("message").jsonObject
                if (message.text("model") == "<synthetic>") throw ClaudeFailure(ClaudeProblem.SIGNED_OUT)
                if (message.text("model") != actual) throw ClaudeFailure(ClaudeProblem.MODEL)
                for (part in message["content"]?.jsonArray.orEmpty().map { it.jsonObject }) when (part.text("type")) {
                    "text", "thinking", "redacted_thinking" -> Unit
                    "tool_use" -> {
                        if (part.text("name") != "StructuredOutput") throw ClaudeFailure(ClaudeProblem.ISOLATION)
                        structured += part.text("id") ?: throw ClaudeFailure(ClaudeProblem.RESPONSE)
                    }
                    else -> throw ClaudeFailure(ClaudeProblem.ISOLATION)
                }
            }
            "user" -> {
                // Only the acknowledgment of a structured answer may come back into the conversation.
                val parts = event.getValue("message").jsonObject["content"]?.jsonArray.orEmpty().map { it.jsonObject }
                if (parts.isEmpty() || parts.any { it.text("type") != "tool_result" || it.text("tool_use_id") !in structured })
                    throw ClaudeFailure(ClaudeProblem.ISOLATION)
            }
            "rate_limit_event" -> Unit
            "result" -> {
                if (event.text("subtype") != "success" || event["is_error"]?.jsonPrimitive?.booleanOrNull != false)
                    throw ClaudeFailure(ClaudeProblem.RESPONSE)
                if (event["permission_denials"]?.jsonArray?.isNotEmpty() == true) throw ClaudeFailure(ClaudeProblem.ISOLATION)
                val output = event["structured_output"] as? JsonObject ?: throw ClaudeFailure(ClaudeProblem.EVIDENCE)
                answer = PassagePlan.answer(output.toString(), passage) ?: throw ClaudeFailure(ClaudeProblem.EVIDENCE)
            }
            else -> throw ClaudeFailure(ClaudeProblem.ISOLATION)
        }
    }
    return answer ?: throw ClaudeFailure(ClaudeProblem.RESPONSE)
}

private fun isolated(init: JsonObject, version: String, workingDirectory: String) {
    fun list(name: String) = init[name]?.jsonArray?.map { it.jsonPrimitive.content } ?: throw ClaudeFailure(ClaudeProblem.ISOLATION)
    val ok = init.text("claude_code_version") == version &&
        list("tools") == listOf("StructuredOutput") && list("slash_commands").isEmpty() && list("skills").isEmpty() &&
        (init["mcp_servers"] as? JsonArray)?.isEmpty() == true &&
        init.text("apiKeySource") == "none" && init.text("permissionMode") == "dontAsk" &&
        init.text("cwd") == workingDirectory && (init["additional_directories"] as? JsonArray).isNullOrEmpty() &&
        // Anthropic's built-in plugins only. No plugin from a directory, URL or marketplace.
        init["plugins"]?.jsonArray?.all { (it as? JsonObject)?.text("path") == "builtin" } != false
    if (!ok) throw ClaudeFailure(ClaudeProblem.ISOLATION)
}

private fun JsonObject.text(name: String) = (this[name] as? JsonPrimitive)?.takeIf { it.isString }?.content

private inline fun <T> guarded(problem: ClaudeProblem, action: () -> T): T = try {
    action()
} catch (failure: ClaudeFailure) {
    throw failure
} catch (_: Exception) {
    throw ClaudeFailure(problem)
}
