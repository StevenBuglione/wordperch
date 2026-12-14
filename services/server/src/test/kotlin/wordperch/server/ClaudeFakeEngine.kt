package wordperch.server

import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import wordperch.intelligence.claude.ClaudeContainers
import wordperch.intelligence.claude.ClaudeImage
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineApi
import wordperch.intelligence.sandbox.EngineFacts
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.FakeEngine

/** A stand-in Claude run: Claude's own arguments, the variables Claude sees, and a scratch folder for the fake. */
typealias FakeClaude = (List<String>, Map<String, String>, Path) -> Process

/**
 * Answers for the container engine in Claude's tests, through the same Engine API the runtime uses, so every test
 * still goes through the sandbox's gate and read-back. An agent container reaches [claude] with its command (the
 * image's program path, then Claude's arguments), its environment with `CLAUDE_CONFIG_DIR` mapped to a folder that
 * stands for the reader's volume, and a fresh scratch folder.
 */
class ClaudeFakeEngine(private val root: Path, kind: EngineKind = EngineKind.PODMAN, private val claude: () -> FakeClaude) {
    val engine = FakeEngine(kind)
    private val running = ConcurrentHashMap<String, Process>()
    private val killed = ConcurrentHashMap.newKeySet<String>()
    val image = "sha256:" + "c".repeat(64)
    val prepare = "sha256:" + "d".repeat(64)

    /** Agent containers created, in order. Preparation containers are left out. */
    val runs: List<JsonObject> get() = engine.created.filter { it["User"]?.jsonPrimitive?.content != "0:0" }
    val removed: List<String> get() = engine.removed

    init {
        engine.images["claude-image"] = image
        engine.images["prepare-image"] = prepare
        engine.onAttach = { id, spec -> FakeEngine.processStream(launch(spec).also { running[id] = it }) }
        // A killed container ends with SIGKILL's code, as on a real engine.
        engine.onWait = { id -> if (id in killed) 137 else running[id]?.let { if (it.waitFor(30, TimeUnit.SECONDS)) it.exitValue() else 137 } ?: engine.exitCode }
        engine.onKill = { id -> killed += id; running.remove(id)?.let(::killAll) }
    }

    /** The folder standing for one volume, created as the preparation step leaves it. */
    fun volume(name: String): Path = root.resolve("volumes").resolve(name).also {
        if (!Files.exists(it)) Files.createDirectories(it, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")))
    }

    private fun launch(spec: JsonObject): Process {
        val env = spec["Env"]!!.jsonArray.map { it.jsonPrimitive.content }.associate { it.substringBefore('=') to it.substringAfter('=') }.toMutableMap()
        val mount = spec["HostConfig"]!!.jsonObject["Mounts"]!!.jsonArray.singleOrNull()?.jsonObject?.get("Source")?.jsonPrimitive?.content
        mount?.let { env["CLAUDE_CONFIG_DIR"] = volume(it).toString() }
        val command = (spec["Entrypoint"]?.jsonArray.orEmpty() + spec["Cmd"]!!.jsonArray).map { it.jsonPrimitive.content }
        val work = Files.createTempDirectory(root, "work")
        return when (command.take(2)) {
            listOf(ClaudeImage.LAUNCH, "run") -> launcher(volume(mount!!), command.drop(2), env, work)
            listOf(ClaudeImage.LAUNCH, "store") -> store(volume(mount!!), command[2])
            else -> claude()(command, env, work)
        }
    }

    /**
     * What `tools/dev/opencode/claudelaunch run` does, for a read-only run: Claude gets a copy of the reader's
     * volume, and a changed sign-in is reported on standard error, marked with the run's nonce, once Claude ends.
     */
    private fun launcher(profile: Path, arguments: List<String>, env: Map<String, String>, work: Path): Process {
        val nonce = env.getValue(ClaudeContainers.NONCE)
        val copy = Files.createDirectory(work.resolve("profile"))
        copies[copy.toString()] = profile
        Files.list(profile).use { files -> files.filter(Files::isRegularFile).forEach { Files.copy(it, copy.resolve(it.fileName)) } }
        val from = sha256(profile.resolve(CREDENTIALS))
        val owner = accountOf(profile)
        val inner = claude()(listOf(ClaudeImage.BINARY) + arguments,
            env - ClaudeContainers.NONCE + ("CLAUDE_CONFIG_DIR" to copy.toString()), work)
        val report = object : java.io.InputStream() {
            private val bytes by lazy {
                inner.waitFor()
                val now = sha256(copy.resolve(CREDENTIALS))
                if (from == null || now == null || now == from) ByteArray(0)
                else {
                    val line = kotlinx.serialization.json.buildJsonObject {
                        put("from", kotlinx.serialization.json.JsonPrimitive(from))
                        put("credentials", kotlinx.serialization.json.JsonPrimitive(Files.readString(copy.resolve(CREDENTIALS))))
                        put("account", kotlinx.serialization.json.JsonPrimitive(owner))
                        put("copyAccount", kotlinx.serialization.json.JsonPrimitive(accountOf(copy)))
                    }.toString()
                    "\nwordperch-result $nonce ${java.util.Base64.getEncoder().encodeToString(line.encodeToByteArray())}\n".encodeToByteArray()
                }.inputStream()
            }
            override fun read() = bytes.read()
        }
        return StandIn(inner.outputStream, inner.inputStream, java.io.SequenceInputStream(inner.errorStream, report),
            inner.onExit().thenApply { it.exitValue() }) { killAll(inner) }
    }

    /** What `claudelaunch store <sha256>` does: replaces the sign-in only if it is still the one the run started from. */
    private fun store(profile: Path, expected: String): Process {
        val input = java.io.PipedInputStream()
        val stdin = java.io.PipedOutputStream(input)
        val exit = java.util.concurrent.CompletableFuture.supplyAsync {
            val text = input.readAllBytes()
            synchronized(storeLock) {
                if (sha256(profile.resolve(CREDENTIALS)) != expected) 3
                else {
                    val partial = profile.resolve(".credentials.json.wordperch")
                    Files.write(partial, text)
                    Files.move(partial, profile.resolve(CREDENTIALS), java.nio.file.StandardCopyOption.ATOMIC_MOVE,
                        java.nio.file.StandardCopyOption.REPLACE_EXISTING)
                    stores.incrementAndGet()
                    0
                }
            }
        }
        return StandIn(stdin, java.io.InputStream.nullInputStream(), java.io.InputStream.nullInputStream(), exit) {}
    }

    private val copies = ConcurrentHashMap<String, Path>()

    /** The volume folder a run's profile folder stands for: itself, or the volume a read-only run copied. */
    fun profileOf(folder: String): String = copies[folder]?.toString() ?: folder

    /** Sign-ins written back to a volume. */
    val stores = java.util.concurrent.atomic.AtomicInteger()
    private val storeLock = Any()

    private fun sha256(file: Path): String? = if (!Files.isRegularFile(file)) null
        else java.security.MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(file)).joinToString("") { "%02x".format(it) }

