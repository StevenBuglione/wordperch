package wordperch.intelligence.sandbox

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

/** The kinds of container the runtime starts. Each has a fixed shape the gate checks. */
enum class SandboxRole {
    /** An agent program: non-root, no capabilities, no network or only an internal one through the proxy. */
    AGENT,
    /** The one-time step that gives a new reader volume to the agent's user: root with only `CHOWN`, no network. */
    PREPARE,
    /** The egress proxy: non-root, no capabilities, no mounts. */
    PROXY,
}

/**
 * No network; an internal network whose only way out is WordPerch's egress proxy at [Internal.proxy]; or, for the
 * proxy alone, the egress network with a route out.
 */
sealed interface SandboxNetwork {
    data object None : SandboxNetwork
    /** [direct] are addresses on the same internal network the program reaches without the proxy, such as WordPerch's tools for one task (#157). */
    data class Internal(val name: String, val proxy: String, val direct: List<String> = emptyList()) : SandboxNetwork {
        init { require(direct.all { IPV4.matches(it) }) { "a direct address is an IPv4 address on the internal network" } }

        private companion object { val IPV4 = Regex("[0-9]{1,3}(\\.[0-9]{1,3}){3}") }
    }
    data class Outbound(val name: String) : SandboxNetwork
}

/**
 * One container WordPerch asks for. Everything here comes from WordPerch's own recipe and code, never from a reader,
 * a device or a model. [image] is a local image id: nothing is pulled.
 */
data class SandboxRun(
    val role: SandboxRole,
    val image: String,
    val command: List<String>,
    val entrypoint: List<String>? = null,
    val environment: Map<String, String> = emptyMap(),
    /** The reader's own volume, mounted at `/profile`. */
    val volume: String? = null,
    /** Mounts [volume] read-only, so nothing the program does can change it (#175). */
    val volumeReadOnly: Boolean = false,
    val network: SandboxNetwork = SandboxNetwork.None,
    val memoryMiB: Int = 1024,
    val processes: Int = 256,
    val user: String = AGENT_USER,
    /** Labels that say which provider a container belongs to, for cleanup. Never a reader identifier. */
    val provider: String,
) {
    override fun toString() = "SandboxRun($role, $provider)"

    companion object {
        const val AGENT_USER = "1000:1000"
    }
}

/** A container that does not meet the sandbox. Nothing is started. The message is safe to show an operator. */
class SandboxRefused(message: String) : Exception(message)

/**
 * The container shape for each role, the gate that refuses any other shape before the container exists, and the
 * check that the engine kept every setting after creating it. The settings follow #154's engine check: non-root,
 * read-only root filesystem, every capability dropped, `no-new-privileges`, the engine's default seccomp, tmpfs
 * `/work` and `/tmp`, process and memory limits, no host mounts, no engine socket and no terminal.
 */
object Sandbox {
    const val LABEL = "dev.wordperch.agent"
    const val PREFIX = "wp-agent-"
    const val PROFILE = "/profile"

    private val ROLE_CAPS = mapOf(SandboxRole.AGENT to emptySet(), SandboxRole.PROXY to emptySet(), SandboxRole.PREPARE to setOf("CHOWN"))
    private val IMAGE_ID = Regex("sha256:[0-9a-f]{64}")
    private val DEFAULT_NETWORKS = setOf("bridge", "host", "default", "podman", "pasta", "slirp4netns", "container", "private")
    private val FORBIDDEN_ENV = Regex("^(DOCKER_|CONTAINER_HOST|PODMAN_|SSH_AUTH_SOCK|XDG_RUNTIME_DIR|WAYLAND_|DISPLAY|DBUS_)")
    private val UNSAFE_SECURITY = listOf("unconfined", "label=disable", "label:disable", "no-new-privileges=false", "no-new-privileges:false")
    private val NO_NEW_PRIVILEGES = setOf("no-new-privileges", "no-new-privileges:true", "no-new-privileges=true")

    /**
     * The fixed preparation step: the reader's volume belongs to the agent's user and nobody else. The mode is set
     * first, while root still owns the folder, because preparation has no capability but `CHOWN`.
     */
    val PREPARE_ENTRYPOINT = listOf("/bin/sh", "-c")
    val PREPARE_COMMAND = listOf("chmod 0700 $PROFILE && chown 1000:1000 $PROFILE")

