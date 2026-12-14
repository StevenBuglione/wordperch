package wordperch.intelligence.claude

import java.io.InputStream
import wordperch.intelligence.sandbox.CredentialsOutcome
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
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EgressPolicy
import wordperch.intelligence.sandbox.EngineFailure
import wordperch.intelligence.sandbox.ImageLayout
import wordperch.intelligence.sandbox.SandboxNetwork
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.RuntimeStatus
import wordperch.intelligence.sandbox.SandboxRun
import wordperch.intelligence.sandbox.TarEntry
import wordperch.intelligence.sandbox.TurnTools
import wordperch.intelligence.PassagePlan

/*
 * One reader's own Claude plan, through Anthropic's unmodified Claude binary (#69).
 * Every reader has a separate Claude configuration directory that WordPerch creates and never reads.
 * Sign-in and sign-out are Claude's own `claude auth login` and `claude auth logout`. WordPerch may pass the
 * reader's one-time code to that reader's own login process, and never reads, stores or logs a credential.
 * Reader-facing copy says "Claude". See docs/v2.0/intelligence/providers.md#claude-subscription.
 *
 * Claude runs only in WordPerch's agent sandbox (#154, `wordperch.intelligence.sandbox`): a Podman or Docker container
 * with a read-only root filesystem, no capabilities, only this reader's volume and no route out except the egress
 * proxy, which admits only Anthropic's hosts. [ContainerClaude] is the only [ClaudeRuntime], and a [ClaudeRun] can be
 * made only here, so no caller can start the binary as a host process. Images built from recipes (#177) replace the
 * locally built [ClaudeImage] without changing the session, sign-in or answer checks.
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

enum class ClaudeProblem { BINARY, SANDBOX, PROFILE, SIGNED_OUT, ACCOUNT, SIGN_IN, ISOLATION, MODEL, RESPONSE, EVIDENCE, CANCELLED, TIMEOUT }

/** Carries a category only. No output, account detail, code or path can become a diagnostic. */
/**
 * [detail] says what went wrong in words safe to show an operator: an exit code, a timeout or Claude's own error
 * line with long tokens removed. It never holds a code, a token or an address.
 */
class ClaudeFailure(val problem: ClaudeProblem, val detail: String? = null) : Exception(problem.name)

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
class ClaudeInstall private constructor(val binary: Path, val version: String, val sha256: String) {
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
            published.entries.singleOrNull { it.value == hex }?.let { return ClaudeInstall(real, it.key, hex) }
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

