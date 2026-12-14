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

/** The operating system the server runs on, which decides where its engine listens. */
enum class HostSystem {
    LINUX, MACOS, WINDOWS;

    companion object {
        fun of(osName: String): HostSystem = when {
            osName.startsWith("Mac", ignoreCase = true) || osName.startsWith("Darwin", ignoreCase = true) -> MACOS
            osName.startsWith("Windows", ignoreCase = true) -> WINDOWS
            else -> LINUX
        }

        fun current() = of(System.getProperty("os.name").orEmpty())
    }
}

/**
 * What WordPerch found. A settings screen shows this; it holds no path or account detail. [virtualMachine] is set
 * on macOS and Windows, where the engine runs its containers in a Linux virtual machine of the signed-in user.
 */
data class EngineFacts(
    val kind: EngineKind,
    val version: String,
    val apiVersion: String,
    val rootless: Boolean,
    val virtualMachine: Boolean = false,
    /** The engine's own architecture, as Go names it (`amd64`, `arm64`): the Linux VM's on macOS and Windows. */
    val architecture: String = "amd64",
)

/**
 * A place where an engine may be listening, and whether it belongs to this user (a rootless engine) or to root.
 * [virtualMachine] marks the per-user engines of macOS and Windows (Podman machine, Docker Desktop), whose root is
 * root only inside their own virtual machine. [namedPipe] marks a Windows named pipe such as `\\.\pipe\docker_engine`.
 */