    private fun tmpfs(kind: EngineKind, size: String, exec: Boolean): String {
        // Podman's compatible API refuses uid= and gid=, so there the mount is sticky and only the agent's user writes it.
        val owner = if (kind == EngineKind.DOCKER) "uid=1000,gid=1000,mode=0700" else "mode=1777"
        return "rw,nosuid,nodev,${if (exec) "" else "noexec,"}size=$size,$owner"
    }

    /** The create request for [run] on an engine of [kind]. */
    fun spec(run: SandboxRun, kind: EngineKind): JsonObject {
        val memory = run.memoryMiB.toLong() shl 20
        val networkMode = when (val network = run.network) {
            SandboxNetwork.None -> "none"
            is SandboxNetwork.Internal -> network.name
            is SandboxNetwork.Outbound -> network.name
        }
        val environment = run.environment + when (val network = run.network) {
            SandboxNetwork.None, is SandboxNetwork.Outbound -> emptyMap()
            is SandboxNetwork.Internal -> mapOf("HTTPS_PROXY" to network.proxy, "HTTP_PROXY" to network.proxy,
                "https_proxy" to network.proxy, "http_proxy" to network.proxy,
                "NO_PROXY" to (listOf("localhost", "127.0.0.1", "::1") + network.direct).joinToString(","))
        }
        return buildJsonObject {
            put("Image", run.image)
            val prepare = run.role == SandboxRole.PREPARE
            putJsonArray("Cmd") { (if (prepare) PREPARE_COMMAND else run.command).forEach { add(JsonPrimitive(it)) } }
            (if (prepare) PREPARE_ENTRYPOINT else run.entrypoint)?.let { entry -> putJsonArray("Entrypoint") { entry.forEach { add(JsonPrimitive(it)) } } }
            put("User", if (run.role == SandboxRole.PREPARE) "0:0" else run.user)
            put("WorkingDir", if (run.role == SandboxRole.AGENT) "/work" else "/")
            putJsonArray("Env") { environment.toSortedMap().forEach { (k, v) -> add(JsonPrimitive("$k=$v")) } }
            put("AttachStdin", run.role == SandboxRole.AGENT)
            put("AttachStdout", true)
            put("AttachStderr", true)
            put("OpenStdin", run.role == SandboxRole.AGENT)
            put("StdinOnce", run.role == SandboxRole.AGENT)
            put("Tty", false)
            put("NetworkDisabled", networkMode == "none")
            putJsonObject("Labels") {
                put(LABEL, run.role.name.lowercase())
                put("$LABEL.provider", run.provider)
            }
            putJsonObject("HostConfig") {
                put("NetworkMode", networkMode)
                put("ReadonlyRootfs", true)
                putJsonArray("CapDrop") { add(JsonPrimitive("ALL")) }
                putJsonArray("CapAdd") { ROLE_CAPS.getValue(run.role).sorted().forEach { add(JsonPrimitive(it)) } }
                putJsonArray("SecurityOpt") { add(JsonPrimitive("no-new-privileges")) }
                put("Privileged", false)
                put("PidsLimit", run.processes)
                put("Memory", memory)
                put("MemorySwap", memory)
                put("NanoCpus", 2_000_000_000L)
                putJsonObject("LogConfig") { put("Type", "none") }
                if (run.role == SandboxRole.AGENT) putJsonObject("Tmpfs") {
                    put("/work", tmpfs(kind, "32m", exec = false))
                    put("/tmp", tmpfs(kind, "256m", exec = true))
                }
                putJsonArray("Mounts") {
                    run.volume?.let { volume ->
                        // NoCopy: an engine never copies the image's folder, or its owner, into a reader's volume.
                        // Docker otherwise does that to an empty volume, undoing the preparation step (#175).
                        add(buildJsonObject {
                            put("Type", "volume"); put("Source", volume); put("Target", PROFILE)
                            put("ReadOnly", run.volumeReadOnly)
                            putJsonObject("VolumeOptions") { put("NoCopy", true) }
                        })
                    }
                }
                put("AutoRemove", false)
            }
        }
    }