    /**
     * Inside the container. Nothing is inherited: no API key, token, alternate endpoint, cloud provider or browser.
     * The sandbox adds `HTTPS_PROXY`, pointing at the egress proxy.
     */
    val environment: Map<String, String> = linkedMapOf(
        "HOME" to "/tmp",
        "CLAUDE_CONFIG_DIR" to "/profile",
        "TMPDIR" to "/tmp",
        "PATH" to "/var/empty",
        "LANG" to "C.UTF-8",
        "LD_LIBRARY_PATH" to "/lib",
        "SSL_CERT_FILE" to "/etc/ssl/certs/ca-certificates.crt",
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

    /**
     * One chat turn (#215): as [explainArguments], but with WordPerch's MCP server for this turn as the only server and
     * its tools as the only ones allowed. Built-in tools stay off (`--tools ""`), and `dontAsk` refuses anything else.
     * The turn's token goes only in that server's header.
     */
    fun turnArguments(model: ClaudeModel, tools: TurnTools, instructions: String): List<String> {
        require(instructions.isNotBlank() && instructions.length <= 20_000) { "instructions" }
        val servers = buildJsonObject {
            putJsonObject("mcpServers") {
                putJsonObject(TurnTools.SERVER) {
                    put("type", "http"); put("url", tools.url)
                    putJsonObject("headers") { put("Authorization", tools.bearer) }
                }
            }
        }
        return listOf(
            "--print", "--input-format", "text", "--output-format", "stream-json", "--verbose",
            "--tools", "", "--strict-mcp-config", "--mcp-config", servers.toString(),
            "--allowedTools", turnTools.joinToString(","),
            "--setting-sources", "", "--settings", """{"disableAllHooks":true}""",
            "--disable-slash-commands", "--no-session-persistence", "--no-chrome",
            "--permission-mode", "dontAsk", "--permission-prompts", "none",
            "--model", model.alias, "--effort", "low",
            "--system-prompt", instructions,
        )
    }

    /** The names Claude gives WordPerch's turn tools: `mcp__<server>__<tool>`. */
    val turnTools: List<String> = TurnTools.NAMES.map { "mcp__${TurnTools.SERVER}__$it" }

    val statusArguments = listOf("auth", "status", "--json")
    val signInArguments = listOf("auth", "login", "--claudeai")
    val signOutArguments = listOf("auth", "logout")
}

/** One started Claude program. [workingDirectory] is its folder as Claude itself will report it. Made only here. */
class ClaudeRun internal constructor(
    val process: Process,
    val workingDirectory: String,
    private val release: () -> Unit,
) : AutoCloseable {
    private val closed = AtomicBoolean()
    override fun close() {
        if (!closed.compareAndSet(false, true)) return
        stop(process)
        release()
    }
}

/**
 * Where one reader's Claude runs. Each run starts the qualified, unmodified program with Claude's own
 * [arguments][ClaudeProcess] (never a program path), in a new empty working folder, with only this reader's profile.
 * [ContainerClaude] is the only implementation that can start anything: [ClaudeRun] has no public constructor.
 */
interface ClaudeRuntime {
    /** The qualified version this runtime starts, checked against the session's own report. */
    val version: String
    fun start(arguments: List<String>): ClaudeRun
    /** A chat turn's run, which reaches WordPerch's tools for that turn directly at [tools]' address (#215). */
    fun start(arguments: List<String>, tools: TurnTools): ClaudeRun =
        throw ClaudeFailure(ClaudeProblem.SANDBOX, "This Claude can't reach WordPerch's tools")
}

/**
 * Claude's containers on WordPerch's agent runtime (#154). Each run is a new `AGENT` container from [image] with this
 * reader's volume at `/profile`, on Claude's internal network, with the egress proxy at [proxy] as its only way out.
 * The runtime's gate and read-back hold every sandbox setting; there is no other way to start the program. [image]
 * must carry the digest of the verified binary that is asked to run, so a different or changed binary is refused.
 * [prepareImage] is a local image with `/bin/sh` for the volume's one-time ownership step. A rootful engine runs only
 * when discovery allowed it, and then [warning] must be shown.
 */
class ClaudeContainers(
    private val runtime: AgentRuntime,
    val image: String,
    private val prepareImage: String,
    /** What became of each refreshed sign-in, with the reason for a refusal. Never the file. */
    private val credentials: (CredentialsOutcome, String?) -> Unit = { _, _ -> },
    private val proxy: () -> String,
) {
    init {
        guarded(ClaudeProblem.SANDBOX) { require(IMAGE_ID.matches(image) && IMAGE_ID.matches(prepareImage)) }
    }

    override fun toString() = "ClaudeContainers"

    /** Null on a rootless engine. Otherwise what a lab or settings screen must show before Claude runs. */
    val warning: String? get() = runCatching { runtime.ready().warning }.getOrNull()

    fun hasVolume(reader: String) = sandboxed { runtime.hasVolume(PROVIDER, reader) }
    fun volume(reader: String): String = sandboxed { runtime.volume(PROVIDER, reader, prepareImage) }
    fun removeVolume(reader: String) = sandboxed { runtime.removeVolume(PROVIDER, reader) }

    /**
     * The exact container one run uses. Exposed for the lab's probe. Nothing here comes from a reader or the model.
     *
     * Only Claude's own sign-in and sign-out write the reader's volume. Every other run mounts it read-only and runs
     * Claude through the image's launcher on a copy of it that goes with the container (#175). [nonce] marks the
     * launcher's report of a refreshed sign-in, which only WordPerch reads.
     */
    fun sandboxRun(volume: String, arguments: List<String>, nonce: String = newNonce(), direct: List<String> = emptyList()): SandboxRun = sandboxed {
        // A chat turn's tools (#215) are reached directly on the internal network; everything else goes through the proxy.
        val network = SandboxNetwork.Internal(runtime.internalNetwork(PROVIDER), proxy(), direct)
        if (writes(arguments)) SandboxRun(SandboxRole.AGENT, image, arguments, entrypoint = listOf(ClaudeImage.BINARY),
            environment = ClaudeProcess.environment, volume = volume, network = network,
            memoryMiB = 2048, processes = 256, provider = PROVIDER)
        else SandboxRun(SandboxRole.AGENT, image, arguments, entrypoint = listOf(ClaudeImage.LAUNCH, "run"),
            environment = ClaudeProcess.environment + (NONCE to nonce), volume = volume, volumeReadOnly = true,
            network = network, memoryMiB = 2048, processes = 256, provider = PROVIDER)
    }

    /**
     * The program a verified recipe image holds (#175), by the [version] and [sha256] recorded when the image was
     * built (#177), with one reader's [volume]. Each run still checks the image's own label against [sha256].
     */
    fun recorded(version: String, sha256: String, volume: String): ClaudeRuntime = RecordedClaude(version, sha256, volume, this)

    internal fun start(sha256: String, volume: String, arguments: List<String>, direct: List<String> = emptyList()): ClaudeRun = sandboxed {
        val labels = runtime.labels(image)
        if (labels[ClaudeImage.LABEL] != sha256) throw ClaudeFailure(ClaudeProblem.SANDBOX, "The Claude image does not hold the verified program")
        if (writes(arguments)) {
            val process = runtime.start(sandboxRun(volume, arguments))
            return@sandboxed ClaudeRun(process, "/work") { process.destroy() }
        }
        if (labels[ClaudeImage.LAUNCH_LABEL] == null)
            throw ClaudeFailure(ClaudeProblem.SANDBOX, "This Claude image can't keep sign-ins read-only. Update it from Admin")
        val nonce = newNonce()
        val process = ReportingProcess(runtime.start(sandboxRun(volume, arguments, nonce, direct)), nonce) { report ->
            if (report != null) {
                val problem = report.problem()
                if (problem != null) credentials(CredentialsOutcome.REJECTED, problem)
                else credentials(writeBack(volume, report), null)
            }
        }
        ClaudeRun(process, "/work") { process.destroy() }
    }

    /**
     * Replaces the sign-in in [volume] with the report's, atomically and only if the volume still holds the file the
     * run started from (#175). Write-backs to one volume never overlap here, and the launcher's lock covers the rest.
     */
    private fun writeBack(volume: String, report: CredentialsReport): CredentialsOutcome =
        synchronized(locks.computeIfAbsent(volume) { Any() }) {
            runCatching {
                val process = runtime.start(SandboxRun(SandboxRole.AGENT, image, listOf("store", report.from),
                    entrypoint = listOf(ClaudeImage.LAUNCH), environment = mapOf("HOME" to "/tmp", "LANG" to "C.UTF-8"),
                    volume = volume, memoryMiB = 64, processes = 16, provider = PROVIDER))
                try {
                    java.util.concurrent.CompletableFuture.runAsync { runCatching { process.inputStream.transferTo(java.io.OutputStream.nullOutputStream()) } }
                    java.util.concurrent.CompletableFuture.runAsync { runCatching { process.errorStream.transferTo(java.io.OutputStream.nullOutputStream()) } }
                    process.outputStream.use { it.write(report.credentials.encodeToByteArray()) }
                    if (!process.waitFor(60, TimeUnit.SECONDS)) CredentialsOutcome.FAILED
                    else when (process.exitValue()) {
                        0 -> CredentialsOutcome.REFRESHED
                        STORE_CONFLICT -> CredentialsOutcome.DISCARDED
                        else -> CredentialsOutcome.FAILED
                    }
                } finally {
                    process.destroy()
                }
            }.getOrDefault(CredentialsOutcome.FAILED)
        }

    private inline fun <T> sandboxed(action: () -> T): T = try {
        action()
    } catch (failure: ClaudeFailure) {
        throw failure
    } catch (failure: SandboxRefused) {
        throw ClaudeFailure(ClaudeProblem.SANDBOX, failure.message)
    } catch (failure: EngineFailure) {
        throw ClaudeFailure(ClaudeProblem.SANDBOX, failure.message)
    }

    companion object {
        const val PROVIDER = "claude"
        /** Carries the launcher's report marker. Claude itself never sees it. */
        const val NONCE = "WORDPERCH_RESULT_NONCE"
        private const val STORE_CONFLICT = 3
        private val locks = java.util.concurrent.ConcurrentHashMap<String, Any>()
        private val random = java.security.SecureRandom()

        /** Only Claude's own sign-in and sign-out may write a reader's volume. */
        fun writes(arguments: List<String>) = arguments == ClaudeProcess.signInArguments || arguments == ClaudeProcess.signOutArguments

        private fun newNonce() = ByteArray(16).also(random::nextBytes).joinToString("") { "%02x".format(it) }
        /** Anthropic's sign-in and API hosts, as the recipe declares them. */
        val EGRESS = EgressPolicy(listOf("anthropic.com", "*.anthropic.com", "claude.ai", "*.claude.ai", "claude.com", "*.claude.com"))
        private val IMAGE_ID = Regex("sha256:[0-9a-f]{64}")
    }
}

/**
 * The local image Claude runs in until recipe images (#177): the verified, unmodified binary at [BINARY], the C
 * library it needs, a trust store and a user entry, built `FROM scratch` so nothing is downloaded. The binary's
 * digest is checked again on the bytes that go into the image and recorded as [LABEL].
 */
object ClaudeImage {
    const val BINARY = "/opt/claude/claude"
    const val LABEL = "dev.wordperch.claude.sha256"
    /** WordPerch's launcher (`tools/dev/opencode/claudelaunch`), which keeps the reader's volume read-only (#175). */
    const val LAUNCH = "/opt/claude/launch"
    const val LAUNCH_LABEL = "dev.wordperch.claude.launch.sha256"
    val LIBRARIES = listOf("libc.so.6", "libm.so.6", "libpthread.so.0", "libdl.so.2", "librt.so.1")

