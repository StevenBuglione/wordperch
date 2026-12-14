package wordperch.intelligence.sandbox

import java.net.URLEncoder
import java.security.SecureRandom
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject

/**
 * The one way WordPerch starts an agent program (#154). Every container passes [Sandbox.check] before it exists and
 * [Sandbox.verify] after the engine creates it, or it is removed unstarted. Without a usable engine nothing starts:
 * there is no host-process fallback.
 *
 * Each reader has a volume of their own per provider, named from a keyed digest of the reader so the engine's lists
 * never show who it belongs to. A networked agent sits on an internal network whose only way out is the egress proxy.
 * Images are local: the runtime never pulls one.
 *
 * [volumeKey] is the server's own secret for volume names; keep it stable or readers lose their sign-ins.
 */
class AgentRuntime(private val status: EngineStatus, volumeKey: ByteArray) {
    private val key = SecretKeySpec(volumeKey.copyOf(), "HmacSHA256")

    init {
        require(volumeKey.size >= 16) { "the volume key needs at least 16 bytes" }
    }

    override fun toString() = "AgentRuntime($status)"

    /** The engine to use, or the reason nothing can start. A rootful engine's warning stays on [EngineStatus.Ready]. */
    fun ready(): EngineStatus.Ready = when (status) {
        is EngineStatus.Ready -> status
        is EngineStatus.Unavailable -> throw SandboxRefused(status.reason)
    }

    private val api get() = ready().api

    /** The local image id for [reference]. A missing image is refused; nothing is downloaded. */
    fun image(reference: String): String {
        if (!IMAGE_REFERENCE.matches(reference) || ".." in reference) throw SandboxRefused("sandbox: not an image reference")
        val reply = api.call("GET", "/images/$reference/json", ok = setOf(200, 404))
        if (reply.status == 404) throw SandboxRefused("The image $reference is not on this server")
        val id = kotlinx.serialization.json.Json.parseToJsonElement(reply.text()).jsonObject["Id"]?.jsonPrimitive?.contentOrNull.orEmpty()
        return if (id.startsWith("sha256:")) id else "sha256:$id"
    }

    /** The name of [reader]'s volume for [provider]. Stable for one server key, and reveals nothing about the reader. */
    fun volumeName(provider: String, reader: String): String {
        checkProvider(provider)
        val mac = Mac.getInstance("HmacSHA256").apply { init(key) }
        val digest = mac.doFinal("$provider\u0000$reader".encodeToByteArray()).take(16).joinToString("") { "%02x".format(it) }
        return "${Sandbox.PREFIX}$provider-$digest"
    }

    /**
     * [reader]'s volume for [provider], created and given to the agent's user on first use. [image] is a local image
     * id with `/bin/sh`, used only for the fixed ownership step.
     */
    fun volume(provider: String, reader: String, image: String): String {
        val name = volumeName(provider, reader)
        if (api.call("GET", "/volumes/$name", ok = setOf(200, 404)).status == 200) return name
        api.call("POST", "/volumes/create", buildJsonObject {
            put("Name", name)
            putJsonObject("Labels") { put(Sandbox.LABEL, "volume"); put("${Sandbox.LABEL}.provider", provider) }
        }, ok = setOf(200, 201))
        try {
            val code = runToEnd(SandboxRun(SandboxRole.PREPARE, image, emptyList(), volume = name, provider = provider, memoryMiB = 64, processes = 16))
            if (code != 0) throw SandboxRefused("sandbox: the reader's volume could not be prepared ($code)")
        } catch (failure: Exception) {
            runCatching { removeVolume(provider, reader) }
            throw failure
        }
        return name
    }

    /** Removes [reader]'s volume for [provider], with any sign-in it holds. */
    fun removeVolume(provider: String, reader: String) {
        api.call("DELETE", "/volumes/${volumeName(provider, reader)}", ok = setOf(204, 404))
    }

    /** The internal network for [provider]'s agents: no route out except through the egress proxy. */
    fun internalNetwork(provider: String): String = network(provider, internal = true)

    /** The network the egress proxy uses to reach the internet. Agents never join it. */
    fun egressNetwork(provider: String): String = network(provider, internal = false)