    private fun JsonObject.text(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull
    private fun JsonObject.strings(key: String) = (this[key] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull } ?: emptyList()
    private fun JsonObject.obj(key: String) = this[key] as? JsonObject

    /** The gate. Any missing or weakened property refuses the container before it exists. */
    fun check(spec: JsonObject, role: SandboxRole) {
        fun need(condition: Boolean, why: String) { if (!condition) throw SandboxRefused("sandbox: $why") }
        val host = spec.obj("HostConfig") ?: throw SandboxRefused("sandbox: no host configuration")

        need(IMAGE_ID.matches(spec.text("Image") ?: ""), "the image must be a local image id")
        need((host["ReadonlyRootfs"] as? JsonPrimitive)?.booleanOrNull == true, "the root filesystem must be read-only")
        need(host.strings("CapDrop") == listOf("ALL"), "every capability must be dropped")
        need(ROLE_CAPS.getValue(role).containsAll(host.strings("CapAdd")), "$role may add only ${ROLE_CAPS.getValue(role)}")
        val security = host.strings("SecurityOpt")
        need(security.any { it in NO_NEW_PRIVILEGES }, "no-new-privileges is required")
        need(security.none { option -> UNSAFE_SECURITY.any { it in option } }, "seccomp, AppArmor and SELinux stay on")
        need((host["Privileged"] as? JsonPrimitive)?.booleanOrNull == false, "privileged containers are refused")
        need(host["Binds"].isEmpty() && host["Devices"].isEmpty() && host["VolumesFrom"].isEmpty(), "Binds, Devices and VolumesFrom are refused")
        for (mode in listOf("PidMode", "IpcMode", "UTSMode", "UsernsMode", "CgroupnsMode")) {
            need(host.text(mode).let { it == null || it == "" || it == "private" }, "$mode must not share a host namespace")
        }
        val pids = (host["PidsLimit"] as? JsonPrimitive)?.longOrNull ?: 0
        val memory = (host["Memory"] as? JsonPrimitive)?.longOrNull ?: 0
        need(pids in 1..4096, "a process limit is required")
        need(memory in 1..(8L shl 30) && (host["MemorySwap"] as? JsonPrimitive)?.longOrNull == memory, "a memory limit without swap is required")
        need((spec["Tty"] as? JsonPrimitive)?.booleanOrNull != true, "no terminal is allocated")

        val user = spec.text("User").orEmpty()
        if (role == SandboxRole.PREPARE) {
            need(user == "0:0" && spec.strings("Cmd") == PREPARE_COMMAND && spec.strings("Entrypoint") == PREPARE_ENTRYPOINT,
                "prepare runs only the fixed ownership step")
        } else {
            need(Regex("[1-9][0-9]{0,9}:[1-9][0-9]{0,9}").matches(user), "the $role runs as a non-root user")
        }

        val network = host.text("NetworkMode")
        need(network != null && network !in DEFAULT_NETWORKS, "default networks are refused")
        when (role) {
            SandboxRole.PREPARE -> need(network == "none", "prepare has no network")
            SandboxRole.PROXY -> need(network!!.startsWith(PREFIX) && network.endsWith("-out"), "the proxy starts on an egress network")
            SandboxRole.AGENT -> {
                need(network == "none" || (network!!.startsWith(PREFIX) && network.endsWith("-int")), "an agent has no network or an internal one")
                if (network != "none") need(spec.strings("Env").any { it.startsWith("HTTPS_PROXY=http://") }, "a networked agent uses the egress proxy")
            }
        }

        val tmpfs = host.obj("Tmpfs")?.keys ?: emptySet()
        need(setOf("/work", "/tmp").containsAll(tmpfs), "tmpfs only at /work and /tmp")
        val mounts = (host["Mounts"] as? JsonArray)?.map { it.jsonObject } ?: emptyList()
        for (mount in mounts) {
            need(mount.text("Type") == "volume", "only named volumes are mounted, never a host path")
            need(role != SandboxRole.PROXY && mount.text("Target") == PROFILE && mount.text("Source").orEmpty().startsWith(PREFIX),
                "the only volume is a reader's own volume at $PROFILE")
            need((mount.obj("VolumeOptions")?.get("NoCopy") as? JsonPrimitive)?.booleanOrNull == true,
                "nothing from the image is copied into a reader's volume")
        }
        need(mounts.size <= 1, "at most one reader volume")
        need(mounts.none { m -> listOf(".sock", "docker", "podman").any { it in m.text("Source").orEmpty() } }, "no engine socket may be mounted")
        for (entry in spec.strings("Env")) need(!FORBIDDEN_ENV.containsMatchIn(entry), "environment variable ${entry.substringBefore('=')} is refused")
    }

    private fun JsonElement?.isEmpty() = this == null || this is kotlinx.serialization.json.JsonNull ||
        (this is JsonArray && isEmpty()) || (this is JsonObject && isEmpty())

    /**
     * Reads the created container back and confirms the engine kept the sandbox. Podman's compatible API lists the
     * dropped capabilities one by one instead of `ALL`, so for Podman [libpod] (its own inspection) must show that the
     * container's bounding and effective sets hold nothing beyond what the role adds.
     */
    fun verify(inspect: JsonObject, spec: JsonObject, kind: EngineKind, libpod: JsonObject? = null) {
        fun need(condition: Boolean, why: String) { if (!condition) throw SandboxRefused("engine: $why") }
        val host = inspect.obj("HostConfig") ?: throw SandboxRefused("engine: no host configuration")
        val wanted = spec.obj("HostConfig")!!
        need((host["ReadonlyRootfs"] as? JsonPrimitive)?.booleanOrNull == true, "the root filesystem is not read-only")
        need((host["Privileged"] as? JsonPrimitive)?.booleanOrNull != true, "the container is privileged")
        need(host.strings("SecurityOpt").any { "no-new-privileges" in it }, "no-new-privileges was dropped")
        fun caps(values: List<String>) = values.map { it.uppercase().removePrefix("CAP_") }
        val allowed = wanted.strings("CapAdd").toSet()
        need(allowed.containsAll(caps(host.strings("CapAdd"))), "capabilities were added")
        when (kind) {
            EngineKind.DOCKER -> need(caps(host.strings("CapDrop")).contains("ALL"), "capabilities were not dropped")
            EngineKind.PODMAN -> {
                val own = libpod ?: throw SandboxRefused("engine: Podman's own inspection is missing")
                need(allowed.containsAll(caps(own.strings("BoundingCaps"))) && allowed.containsAll(caps(own.strings("EffectiveCaps"))),
                    "capabilities were not dropped")
            }
        }
        need(((host["PidsLimit"] as? JsonPrimitive)?.longOrNull ?: 0) > 0 && ((host["Memory"] as? JsonPrimitive)?.longOrNull ?: 0) > 0,
            "the process or memory limit was dropped")
        need(inspect.obj("Config")?.text("User") == spec.text("User"), "the user changed")
        // Podman reports a user-defined network as NetworkMode "bridge", so compare the attachments themselves.
        val networkMode = wanted.text("NetworkMode")
        val attached = inspect.obj("NetworkSettings")?.obj("Networks")?.keys?.sorted() ?: emptyList()
        if (networkMode == "none") need(attached.isEmpty() || attached == listOf("none"), "a network was attached")
        else need(attached == listOf(networkMode), "networks $attached were attached")
        val mounts = (inspect["Mounts"] as? JsonArray)?.map { it.jsonObject }
            ?.filter { it.text("Destination") !in setOf("/work", "/tmp") }?.map { "${it.text("Type")}:${it.text("Destination")}" }?.sorted() ?: emptyList()
        val expected = (wanted["Mounts"] as? JsonArray)?.map { it.jsonObject }?.map { "${it.text("Type")}:${it.text("Target")}" }?.sorted() ?: emptyList()
        need(mounts == expected, "mounts differ from the request: $mounts")
        // A volume asked for read-only must be read-only as the engine runs it.
        for (want in (wanted["Mounts"] as? JsonArray)?.map { it.jsonObject }.orEmpty()) {
            if ((want["ReadOnly"] as? JsonPrimitive)?.booleanOrNull != true) continue
            val got = (inspect["Mounts"] as? JsonArray)?.map { it.jsonObject }?.firstOrNull { it.text("Destination") == want.text("Target") }
            need(got != null && (got["RW"] as? JsonPrimitive)?.booleanOrNull == false, "the reader's volume is not read-only")
        }
    }
}