data class EngineSocket(
    val kind: EngineKind,
    val path: Path,
    val rootless: Boolean,
    val virtualMachine: Boolean = false,
    val namedPipe: Boolean = false,
)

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

    const val NOT_RUNNING = "Docker or Podman is installed but not running on your server. Start it, then check again"
    const val NONE = "Needs Docker or Podman on your server"

    /**
     * The standard places for this computer's system (#179). [env] and [home] are read only to find this user's own
     * folders; nothing a reader or model sends reaches them.
     */
    fun standard(
        system: HostSystem = HostSystem.current(),
        env: (String) -> String? = System::getenv,
        home: String? = System.getProperty("user.home"),
    ): List<EngineSocket> = when (system) {
        HostSystem.LINUX -> candidates(env("XDG_RUNTIME_DIR")?.let(::absolute))
        HostSystem.MACOS -> macCandidates(home?.let(::absolute), env("TMPDIR")?.let(::absolute))
        HostSystem.WINDOWS -> windowsCandidates()
    }

    private fun absolute(text: String): Path? = runCatching { Path.of(text) }.getOrNull()?.takeIf { it.isAbsolute }

    /**
     * macOS (#179). Podman machine forwards its API to a socket in the user's temporary folder (Podman 5) or under
     * `~/.local/share/containers/podman/machine` (Podman 4). Docker Desktop listens at `~/.docker/run/docker.sock`.
     * The shared `/var/run/docker.sock` is only a link to some user's socket, so it is not considered.
     */
    fun macCandidates(home: Path?, tmpDir: Path?): List<EngineSocket> = buildList {
        fun vm(kind: EngineKind, path: Path) = add(EngineSocket(kind, path, rootless = false, virtualMachine = true))
        if (tmpDir != null && tmpDir.isAbsolute) vm(EngineKind.PODMAN, tmpDir.resolve("podman/podman-machine-default-api.sock"))
        if (home != null && home.isAbsolute) {
            val machine = home.resolve(".local/share/containers/podman/machine")
            vm(EngineKind.PODMAN, machine.resolve("podman.sock"))
            vm(EngineKind.PODMAN, machine.resolve("applehv/podman.sock"))
            vm(EngineKind.PODMAN, machine.resolve("qemu/podman.sock"))
            vm(EngineKind.DOCKER, home.resolve(".docker/run/docker.sock"))
        }
    }

    /**
     * Windows (#179). Podman machine and Docker Desktop serve the API on named pipes; the pipe's access list lets
     * only its owner (and, for Docker Desktop, the docker-users group) in. Podman may also answer on
     * `docker_engine` when Docker Desktop is absent; the engine's own version report then decides the kind.
     */
    fun windowsCandidates(): List<EngineSocket> = listOf(
        EngineKind.PODMAN to "podman-machine-default",
        EngineKind.DOCKER to "dockerDesktopLinuxEngine",
        EngineKind.DOCKER to "docker_engine",
    ).mapNotNull { (kind, name) ->
        // A path the platform cannot parse is skipped rather than stopping detection.
        runCatching { Path.of(PIPE_PREFIX + name) }.getOrNull()
            ?.let { EngineSocket(kind, it, rootless = false, virtualMachine = true, namedPipe = true) }
    }

    const val PIPE_PREFIX = "\\\\.\\pipe\\"

    /** The standard Linux sockets, in order of preference. */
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
     * itself rootless. A virtual-machine engine's socket must belong to [uid] too (a named pipe is guarded by its
     * access list instead); it may run as root inside its own machine, which is not root on this computer.
     * [transportFor] opens a socket; tests replace it.
     */
    fun detect(
        sockets: List<EngineSocket>,
        allowRootful: Boolean,
        uid: Int = currentUid(),
        present: (Path) -> Boolean = ::isSocket,
        owner: (Path) -> Int = ::socketOwner,
        transportFor: (EngineSocket) -> EngineTransport = ::transport,
    ): EngineStatus {
        var refused: String? = null
        var silent = false
        for (socket in sockets) {
            if (!present(socket.path)) continue
            val ownedByUser = socket.rootless || (socket.virtualMachine && !socket.namedPipe)
            if (ownedByUser && runCatching { owner(socket.path) }.getOrNull() != uid) continue
            val api = EngineApi(transportFor(socket))
            val facts = runCatching { describe(socket.kind, api) }.getOrNull()
            if (facts == null) { silent = true; continue }
            if (socket.virtualMachine) return EngineStatus.Ready(facts.copy(virtualMachine = true), api, null)
            if (socket.rootless && !facts.rootless) continue
            if (!facts.rootless) {
                if (!allowRootful) { refused = "Only a rootful ${name(facts.kind)} is available, and it is not allowed"; continue }
                return EngineStatus.Ready(facts, api, ROOTFUL_WARNING)
            }
            return EngineStatus.Ready(facts, api, null)
        }
        return EngineStatus.Unavailable(refused ?: if (silent) NOT_RUNNING else NONE)
    }

    /** The engine's version and whether it runs rootless, from its own API. Podman answering for Docker is named Podman. */
    fun describe(kind: EngineKind, api: EngineApi): EngineFacts {
        val version = api.json("GET", "/version").jsonObject
        val components = version["Components"]?.let { runCatching { it.jsonArray.mapNotNull { c -> c.jsonObject["Name"]?.jsonPrimitive?.contentOrNull } }.getOrNull() }
        @Suppress("NAME_SHADOWING")
        val kind = if (components.orEmpty().any { it.startsWith("Podman", ignoreCase = true) }) EngineKind.PODMAN else kind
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
        val architecture = when (val arch = version.text("Arch")) { "x86_64" -> "amd64"; "aarch64" -> "arm64"; else -> arch }
        return EngineFacts(kind, version.text("Version"), version.text("ApiVersion"), rootless, architecture = architecture)
    }

    private fun JsonObject.text(key: String) = this[key]?.jsonPrimitive?.contentOrNull?.take(40) ?: "unknown"
    private fun name(kind: EngineKind) = if (kind == EngineKind.PODMAN) "Podman" else "Docker"

    private fun isPipe(path: Path) = path.toString().startsWith(PIPE_PREFIX)

    private fun transport(socket: EngineSocket): EngineTransport =
        if (socket.namedPipe) NamedPipeTransport(socket.path.toString()) else UnixSocketTransport(socket.path)

    private fun isSocket(path: Path) = if (isPipe(path)) runCatching { java.io.File(path.toString()).exists() }.getOrDefault(false) else runCatching {
        Files.readAttributes(path, "unix:mode", LinkOption.NOFOLLOW_LINKS)["mode"] as Int and 0xF000 == 0xC000
    }.getOrDefault(false)

    private fun socketOwner(path: Path) = Files.getAttribute(path, "unix:uid", LinkOption.NOFOLLOW_LINKS) as Int

    /**
     * This process's user id. Linux reads `/proc/self`; macOS has none, so the owner of a new temporary file is
     * read. Windows has no user id (its pipes are guarded by their access lists), so -1.
     */
    fun currentUid(): Int = runCatching { Files.getAttribute(Path.of("/proc/self"), "unix:uid") as Int }.getOrElse {
        runCatching {
            val probe = Files.createTempFile("wp-uid", null)
            try { Files.getAttribute(probe, "unix:uid") as Int } finally { Files.deleteIfExists(probe) }
        }.getOrDefault(-1)
    }
}
