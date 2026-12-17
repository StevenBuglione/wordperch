package wordperch.server

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import wordperch.intelligence.sandbox.EngineKind
import wordperch.intelligence.sandbox.Sandbox
import wordperch.intelligence.sandbox.SandboxNetwork
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.SandboxRun
import kotlin.test.Test

/**
 * The sandbox's vectors (#268), `tests/fixtures/intelligence/sandbox.json`: the create body [Sandbox.spec] sends for
 * each kind of run on Podman and on Docker, and what the gate ([Sandbox.check]) says of it and of each weakened body.
 */
class SandboxVectorsTest {
    @Test fun vectors() {
        val specs = RUNS.flatMap { (name, run) ->
            EngineKind.entries.map { kind ->
                val spec = Sandbox.spec(run, kind)
                buildJsonObject {
                    put("name", name); put("engine", kind.name.lowercase()); put("role", run.role.name.lowercase())
                    put("spec", spec); put("gate", gate(spec, run.role))
                }
            }
        }
        val agent = Sandbox.spec(RUNS.first().second, EngineKind.PODMAN)
        val weakened = WEAKENED.map { (name, role, change) ->
            val spec = change(agent)
            buildJsonObject { put("name", name); put("role", role.name.lowercase()); put("spec", spec); put("gate", gate(spec, role)) }
        }
        IntelligenceVectors.check("sandbox.json", buildJsonObject {
            put("specs", JsonArray(specs))
            put("weakened", JsonArray(weakened))
        })
    }

    private fun gate(spec: JsonObject, role: SandboxRole): JsonElement =
        try { Sandbox.check(spec, role); JsonNull } catch (refused: SandboxRefused) { JsonPrimitive(refused.message) }