    private fun accountOf(dir: Path): String = runCatching {
        kotlinx.serialization.json.Json.parseToJsonElement(Files.readString(dir.resolve(".claude.json")))
            .jsonObject["oauthAccount"]!!.jsonObject["accountUuid"]!!.jsonPrimitive.content
    }.getOrDefault("")

    /** A process made of streams, for the launcher's stand-ins. */
    private class StandIn(
        private val stdin: java.io.OutputStream, private val stdout: java.io.InputStream, private val stderr: java.io.InputStream,
        private val exit: java.util.concurrent.CompletableFuture<Int>, private val kill: () -> Unit,
    ) : Process() {
        override fun getOutputStream() = stdin
        override fun getInputStream() = stdout
        override fun getErrorStream() = stderr
        override fun waitFor(): Int = exit.get()
        override fun waitFor(timeout: Long, unit: TimeUnit) = runCatching { exit.get(timeout, unit) }.isSuccess
        override fun exitValue(): Int = exit.getNow(null) ?: throw IllegalThreadStateException()
        override fun destroy() = kill()
        override fun isAlive() = !exit.isDone
    }

    /**
     * Claude's containers on this engine. [sha256] is the digest the image claims to hold. [status] replaces the
     * engine's own, for example to play a missing or rootful engine.
     */
    fun containers(sha256: String, status: EngineStatus? = null): ClaudeContainers =
        ClaudeContainers(runtime(sha256, status), image, prepare) { PROXY }

    /** The runtime on this engine, with [image] labelled as holding [sha256]. */
    fun runtime(sha256: String, status: EngineStatus? = null): AgentRuntime {
        engine.imageLabels[image] = mapOf(ClaudeImage.LABEL to sha256, ClaudeImage.LAUNCH_LABEL to "a".repeat(64))
        return AgentRuntime(status ?: EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", true), EngineApi(engine), null), ByteArray(32) { 7 })
    }

    fun ready(warning: String?) = EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", warning == null), EngineApi(engine), warning)

    companion object {
        const val PROXY = "http://10.89.0.2:3128"
        const val CREDENTIALS = ".credentials.json"
    }
}

/** Stops a stand-in container's whole process tree, as killing a real container does. */
private fun killAll(process: Process) {
    // A stand-in made of streams has no process handle; its own kill stops what it runs.
    runCatching { process.descendants().forEach { it.destroyForcibly() } }
    process.destroyForcibly()
}