    /** [glibc] holds the loader and [LIBRARIES]; [trustStore] is a PEM bundle. Returns the image id. */
    fun build(runtime: AgentRuntime, install: ClaudeInstall, glibc: Path, trustStore: Path, launcher: ByteArray,
              binary: ByteArray = Files.readAllBytes(install.binary)): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(binary).joinToString("") { "%02x".format(it) }
        if (digest != install.sha256) throw ClaudeFailure(ClaudeProblem.BINARY, "The program changed after it was verified")
        val plan = layout(glibc, trustStore) { launcher }(binary)
        val tag = "localhost/wordperch-claude:${install.version}-${digest.take(16)}"
        // The harness labels let the owner's runtime status (#178) see Claude's installed version.
        return runtime.buildImage(tag, plan.files, plan.user, plan.entrypoint, plan.labels +
            mapOf(RuntimeStatus.PROGRAM_LABEL to ClaudeContainers.PROVIDER, RuntimeStatus.VERSION_LABEL to install.version))
    }

    /**
     * Claude's image around the unmodified program, for [RecipeImages] as well: [runtimeFiles], the program at
     * [BINARY], and its digest as [LABEL], which every run checks.
     */
    /** [launcher] is read only when the image is built, so a plan can exist before an engine is ready. */
    fun layout(glibc: Path, trustStore: Path, launcher: () -> ByteArray): (ByteArray) -> ImageLayout = { binary ->
        withLauncher(ImageLayout(runtimeFiles(glibc, trustStore) + TarEntry(BINARY.removePrefix("/"), binary, 0x1ed), listOf(BINARY),
            mapOf(LABEL to sha256(binary))), launcher())
    }