    private companion object {
        val IMAGE = "sha256:" + "a1".repeat(32)
        const val VOLUME = "wp-agent-claude-00112233445566778899aabbccddeeff"

        val RUNS = listOf(
            "agent, no network" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("claude", "-p"), provider = "claude"),
            "agent, internal network, volume, environment" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("opencode", "run"),
                entrypoint = listOf("/usr/bin/tini", "--"), environment = mapOf("Z_LAST" to "z", "A_FIRST" to "a b=c", "HOME" to "/profile"),
                volume = VOLUME, network = SandboxNetwork.Internal("wp-agent-opencode-int", "http://10.89.0.2:3128", listOf("10.89.0.3")),
                memoryMiB = 2048, processes = 512, provider = "opencode"),
            "agent, read-only volume" to SandboxRun(SandboxRole.AGENT, IMAGE, emptyList(), volume = VOLUME, volumeReadOnly = true,
                user = "1234:5678", provider = "codex"),
            "prepare" to SandboxRun(SandboxRole.PREPARE, IMAGE, listOf("ignored"), entrypoint = listOf("ignored"), volume = VOLUME, provider = "claude"),
            "proxy" to SandboxRun(SandboxRole.PROXY, IMAGE, listOf("/egress", "--listen", ":3128"), network = SandboxNetwork.Outbound("wp-agent-opencode-out"),
                memoryMiB = 64, processes = 32, provider = "opencode"),
            "agent, image by name" to SandboxRun(SandboxRole.AGENT, "localhost/agent:1", listOf("x"), provider = "claude"),
            "agent, default network" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), network = SandboxNetwork.Outbound("bridge"), provider = "claude"),
            "agent, outbound network" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), network = SandboxNetwork.Outbound("wp-agent-x-out"), provider = "claude"),
            "agent, root user" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), user = "0:0", provider = "claude"),
            "agent, engine variable" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), environment = mapOf("DOCKER_HOST" to "unix:///x"), provider = "claude"),
            "agent, host volume" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), volume = "/run/podman/podman.sock", provider = "claude"),
            "proxy, with a volume" to SandboxRun(SandboxRole.PROXY, IMAGE, listOf("x"), volume = VOLUME, network = SandboxNetwork.Outbound("wp-agent-x-out"), provider = "opencode"),
            "agent, no memory" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), memoryMiB = 0, provider = "claude"),
            "agent, too many processes" to SandboxRun(SandboxRole.AGENT, IMAGE, listOf("x"), processes = 5000, provider = "claude"),
        )

        fun JsonObject.with(key: String, value: JsonElement?) = JsonObject(if (value == null) this - key else this + (key to value))
        fun JsonObject.host(key: String, value: JsonElement?) = with("HostConfig", getValue("HostConfig").jsonObject.with(key, value))
        fun strings(vararg values: String) = JsonArray(values.map { JsonPrimitive(it) })

        val WEAKENED: List<Triple<String, SandboxRole, (JsonObject) -> JsonObject>> = listOf(
            Triple("no host configuration", SandboxRole.AGENT) { s -> s.with("HostConfig", null) },
            Triple("writable root", SandboxRole.AGENT) { s -> s.host("ReadonlyRootfs", JsonPrimitive(false)) },
            Triple("capabilities kept", SandboxRole.AGENT) { s -> s.host("CapDrop", strings("NET_RAW")) },
            Triple("a capability added", SandboxRole.AGENT) { s -> s.host("CapAdd", strings("CHOWN")) },
            Triple("prepare's capability on prepare", SandboxRole.PREPARE) { s -> s.host("CapAdd", strings("CHOWN")) },
            Triple("no no-new-privileges", SandboxRole.AGENT) { s -> s.host("SecurityOpt", strings()) },
            Triple("seccomp off", SandboxRole.AGENT) { s -> s.host("SecurityOpt", strings("no-new-privileges", "seccomp=unconfined")) },
            Triple("no-new-privileges spelt with a colon", SandboxRole.AGENT) { s -> s.host("SecurityOpt", strings("no-new-privileges:true")) },
            Triple("privileged", SandboxRole.AGENT) { s -> s.host("Privileged", JsonPrimitive(true)) },
            Triple("privileged left out", SandboxRole.AGENT) { s -> s.host("Privileged", null) },
            Triple("a bind", SandboxRole.AGENT) { s -> s.host("Binds", strings("/:/host")) },
            Triple("empty binds", SandboxRole.AGENT) { s -> s.host("Binds", strings()) },
            Triple("a device", SandboxRole.AGENT) { s -> s.host("Devices", JsonArray(listOf(buildJsonObject { put("PathOnHost", "/dev/kvm") }))) },
            Triple("host PID namespace", SandboxRole.AGENT) { s -> s.host("PidMode", JsonPrimitive("host")) },
            Triple("private IPC namespace", SandboxRole.AGENT) { s -> s.host("IpcMode", JsonPrimitive("private")) },
            Triple("no process limit", SandboxRole.AGENT) { s -> s.host("PidsLimit", JsonPrimitive(0)) },
            Triple("swap allowed", SandboxRole.AGENT) { s -> s.host("MemorySwap", JsonPrimitive(-1)) },
            Triple("a terminal", SandboxRole.AGENT) { s -> s.with("Tty", JsonPrimitive(true)) },
            Triple("no user", SandboxRole.AGENT) { s -> s.with("User", null) },
            Triple("a user name", SandboxRole.AGENT) { s -> s.with("User", JsonPrimitive("agent")) },
            Triple("an agent body as prepare", SandboxRole.PREPARE) { s -> s },
            Triple("an agent body as proxy", SandboxRole.PROXY) { s -> s },
            Triple("no network mode", SandboxRole.AGENT) { s -> s.host("NetworkMode", null) },
            Triple("host network", SandboxRole.AGENT) { s -> s.host("NetworkMode", JsonPrimitive("host")) },
            Triple("internal network without the proxy", SandboxRole.AGENT) { s -> s.host("NetworkMode", JsonPrimitive("wp-agent-x-int")) },
            Triple("tmpfs elsewhere", SandboxRole.AGENT) { s -> s.host("Tmpfs", buildJsonObject { put("/etc", "rw") }) },
            Triple("a bind mount", SandboxRole.AGENT) { s -> s.host("Mounts", JsonArray(listOf(buildJsonObject {
                put("Type", "bind"); put("Source", "/home"); put("Target", "/profile") }))) },
            Triple("a volume that copies the image", SandboxRole.AGENT) { s -> s.host("Mounts", JsonArray(listOf(buildJsonObject {
                put("Type", "volume"); put("Source", VOLUME); put("Target", "/profile") }))) },
            Triple("two volumes", SandboxRole.AGENT) { s ->
                val mount = buildJsonObject { put("Type", "volume"); put("Source", VOLUME); put("Target", "/profile")
                    put("VolumeOptions", buildJsonObject { put("NoCopy", true) }) }
                s.host("Mounts", JsonArray(listOf(mount, mount)))
            },
            Triple("a keyring variable", SandboxRole.AGENT) { s -> s.with("Env", strings("DBUS_SESSION_BUS_ADDRESS=unix:path=/x")) },
        )
    }
}