    private fun network(provider: String, internal: Boolean): String {
        checkProvider(provider)
        val name = "${Sandbox.PREFIX}$provider-${if (internal) "int" else "out"}"
        val existing = api.call("GET", "/networks/$name", ok = setOf(200, 404))
        if (existing.status == 200) {
            val found = kotlinx.serialization.json.Json.parseToJsonElement(existing.text()).jsonObject
            if (found["Internal"]?.jsonPrimitive?.contentOrNull?.toBooleanStrictOrNull() != internal) {
                throw SandboxRefused("sandbox: the network $name exists with the wrong isolation")
            }
            return name
        }
        api.call("POST", "/networks/create", buildJsonObject {
            put("Name", name)
            put("Driver", "bridge")
            put("Internal", internal)
            put("CheckDuplicate", true)
            putJsonObject("Labels") { put(Sandbox.LABEL, "network"); put("${Sandbox.LABEL}.provider", provider) }
        }, ok = setOf(200, 201))
        return name
    }

    /** Starts [run] attached to its standard streams. The returned process removes the container when it ends. */
    fun start(run: SandboxRun): ContainerProcess {
        val id = create(run)
        try {
            val stream = api.attach(id)
            try {
                api.call("POST", "/containers/$id/start", ok = setOf(204, 304))
            } catch (failure: Exception) {
                stream.close()
                throw failure
            }
            return ContainerProcess(api, id, stream)
        } catch (failure: Exception) {
            discard(id)
            throw failure
        }
    }

    /** Runs a container without attaching and returns its exit code. Used for preparation. */
    private fun runToEnd(run: SandboxRun, seconds: Long = 60): Int {
        val id = create(run)
        try {
            api.call("POST", "/containers/$id/start", ok = setOf(204, 304))
            return api.json("POST", "/containers/$id/wait", timeoutSeconds = seconds).jsonObject["StatusCode"]!!.jsonPrimitive.int
        } finally {
            discard(id)
        }
    }

    private fun create(run: SandboxRun): String {
        checkProvider(run.provider)
        val spec = Sandbox.spec(run, ready().facts.kind)
        Sandbox.check(spec, run.role)
        val name = "${Sandbox.PREFIX}${run.provider}-${run.role.name.lowercase()}-${suffix()}"
        val created = api.json("POST", "/containers/create?name=$name", spec, ok = setOf(200, 201)).jsonObject
        val id = created["Id"]?.jsonPrimitive?.contentOrNull ?: throw EngineFailure("The engine created no container")
        try {
            val kind = ready().facts.kind
            val libpod = if (kind == EngineKind.PODMAN) {
                val reply = api.raw("GET", "/v4.0.0/libpod/containers/$id/json")
                if (reply.status != 200) throw SandboxRefused("engine: Podman did not describe the container")
                kotlinx.serialization.json.Json.parseToJsonElement(reply.text()).jsonObject
            } else null
            Sandbox.verify(api.json("GET", "/containers/$id/json").jsonObject, spec, kind, libpod)
        } catch (failure: Exception) {
            discard(id)
            throw failure
        }
        return id
    }

    private fun discard(id: String) {
        runCatching { api.call("DELETE", "/containers/$id?force=1&v=1", ok = setOf(200, 204, 404, 409)) }
    }

    /** Removes containers WordPerch left behind, for example after the server stopped mid-run. Call at startup only. */
    fun sweep(): Int {
        val filter = URLEncoder.encode("""{"label":["${Sandbox.LABEL}"]}""", Charsets.UTF_8)
        val found = api.json("GET", "/containers/json?all=1&filters=$filter").jsonArray
        var removed = 0
        for (container in found) {
            val labels = container.jsonObject["Labels"] as? JsonObject ?: continue
            if (labels[Sandbox.LABEL] == null) continue
            val id = container.jsonObject["Id"]?.jsonPrimitive?.contentOrNull ?: continue
            discard(id)
            removed++
        }
        return removed
    }

    companion object {
        private val IMAGE_REFERENCE = Regex("[a-z0-9][a-z0-9._/-]{0,200}(:[A-Za-z0-9._-]{1,128})?(@sha256:[0-9a-f]{64})?|sha256:[0-9a-f]{64}")
        private val PROVIDER = Regex("[a-z][a-z0-9]{0,23}")
        private val random = SecureRandom()

        private fun checkProvider(provider: String) {
            if (!PROVIDER.matches(provider)) throw SandboxRefused("sandbox: provider names are lowercase letters and digits")
        }

        private fun suffix() = ByteArray(6).also(random::nextBytes).joinToString("") { "%02x".format(it) }
    }
}