    /**
     * The launcher built with the server for the engine's architecture (`wordperch/agent/claudelaunch-linux-<arch>`,
     * beside the egress proxy). Refused when this server was built without it.
     */
    fun bundledLauncher(runtime: AgentRuntime, classLoader: ClassLoader = ClaudeImage::class.java.classLoader): ByteArray {
        val architecture = runtime.ready().facts.architecture
        if (architecture !in setOf("amd64", "arm64")) throw SandboxRefused("Claude's launcher is not built for $architecture engines")
        return classLoader.getResourceAsStream("wordperch/agent/claudelaunch-linux-$architecture")?.use { it.readBytes() }
            ?: throw SandboxRefused("This server was built without Claude's launcher")
    }

    /** [layout] plus the launcher at [LAUNCH], with its digest as [LAUNCH_LABEL]. */
    fun withLauncher(layout: ImageLayout, launcher: ByteArray) = layout.copy(
        files = layout.files + TarEntry(LAUNCH.removePrefix("/"), launcher, 0x1ed),
        labels = layout.labels + (LAUNCH_LABEL to sha256(launcher)),
    )

    private fun sha256(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    /** Everything but the program: folders, the loader and libraries, the trust store and the user entry. */
    fun runtimeFiles(glibc: Path, trustStore: Path): List<TarEntry> =
        listOf("lib", "lib64", "etc", "etc/ssl", "etc/ssl/certs", "opt", "opt/claude", "bin", "profile", "work", "tmp", "var", "var/empty")
            .map { TarEntry(it, null, if (it == "tmp") 0x3ff else 0x1ed) } +
            TarEntry("lib64/ld-linux-x86-64.so.2", Files.readAllBytes(glibc.resolve("ld-linux-x86-64.so.2")), 0x1ed) +
            LIBRARIES.map { TarEntry("lib/$it", Files.readAllBytes(glibc.resolve(it)), 0x1ed) } +
            TarEntry("etc/ssl/certs/ca-certificates.crt", Files.readAllBytes(trustStore), 0x1a4) +
            TarEntry("etc/passwd", "claude:x:1000:1000::/tmp:/nonexistent\n".encodeToByteArray(), 0x1a4) +
            TarEntry("etc/group", "claude:x:1000:\n".encodeToByteArray(), 0x1a4)
}

/** The verified binary in [ClaudeContainers] with one reader's volume. */
class ContainerClaude(
    private val install: ClaudeInstall,
    private val volume: String,
    private val containers: ClaudeContainers,
) : ClaudeRuntime {
    override val version get() = install.version
    override fun toString() = "ContainerClaude(redacted)"
    override fun start(arguments: List<String>): ClaudeRun = containers.start(install.sha256, volume, arguments)
    override fun start(arguments: List<String>, tools: TurnTools): ClaudeRun =
        containers.start(install.sha256, volume, arguments, listOf(tools.address))
}

/** The program recorded for a verified recipe image, in [ClaudeContainers] with one reader's volume. */
private class RecordedClaude(
    override val version: String,
    private val sha256: String,
    private val volume: String,
    private val containers: ClaudeContainers,
) : ClaudeRuntime {
    override fun toString() = "RecordedClaude(redacted)"
    override fun start(arguments: List<String>): ClaudeRun = containers.start(sha256, volume, arguments)
    override fun start(arguments: List<String>, tools: TurnTools): ClaudeRun = containers.start(sha256, volume, arguments, listOf(tools.address))
}

/** Every Claude program for one reader, each run separate. */
class ClaudeSession(private val runtime: ClaudeRuntime) {
    constructor(install: ClaudeInstall, volume: String, containers: ClaudeContainers) :
        this(ContainerClaude(install, volume, containers))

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
    private val transcript: Transcript,
) {
    private val used = AtomicBoolean()
    override fun toString() = "ClaudeSignIn(redacted)"

    /**
     * Sends [code] to Claude once. A code that is not in Claude's format never reaches Claude and does not use up
     * the sign-in, so the reader can paste it again.
     */
    fun submit(code: String, seconds: Long = 60): ClaudeAccount {
        if (!validCode(code)) throw ClaudeFailure(ClaudeProblem.SIGN_IN, "The code is not in Claude's format: " + describeCode(code))
        if (!used.compareAndSet(false, true)) throw ClaudeFailure(ClaudeProblem.SIGN_IN, "This sign-in was already used")
        try {
            val process = run.process
            if (!process.isAlive) {
                throw ClaudeFailure(ClaudeProblem.SIGN_IN, "Claude stopped (exit ${process.exitValue()}) before the code arrived" + transcript.saidOnceRead())
            }
            guarded(ClaudeProblem.SIGN_IN) {
                process.outputStream.use { it.write((code + "\n").encodeToByteArray()); it.flush() }
            }
            if (!process.waitFor(seconds, TimeUnit.SECONDS)) {
                throw ClaudeFailure(ClaudeProblem.TIMEOUT, "Claude did not finish within $seconds s" + transcript.said())
            }
            if (process.exitValue() != 0) {
                throw ClaudeFailure(ClaudeProblem.SIGN_IN, "Claude exited with code ${process.exitValue()}" + transcript.saidOnceRead())
            }
        } finally {
            close()
        }
        return session.account()
    }

    fun cancel() { used.set(true); close() }

    private fun close() = run.close()

    companion object {
        /**
         * Claude's page shows one line of printable ASCII, such as `code#state`. Spaces, control characters and
         * anything longer never reach the process, so the code cannot add a second line.
         */
        fun validCode(code: String) = code.length in 8..2048 && code.all { it.code in 0x21..0x7e }

        /**
         * What a reader pasted, minus what a terminal or clipboard adds around it: surrounding whitespace and the
         * bracketed-paste markers. Inner characters are kept, so a damaged code is still refused.
         */
        fun cleanCode(pasted: String) = pasted.replace("\u001b[200~", "").replace("\u001b[201~", "").trim()

        /** The shape of a refused code, for the reader to fix it. Never its characters. */
        fun describeCode(code: String): String = buildList {
            add("${code.length} characters")
            if (code.any { it.isISOControl() }) add("control characters, perhaps from Ctrl+V in a terminal")
            if (code.any { it.isWhitespace() && !it.isISOControl() }) add("spaces")
            if (code.any { it.code > 0x7e }) add("non-ASCII characters")
        }.joinToString(", ")

        /** Only Anthropic's authorization page on claude.ai. */
        fun validAuthorizeUrl(text: String): Boolean = runCatching {
            val uri = URI(text)
            text.length <= 4096 && uri.scheme == "https" && uri.host == "claude.ai" && uri.port == -1 &&
                uri.rawUserInfo == null && uri.rawFragment == null && uri.rawPath == "/oauth/authorize" &&
                !uri.rawQuery.isNullOrEmpty() && text.none { it.isWhitespace() || it.isISOControl() }
        }.getOrDefault(false)

        internal fun start(session: ClaudeSession, runtime: ClaudeRuntime, seconds: Long): ClaudeSignIn {
            val run = try { runtime.start(ClaudeProcess.signInArguments) } catch (failure: ClaudeFailure) {
                throw failure
            } catch (_: Exception) {
                throw ClaudeFailure(ClaudeProblem.BINARY)
            }
            val process = run.process
            val found = LinkedBlockingQueue<String>(1)
            val transcript = Transcript()
            // Keep draining so the process never blocks. Only the first valid authorization line is kept. Other
            // lines are kept redacted, for the reason a sign-in failed.
            transcript.reads += Thread {
                runCatching {
                    process.inputStream.bufferedReader().use { reader ->
                        var total = 0
                        while (true) {
                            val line = reader.readLine() ?: break
                            total += line.length
                            if (total > 1 shl 20) break
                            val candidate = line.trim().substringAfterLast(' ')
                            if (found.isEmpty() && validAuthorizeUrl(candidate)) found.offer(candidate) else transcript.add(line)
                        }
                    }
                }
            }.apply { isDaemon = true; start() }
            transcript.reads += Thread {
                runCatching {
                    process.errorStream.bufferedReader().use { reader ->
                        var total = 0
                        while (true) {
                            val line = reader.readLine() ?: break
                            total += line.length
                            if (total <= 1 shl 20) transcript.add(line)
                        }
                    }
                }
            }.apply { isDaemon = true; start() }
            val url = found.poll(seconds, TimeUnit.SECONDS)
            if (url == null) {
                run.close()
                throw ClaudeFailure(ClaudeProblem.SIGN_IN, "Claude printed no claude.ai sign-in address within $seconds s" + transcript.saidOnceRead())
            }
            return ClaudeSignIn(session, run, url, transcript)
        }
    }
}

/**
 * The last few lines Claude printed during sign-in, for the failure reason. Escape codes are removed and any run of
 * 16 or more token-like characters becomes `…`, so no code, token or address survives.
 */
internal class Transcript {
    private val lines = java.util.ArrayDeque<String>()

