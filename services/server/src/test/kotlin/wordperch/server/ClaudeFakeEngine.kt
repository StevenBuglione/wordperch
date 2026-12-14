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
    val image = "sha256:" + "c".repeat(64)
    val prepare = "sha256:" + "d".repeat(64)

    /** Agent containers created, in order. Preparation containers are left out. */
    val runs: List<JsonObject> get() = engine.created.filter { it["User"]?.jsonPrimitive?.content != "0:0" }
    val removed: List<String> get() = engine.removed

    init {
        engine.images["claude-image"] = image
        engine.images["prepare-image"] = prepare
        engine.onAttach = { id, spec -> FakeEngine.processStream(launch(spec).also { running[id] = it }) }
        engine.onWait = { id -> running[id]?.let { if (it.waitFor(30, TimeUnit.SECONDS)) it.exitValue() else 137 } ?: engine.exitCode }
        engine.onKill = { id -> running.remove(id)?.destroyForcibly() }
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
        return claude()(command, env, Files.createTempDirectory(root, "work"))
    }

    /**
     * Claude's containers on this engine. [sha256] is the digest the image claims to hold. [status] replaces the
     * engine's own, for example to play a missing or rootful engine.
     */
    fun containers(sha256: String, status: EngineStatus? = null): ClaudeContainers {
        engine.imageLabels[image] = mapOf(ClaudeImage.LABEL to sha256)
        val runtime = AgentRuntime(status ?: EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", true), EngineApi(engine), null), ByteArray(32) { 7 })
        return ClaudeContainers(runtime, image, prepare) { PROXY }
    }

    fun ready(warning: String?) = EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", warning == null), EngineApi(engine), warning)

    companion object {
        const val PROXY = "http://10.89.0.2:3128"
    }
}
