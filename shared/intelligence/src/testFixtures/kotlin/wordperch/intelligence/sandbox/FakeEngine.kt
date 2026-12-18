package wordperch.intelligence.sandbox

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.PipedInputStream
import java.io.PipedOutputStream
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import kotlinx.serialization.json.putJsonObject

/** One multiplexed frame as the engine sends it: stream 1 is standard output, 2 is standard error. */
fun frame(stream: Int, text: String): ByteArray = frame(stream, text.encodeToByteArray())

fun frame(stream: Int, payload: ByteArray): ByteArray {
    val size = payload.size
    return byteArrayOf(stream.toByte(), 0, 0, 0, (size ushr 24).toByte(), (size ushr 16).toByte(), (size ushr 8).toByte(), size.toByte()) + payload
}

/**
 * An engine in memory, answering the Engine API calls the runtime makes. It keeps images, volumes, networks and
 * containers, echoes a created container's settings back on inspection, and lets a test [tamper] with that echo
 * to play an engine that drops a setting. [onAttach], [onWait], [onStop] and [onKill] let a test play the program
 * inside a container, for example with a local stand-in process ([processStream]). Nothing here touches a real engine.
 */
class FakeEngine(
    var kind: EngineKind = EngineKind.PODMAN,
    var rootless: Boolean = true,
    var reportRootlessInCompat: Boolean = false,
    /** What `/version` reports as `Arch`, in the engine's own spelling. */
    var architecture: String = "x86_64",
) : EngineTransport {
    data class Call(val method: String, val path: String, val body: JsonElement?)

    // Asynchronous cleanup can append calls while a test is iterating the log.
    val calls: MutableList<Call> = java.util.concurrent.CopyOnWriteArrayList()
    val images = mutableMapOf("localhost/agent:1" to "sha256:" + "a".repeat(64), "alpine:3.22" to "b".repeat(64))
    val imageLabels = mutableMapOf<String, Map<String, String>>()
    /** Each image build: its tag and the Containerfile it was given. */
    val builds: MutableList<Pair<String, String>> = java.util.Collections.synchronizedList(mutableListOf())
    /** Set to make the next builds report this error, as an engine does in its build stream. */
    var buildError: String? = null
    val volumes: MutableSet<String> = java.util.Collections.synchronizedSet(mutableSetOf())
    val networks = mutableMapOf<String, Boolean>()
    val connected = mutableMapOf<String, MutableSet<String>>()
    val containers: MutableMap<String, JsonObject> = java.util.Collections.synchronizedMap(mutableMapOf())
    val created: MutableList<JsonObject> = java.util.Collections.synchronizedList(mutableListOf())
    val started: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())
    val removed: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())
    val killed: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())
    /** Containers the engine was asked to stop (`POST /containers/{id}/stop`), in order. */
    val stopped: MutableList<String> = java.util.Collections.synchronizedList(mutableListOf())
    var exitCode = 0
    var output: ByteArray = ByteArray(0)
    val stdin = ByteArrayOutputStream()
    var stdinEnded = false
    var tamper: (JsonObject) -> JsonObject = { it }
    var libpodTamper: (JsonObject) -> JsonObject = { it }
    /** Holds attached output open until the test releases it, to play a running container. */
    var outputSource: () -> InputStream = { ByteArrayInputStream(output) }
    var onAttach: ((id: String, spec: JsonObject) -> EngineStream)? = null
    var onWait: ((id: String) -> Int)? = null
    var onKill: ((id: String) -> Unit)? = null
    /** The container's stop signal and, after the grace period the call names, the kill. Without it a stop kills. */
    var onStop: ((id: String, graceSeconds: Long) -> Unit)? = null
    /** Files in each volume, by volume name and path inside it, as the archive API reads them. */
    val volumeFiles: MutableMap<String, MutableMap<String, ByteArray>> = java.util.concurrent.ConcurrentHashMap()
    /** Replaces [volumeFiles], for example to read a host folder that stands for a volume. */
    var onGetFile: ((volume: String, path: String) -> ByteArray?)? = null
    /** Files copied into each container's `/work`, by container and name, as Podman's archive upload writes them. */
    val staged: MutableMap<String, Map<String, ByteArray>> = java.util.concurrent.ConcurrentHashMap()
    private var next = 0

    val paths get() = calls.map { "${it.method} ${it.path.removePrefix("/v1.41").substringBefore('?')}" }

    private fun reply(status: Int, body: JsonElement? = null) =
        EngineReply(status, body?.let { Json.encodeToString(JsonElement.serializer(), it).encodeToByteArray() } ?: ByteArray(0))

    /** A build: the image id is the digest of the context, and the labels come from the Containerfile's LABEL lines. */
    private fun build(path: String, context: ByteArray): EngineReply {
        val tag = java.net.URLDecoder.decode(path.substringAfter("t=").substringBefore('&'), Charsets.UTF_8)
        val size = context.copyOfRange(124, 135).decodeToString().trim().toInt(8)
        val containerfile = context.copyOfRange(512, 512 + size).decodeToString()
        builds += tag to containerfile
        buildError?.let { return EngineReply(200, "{\"stream\":\"Step 1\"}\n{\"error\":${JsonPrimitive(it)}}\n".encodeToByteArray()) }
        val id = "sha256:" + java.security.MessageDigest.getInstance("SHA-256").digest(context).joinToString("") { "%02x".format(it) }
        images[tag] = id
        imageLabels[id] = containerfile.lines().filter { it.startsWith("LABEL ") }.associate { line ->
            val (k, v) = line.removePrefix("LABEL ").split("\"=\"", limit = 2)
            Json.decodeFromString<String>(k + "\"") to Json.decodeFromString<String>("\"" + v)
        }
        return EngineReply(200, "{\"stream\":\"Successfully built\"}\n".encodeToByteArray())
    }

    private fun imageId(reference: String): String? = images[reference] ?: images.values.firstOrNull { it == reference || "sha256:$it" == reference }

    @Synchronized
    override fun exchange(method: String, path: String, body: ByteArray?, timeoutSeconds: Long, contentType: String): EngineReply {
        val json = body?.takeIf { contentType == EngineTransport.JSON }?.let { Json.parseToJsonElement(it.decodeToString()) }
        calls += Call(method, path, json)
        if (method == "POST" && path.substringBefore('?').endsWith("/build")) return build(path, body ?: ByteArray(0))
        if (method == "GET" && path.substringBefore('?').removePrefix("/v1.41") == "/images/json") {
            val filter = java.net.URLDecoder.decode(path.substringAfter("filters=", ""), Charsets.UTF_8)
            val wanted = Regex("\"label\":\\[\"([^\"=]+)=([^\"]+)\"").find(filter)?.destructured
            return reply(200, buildJsonArray {
                for (id in images.values.toSortedSet()) {
                    val labels = imageLabels[id].orEmpty()
                    if (wanted != null && labels[wanted.component1()] != wanted.component2()) continue
                    add(buildJsonObject { put("Id", id); putJsonObject("Labels") { labels.forEach { (k, v) -> put(k, v) } } })
                }
            })
        }
        if (method == "DELETE" && path.substringBefore('?').removePrefix("/v1.41").startsWith("/images/")) {
            val reference = java.net.URLDecoder.decode(path.substringBefore('?').removePrefix("/v1.41").removePrefix("/images/"), Charsets.UTF_8)
            val id = imageId(reference) ?: return reply(404)
            images.entries.removeIf { it.key == reference || it.value == id }
            if (id !in images.values) imageLabels.remove(id)
            return reply(200, buildJsonArray { })
        }
        if (path.startsWith("/v4.0.0/libpod/containers/")) {
            val spec = containers[path.split('/')[4]] ?: return reply(404)
            return if (kind == EngineKind.PODMAN) reply(200, libpodTamper(libpodInspect(spec))) else reply(404)
        }
        if (path == "/v4.0.0/libpod/info") {
            return if (kind == EngineKind.PODMAN) reply(200, buildJsonObject {
                putJsonObject("host") { putJsonObject("security") { put("rootless", rootless) } }
            }) else reply(404)
        }
        val route = path.removePrefix("/v1.41")
        val bare = route.substringBefore('?')
        return when {
            method == "GET" && bare == "/version" -> reply(200, buildJsonObject { put("Version", "5.4.0"); put("ApiVersion", "1.41"); put("Arch", architecture) })
            method == "GET" && bare == "/info" -> reply(200, buildJsonObject {
                putJsonArray("SecurityOptions") {
                    add(JsonPrimitive("name=seccomp,profile=default"))
                    if (rootless && (kind == EngineKind.DOCKER || reportRootlessInCompat)) add(JsonPrimitive("name=rootless"))
                }
            })
            method == "GET" && bare.startsWith("/images/") -> imageId(bare.removePrefix("/images/").removeSuffix("/json"))?.let { id ->
                reply(200, buildJsonObject {
                    put("Id", id)
                    putJsonObject("Config") { putJsonObject("Labels") { imageLabels[id]?.forEach { (k, v) -> put(k, v) } } }
                })
            } ?: reply(404)
            method == "GET" && bare.startsWith("/volumes/") -> reply(if (bare.removePrefix("/volumes/") in volumes) 200 else 404, buildJsonObject { })
            method == "POST" && bare == "/volumes/create" -> {
                volumes += json!!.jsonObject["Name"]!!.jsonPrimitive.content
                reply(201, buildJsonObject { })
            }
            method == "DELETE" && bare.startsWith("/volumes/") -> {
                volumeFiles.remove(bare.removePrefix("/volumes/"))
                reply(if (volumes.remove(bare.removePrefix("/volumes/"))) 204 else 404)
            }
            method == "GET" && bare.startsWith("/networks/") -> networks[bare.removePrefix("/networks/")]
                ?.let { reply(200, buildJsonObject { put("Internal", it) }) } ?: reply(404)
            method == "POST" && bare == "/networks/create" -> {
                networks[json!!.jsonObject["Name"]!!.jsonPrimitive.content] = json.jsonObject["Internal"]!!.jsonPrimitive.content.toBoolean()
                reply(201, buildJsonObject { put("Id", "net") })
            }
            method == "POST" && bare.startsWith("/networks/") && bare.endsWith("/connect") -> {
                val network = bare.split('/')[2]
                val container = json!!.jsonObject["Container"]!!.jsonPrimitive.content
                if (network !in networks || container !in containers) reply(404)
                else { connected.getOrPut(container) { mutableSetOf() } += network; reply(200) }
            }
            method == "POST" && bare == "/containers/create" -> {
                val id = "c${next++}"
                containers[id] = json!!.jsonObject
                created += json.jsonObject
                reply(201, buildJsonObject { put("Id", id) })
            }
            method == "GET" && bare == "/containers/json" -> reply(200, buildJsonArray {
                containers.keys.forEach { id -> add(buildJsonObject { put("Id", id); put("Labels", containers.getValue(id)["Labels"]!!) }) }
            })
            method == "GET" && bare.endsWith("/json") && bare.startsWith("/containers/") -> {
                val id = bare.split('/')[2]
                containers[id]?.let { reply(200, tamper(inspect(id, it))) } ?: reply(404)
            }
            method == "PUT" && bare.endsWith("/archive") -> {
                val id = bare.split('/')[2]
                if (kind == EngineKind.DOCKER) return reply(400, buildJsonObject { put("message", "container rootfs is marked read-only") })
                if (id !in containers) return reply(404)
                staged[id] = Tar.read(body ?: ByteArray(0), 1 shl 20).associate { it.path to it.bytes }
                reply(200)
            }
            method == "GET" && bare.endsWith("/archive") -> {
                val volume = mountOf(bare.split('/')[2]) ?: return reply(404)
                val target = java.net.URLDecoder.decode(route.substringAfter("path=").substringBefore('&'), Charsets.UTF_8)
                val path = target.removePrefix(Sandbox.PROFILE + "/")
                val bytes = (onGetFile?.invoke(volume, path) ?: volumeFiles[volume]?.get(path)) ?: return reply(404)
                EngineReply(200, Tar.write(listOf(TarEntry(path.substringAfterLast('/'), bytes, 0x180, 1000, 1000))))
            }
            method == "POST" && bare.endsWith("/start") -> { started += bare.split('/')[2]; reply(204) }
            method == "POST" && bare.endsWith("/wait") -> {
                val id = bare.split('/')[2]
                reply(200, buildJsonObject { put("StatusCode", onWait?.invoke(id) ?: exitCode) })
            }
            method == "POST" && bare.endsWith("/stop") -> {
                val id = bare.split('/')[2]
                if (id !in containers) return reply(404)
                stopped += id
                val grace = route.substringAfter("t=", "10").substringBefore('&').toLongOrNull() ?: 10
                onStop?.invoke(id, grace) ?: run { killed += id; onKill?.invoke(id) }
                reply(204)
            }
            method == "POST" && bare.endsWith("/kill") -> {
                val id = bare.split('/')[2]
                killed += id
                onKill?.invoke(id)
                reply(204)
            }
            method == "DELETE" && bare.startsWith("/containers/") -> {
                val id = bare.split('/')[2]
                removed += id
                onKill?.invoke(id)
                reply(if (containers.remove(id) != null) 204 else 404)
            }
            else -> reply(500)
        }
    }

    /** The volume a container mounts, if any. */
    private fun mountOf(id: String): String? = containers[id]?.get("HostConfig")?.jsonObject?.get("Mounts")?.jsonArray
        ?.singleOrNull()?.jsonObject?.get("Source")?.jsonPrimitive?.content

    override fun upgrade(path: String): EngineStream {
        calls += Call("POST", path, null)
        val id = path.removePrefix("/v1.41").split('/')[2]
        onAttach?.let { attach -> return attach(id, containers.getValue(id)) }
        val input = outputSource()
        return EngineStream(input, stdin, { stdinEnded = true }, { runCatching { input.close() } })
    }

    /** What Podman's own API reports: the capability sets the container really has, or null when empty. */
    private fun libpodInspect(spec: JsonObject): JsonObject {
        val added = spec["HostConfig"]!!.jsonObject["CapAdd"]!!.jsonArray.map { JsonPrimitive("CAP_" + it.jsonPrimitive.content) }
        val caps = if (added.isEmpty()) JsonNull else JsonArray(added)
        return buildJsonObject { put("EffectiveCaps", caps); put("BoundingCaps", caps) }
    }

    /**
     * What a faithful engine reports for a container created from [spec]. Podman calls user networks "bridge" and
     * lists its default capabilities instead of "ALL".
     */
    private fun inspect(id: String, spec: JsonObject): JsonObject {
        val host = spec["HostConfig"]!!.jsonObject
        val network = host["NetworkMode"]!!.jsonPrimitive.content
        val podman = kind == EngineKind.PODMAN
        val attached = (if (network == "none") emptySet() else setOf(network)) + connected[id].orEmpty()
        return buildJsonObject {
            put("HostConfig", JsonObject(host + ("NetworkMode" to JsonPrimitive(if (podman && network != "none") "bridge" else network)) +
                ("CapDrop" to if (podman) JsonArray(listOf("CAP_CHOWN", "CAP_KILL", "CAP_SETUID").map { JsonPrimitive(it) }) else host["CapDrop"]!!) +
                ("CapAdd" to if (podman) JsonArray(emptyList()) else host["CapAdd"]!!)))
            putJsonObject("Config") { put("User", spec["User"]!!) }
            putJsonObject("NetworkSettings") {
                putJsonObject("Networks") {
                    attached.sorted().forEachIndexed { index, name -> putJsonObject(name) { put("IPAddress", "10.89.${index}.2") } }
                }
            }
            put("Mounts", JsonArray((host["Mounts"] as JsonArray).map { mount ->
                buildJsonObject {
                    put("Type", mount.jsonObject["Type"]!!); put("Destination", mount.jsonObject["Target"]!!)
                    put("RW", (mount.jsonObject["ReadOnly"] as? kotlinx.serialization.json.JsonPrimitive)?.content != "true")
                }
            }))
        }
    }

    companion object {
        /**
         * A local stand-in [process] seen through the engine's attach stream: its standard output and error become
         * multiplexed frames, and the stream's input is its standard input.
         */
        fun processStream(process: Process): EngineStream {
            val sink = PipedOutputStream()
            val source = PipedInputStream(sink, 1 shl 16)
            // One thread writes every frame and closes the pipe: a piped stream fails its reader as soon as the
            // thread that last wrote has ended, which would drop output one stream sends after the other ended.
            val frames = java.util.concurrent.LinkedBlockingQueue<ByteArray>()
            val end = ByteArray(0)
            fun pump(stream: Int, input: InputStream) = thread(isDaemon = true) {
                runCatching {
                    val buffer = ByteArray(8192)
                    while (true) {
                        val n = input.read(buffer)
                        if (n < 0) break
                        frames.put(frame(stream, buffer.copyOf(n)))
                    }
                }
                frames.put(end)
            }
            pump(1, process.inputStream)
            pump(2, process.errorStream)
            thread(isDaemon = true) {
                var open = 2
                runCatching {
                    while (open > 0) {
                        val next = frames.take()
                        if (next === end) open-- else { sink.write(next); sink.flush() }
                    }
                }
                runCatching { sink.close() }
            }
            return EngineStream(source, process.outputStream, { runCatching { process.outputStream.close() } }, {
                process.destroyForcibly()
                runCatching { source.close() }
            })
        }
    }
}