    /** The threads reading Claude's output and errors into this transcript. */
    val reads = java.util.concurrent.CopyOnWriteArrayList<Thread>()

    @Synchronized fun add(raw: String) {
        val line = redact(raw)
        if (line.isEmpty() || line.startsWith("Paste code here")) return
        lines.addLast(line)
        while (lines.size > 3) lines.removeFirst()
    }

    @Synchronized fun said(): String = if (lines.isEmpty()) "" else ". Claude said: " + lines.joinToString(" / ")

    /**
     * What Claude said, once Claude has stopped. Its last line, often the reason, can still be on its way through the
     * reading threads when the process ends (#192), so each is read to the end first, for up to [seconds] in all.
     */
    fun saidOnceRead(seconds: Long = 5): String {
        val until = System.nanoTime() + TimeUnit.SECONDS.toNanos(seconds)
        for (read in reads) {
            val left = TimeUnit.NANOSECONDS.toMillis(until - System.nanoTime())
            if (left > 0) read.join(left)
        }
        return said()
    }

    companion object {
        fun redact(raw: String): String = raw
            .replace(Regex("\u001b\\[[0-9;?]*[A-Za-z]|\u001b\\][^\u0007]*\u0007"), "")
            .replace(Regex("https?://\\S+"), "…")
            .replace(Regex("[A-Za-z0-9_\\-.~#+/=%]{16,}"), "…")
            .filter { !it.isISOControl() }
            .trim()
            .take(240)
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
    private val running = AtomicReference<ClaudeRun?>()

    fun cancel() { running.get()?.close() }

    /** Returns the bounded output and the working folder as Claude reports it. */
    fun exec(arguments: List<String>, input: String?, seconds: Long): Pair<String, String> {
        if (cancelled?.get() == true) throw ClaudeFailure(ClaudeProblem.CANCELLED)
        val started = try { runtime.start(arguments) } catch (failure: ClaudeFailure) { throw failure } catch (_: Exception) {
            throw ClaudeFailure(ClaudeProblem.BINARY)
        }
        val process = started.process
        running.set(started)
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

/** What one chat turn's Claude run said, and each of WordPerch's tools it called, by name, in order. */
class ClaudeTurnAnswer(val text: String, val calls: List<String>)

/**
 * Reads a chat turn's event stream (#215) as it arrives, one line at a time. The session must have WordPerch's turn
 * server connected as its only MCP server and the turn's tools as its only tools, no skill or command, no API key and
 * the qualified build. A call to any other tool, a permission denial or an unknown event stops the turn.
 */
class ClaudeTurnGuard(private val version: String, private val model: ClaudeModel, private val workingDirectory: String) {
    private var session: String? = null
    private var actual: String? = null
    private val calls = ArrayList<String>()
    private val asked = mutableSetOf<String>()
    var answer: ClaudeTurnAnswer? = null
        private set

    /** One line of the stream; returns the event once it has passed. */
    fun accept(line: String): JsonObject {
        if (answer != null) throw ClaudeFailure(ClaudeProblem.RESPONSE)
        val event = guarded(ClaudeProblem.RESPONSE) { Json.parseToJsonElement(line).jsonObject }
        val type = event.text("type")
        if (type != "system") {
            if (session == null) throw ClaudeFailure(ClaudeProblem.ISOLATION)
            if (event.text("session_id") != session) throw ClaudeFailure(ClaudeProblem.RESPONSE)
        }
        when (type) {
            "system" -> when (val subtype = event.text("subtype")) {
                "init" -> {
                    if (session != null) throw ClaudeFailure(ClaudeProblem.RESPONSE)
                    turnIsolated(event)
                    actual = event.text("model")
                    if (actual == null || !actual!!.startsWith("claude-") || model.family !in actual!!) throw ClaudeFailure(ClaudeProblem.MODEL)
                    session = event.text("session_id")?.takeIf { it.isNotBlank() } ?: throw ClaudeFailure(ClaudeProblem.RESPONSE)
                }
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
                        val name = part.text("name")
                        if (name !in ClaudeProcess.turnTools) throw ClaudeFailure(ClaudeProblem.ISOLATION)
                        asked += part.text("id") ?: throw ClaudeFailure(ClaudeProblem.RESPONSE)
                        calls += name!!
                    }
                    else -> throw ClaudeFailure(ClaudeProblem.ISOLATION)
                }
            }
            "user" -> {
                val parts = event.getValue("message").jsonObject["content"]?.jsonArray.orEmpty().map { it.jsonObject }
                if (parts.isEmpty() || parts.any { it.text("type") != "tool_result" || it.text("tool_use_id") !in asked })
                    throw ClaudeFailure(ClaudeProblem.ISOLATION)
            }
            "rate_limit_event" -> Unit
            "result" -> {
                if (event["permission_denials"]?.jsonArray?.isNotEmpty() == true) throw ClaudeFailure(ClaudeProblem.ISOLATION)
                if (event.text("subtype") != "success" || event["is_error"]?.jsonPrimitive?.booleanOrNull != false)
                    throw ClaudeFailure(ClaudeProblem.RESPONSE)
                answer = ClaudeTurnAnswer(event.text("result") ?: throw ClaudeFailure(ClaudeProblem.RESPONSE), calls.toList())
            }
            else -> throw ClaudeFailure(ClaudeProblem.ISOLATION)
        }
        return event
    }

    private fun turnIsolated(init: JsonObject) {
        fun list(name: String) = init[name]?.jsonArray?.map { it.jsonPrimitive.content } ?: throw ClaudeFailure(ClaudeProblem.ISOLATION)
        val servers = (init["mcp_servers"] as? JsonArray)?.map { it as? JsonObject }
        val ok = init.text("claude_code_version") == version &&
            list("tools").toSet() == ClaudeProcess.turnTools.toSet() && list("slash_commands").isEmpty() && list("skills").isEmpty() &&
            servers?.size == 1 && servers.single()?.text("name") == TurnTools.SERVER && servers.single()?.text("status") == "connected" &&
            init.text("apiKeySource") == "none" && init.text("permissionMode") == "dontAsk" &&
            init.text("cwd") == workingDirectory && (init["additional_directories"] as? JsonArray).isNullOrEmpty() &&
            init["plugins"]?.jsonArray?.all { (it as? JsonObject)?.text("path") == "builtin" } != false
        if (!ok) throw ClaudeFailure(ClaudeProblem.ISOLATION)
    }
}

private inline fun <T> guarded(problem: ClaudeProblem, action: () -> T): T = try {
    action()
} catch (failure: ClaudeFailure) {
    throw failure
} catch (_: Exception) {
    throw ClaudeFailure(problem)
}
