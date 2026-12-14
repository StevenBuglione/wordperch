package wordperch.intelligence.sandbox

import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

enum class EngineKind { PODMAN, DOCKER }

/** What WordPerch found. A settings screen shows this; it holds no path or account detail. */
data class EngineFacts(val kind: EngineKind, val version: String, val apiVersion: String, val rootless: Boolean)

/** A socket where an engine may be listening, and whether it belongs to this user (a rootless engine) or to root. */
data class EngineSocket(val kind: EngineKind, val path: Path, val rootless: Boolean)

sealed interface EngineStatus {
    /** An engine that runs agent programs. [warning] is set for a rootful engine and must be shown before use. */
    class Ready(val facts: EngineFacts, val api: EngineApi, val warning: String?) : EngineStatus {
        override fun toString() = "Ready(${facts.kind}, rootless=${facts.rootless})"
    }

    /** No engine WordPerch may use. [reason] is safe to show; agent tasks show "Needs Docker or Podman". */
    data class Unavailable(val reason: String) : EngineStatus
}

/**
 * Finds the container engine (#154). Rootless Podman is preferred, then rootless Docker. A rootful engine is used
 * only when the owner allows it, and then always with [ROOTFUL_WARNING]: access to its socket is root-equivalent.
 * Only the standard socket locations are considered, so nothing a reader or model sends can point WordPerch at a
 * different engine.
 */
object EngineDiscovery {
    const val ROOTFUL_WARNING = "The container engine runs as root. Anyone who can use it controls this computer. " +
        "Agent programs still run as an unprivileged user without capabilities, but prefer rootless Podman or Docker."

    /** The standard sockets, in order of preference. */
    fun candidates(runtimeDir: Path?): List<EngineSocket> = buildList {
        if (runtimeDir != null && runtimeDir.isAbsolute) {
            add(EngineSocket(EngineKind.PODMAN, runtimeDir.resolve("podman/podman.sock"), rootless = true))
            add(EngineSocket(EngineKind.DOCKER, runtimeDir.resolve("docker.sock"), rootless = true))
        }
        add(EngineSocket(EngineKind.PODMAN, Path.of("/run/podman/podman.sock"), rootless = false))
        add(EngineSocket(EngineKind.DOCKER, Path.of("/run/docker.sock"), rootless = false))
        add(EngineSocket(EngineKind.DOCKER, Path.of("/var/run/docker.sock"), rootless = false))
    }

    /**
     * The first usable engine among [sockets]. A rootless socket must belong to [uid] and the engine must report
     * itself rootless. [transportFor] opens a socket; tests replace it.
     */
    fun detect(
        sockets: List<EngineSocket>,
        allowRootful: Boolean,
        uid: Int = currentUid(),
        present: (Path) -> Boolean = ::isSocket,
        owner: (Path) -> Int = ::socketOwner,
        transportFor: (EngineSocket) -> EngineTransport = { UnixSocketTransport(it.path) },
    ): EngineStatus {
        var refused: String? = null
        for (socket in sockets) {
            if (!present(socket.path)) continue
            if (socket.rootless && owner(socket.path) != uid) continue
            val api = EngineApi(transportFor(socket))
            val facts = runCatching { describe(socket.kind, api) }.getOrNull() ?: continue
            if (socket.rootless && !facts.rootless) continue
            if (!facts.rootless) {
                if (!allowRootful) { refused = "Only a rootful ${name(facts.kind)} is available, and it is not allowed"; continue }
                return EngineStatus.Ready(facts, api, ROOTFUL_WARNING)
            }
            return EngineStatus.Ready(facts, api, null)
        }
        return EngineStatus.Unavailable(refused ?: "Needs Docker or Podman on your server")
    }

    /** The engine's version and whether it runs rootless, from its own API. */
    fun describe(kind: EngineKind, api: EngineApi): EngineFacts {
        val version = api.json("GET", "/version").jsonObject
        val info = api.json("GET", "/info").jsonObject
        val options = info["SecurityOptions"]?.let { runCatching { it.jsonArray.map { o -> o.jsonPrimitive.content } }.getOrNull() } ?: emptyList()
        var rootless = options.any { "rootless" in it }
        if (kind == EngineKind.PODMAN && !rootless) {
            // Podman's compatible /info may leave the option out, so ask its own API.
            rootless = runCatching {
                val reply = api.raw("GET", "/v4.0.0/libpod/info")
                val host = kotlinx.serialization.json.Json.parseToJsonElement(reply.text()).jsonObject["host"]!!.jsonObject
                host["security"]!!.jsonObject["rootless"]!!.jsonPrimitive.booleanOrNull == true
            }.getOrDefault(false)
        }
        return EngineFacts(kind, version.text("Version"), version.text("ApiVersion"), rootless)
    }

    private fun JsonObject.text(key: String) = this[key]?.jsonPrimitive?.contentOrNull?.take(40) ?: "unknown"
    private fun name(kind: EngineKind) = if (kind == EngineKind.PODMAN) "Podman" else "Docker"

    private fun isSocket(path: Path) = runCatching {
        Files.readAttributes(path, "unix:mode", LinkOption.NOFOLLOW_LINKS)["mode"] as Int and 0xF000 == 0xC000
    }.getOrDefault(false)

    private fun socketOwner(path: Path) = Files.getAttribute(path, "unix:uid", LinkOption.NOFOLLOW_LINKS) as Int

    fun currentUid(): Int = Files.getAttribute(Path.of("/proc/self"), "unix:uid") as Int
}
