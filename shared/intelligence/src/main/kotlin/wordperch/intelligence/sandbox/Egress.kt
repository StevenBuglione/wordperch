package wordperch.intelligence.sandbox

import java.nio.file.Files
import java.nio.file.Path
import java.security.MessageDigest
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/**
 * One line of the egress proxy's log, for [provider]: when, what was asked for, what the proxy decided and, for an
 * admitted request, which [mode] admitted it ("allowlist" for the recipe's hosts, "open" for the owner's open web
 * access). `close` lines carry the same request [id]. The proxy never sees request content, because it only tunnels
 * CONNECT to port 443 and never terminates TLS.
 */
data class EgressEvent(
    val event: String,
    val host: String?,
    val port: String?,
    val decision: String?,
    val reason: String?,
    val mode: String? = null,
    val id: Long? = null,
    val time: String? = null,
    val provider: String? = null,
    /** The request's method: `CONNECT`, or what a refused request tried. */
    val method: String? = null,
    /** On a `close` line: bytes sent up and received down, through the tunnel. */
    val up: Long? = null,
    val down: Long? = null,
) {
    companion object {
        fun parse(line: String, provider: String? = null): EgressEvent? = runCatching {
            val json = Json.parseToJsonElement(line) as JsonObject
            fun text(key: String) = json[key]?.jsonPrimitive?.contentOrNull
            EgressEvent(text("event") ?: return null, text("host"), text("port"), text("decision"), text("reason"),
                text("mode"), text("id")?.toLongOrNull(), text("time"), provider, text("method"),
                text("up")?.toLongOrNull(), text("down")?.toLongOrNull())
        }.getOrNull()
    }
}

/**
 * Which hosts the proxy lets an agent reach on port 443: the recipe's [hosts], where `*.example.com` admits any name
 * below `example.com` but not `example.com` itself, and, only when the owner turns on open web access for agent
 * tasks, any other public host name too. Each admitted request is logged with the mode that admitted it. Addresses
 * that resolve to private, loopback or link-local networks are always refused by the proxy.
 */
data class EgressPolicy(val hosts: List<String>, val openWeb: Boolean = false) {
    init {
        require(hosts.isNotEmpty() || openWeb) { "an egress policy needs hosts or open web access" }
        require(hosts.all { HOST.matches(it) && !it.substringAfterLast('.').all(Char::isDigit) }) {
            "egress hosts must be lowercase host names"
        }
    }

    /** The proxy's arguments for this policy. */
    internal val arguments: List<String>
        get() = (if (hosts.isEmpty()) emptyList() else listOf("-allow", hosts.joinToString(","))) + (if (openWeb) listOf("-open") else emptyList())

    companion object {
        private val HOST = Regex("(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+")
    }
}

/**
 * WordPerch's egress proxy for one provider (#154, #176): the only container on both the provider's internal network
 * and its egress network. Agents reach the internet only through [url]. Every request is logged to [events] and
 * passed to the listener; nothing a request carries is logged. [close] stops and removes the proxy.
 */
class EgressProxy internal constructor(
    val provider: String,
    val url: String,
    private val process: ContainerProcess,
    private val listener: (EgressEvent) -> Unit,
) : AutoCloseable {
    private val log = CopyOnWriteArrayList<EgressEvent>()
    private val reader = thread(isDaemon = true, name = "egress-log") {
        runCatching {
            process.inputStream.bufferedReader().forEachLine { line ->
                EgressEvent.parse(line, provider)?.let { event ->
                    // A supervised proxy runs for as long as the server does; keep only the recent lines here.
                    // The listener sees every one.
                    synchronized(log) { log += event; if (log.size > KEEP) log.subList(0, log.size - KEEP).clear() }
                    runCatching { listener(event) }
                }
            }
        }
    }

    /** Everything the proxy has reported so far. */
    val events: List<EgressEvent> get() = log.toList()
    val running get() = process.isAlive
    internal val container get() = process.container

    override fun toString() = "EgressProxy($provider)"

    override fun close() {
        process.destroy()
        reader.join(5_000)
    }

    companion object {
        const val PORT = 3128
        /** How many recent log lines [events] keeps. */
        const val KEEP = 1000
        const val USER = "65534:65534"
        const val LABEL = "dev.wordperch.egress.sha256"
    }
}

/**
 * Builds the proxy image from [binary], a static build of `tools/dev/opencode/egress`, `FROM scratch` with nothing else
 * in it. The tag and the `dev.wordperch.egress.sha256` label carry the binary's digest. Nothing is pulled.
 */
fun AgentRuntime.buildEgressImage(binary: Path): String = buildEgressImage(Files.readAllBytes(binary))

/**
 * Builds the proxy image from the static build that ships with the server for the engine's architecture
 * (`wordperch/agent/egress-linux-<arch>` on the classpath, built by `:services:server:egressJar`). Refused when this
 * server was built without it.
 */
fun AgentRuntime.buildBundledEgressImage(classLoader: ClassLoader = EgressProxy::class.java.classLoader): String {
    val architecture = ready().facts.architecture
    if (architecture !in setOf("amd64", "arm64")) throw SandboxRefused("The egress proxy is not built for $architecture engines")
    val bytes = classLoader.getResourceAsStream("wordperch/agent/egress-linux-$architecture")?.use { it.readBytes() }
        ?: throw SandboxRefused("This server was built without the egress proxy")
    return buildEgressImage(bytes)
}

/** Builds the proxy image from a static build of `tools/dev/opencode/egress`. */
fun AgentRuntime.buildEgressImage(bytes: ByteArray): String {
    val digest = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
    return buildImage("localhost/wordperch-egress:${digest.take(16)}", listOf(TarEntry("egress", bytes, 0x1ed)),
        EgressProxy.USER, listOf("/egress"), mapOf(EgressProxy.LABEL to digest))
}

/**
 * Starts [provider]'s egress proxy from [image], a local image whose program takes `-listen`, `-allow` and `-open`
 * as in `tools/dev/opencode/egress`. It starts on the egress network, joins the internal network, and its address
 * there becomes the agents' `HTTPS_PROXY`.
 */
fun AgentRuntime.startEgress(provider: String, image: String, policy: EgressPolicy, listener: (EgressEvent) -> Unit = {}): EgressProxy {
    val internal = internalNetwork(provider)
    val outbound = egressNetwork(provider)
    val arguments = listOf("-listen", ":${EgressProxy.PORT}") + policy.arguments
    val process = start(SandboxRun(SandboxRole.PROXY, image, arguments, entrypoint = listOf("/egress"),
        network = SandboxNetwork.Outbound(outbound), user = EgressProxy.USER, memoryMiB = 64, processes = 64, provider = provider))
    try {
        process.outputStream.close()
        connect(internal, process.container)
        val addresses = addresses(process.container)
        if (addresses.keys != setOf(internal, outbound)) throw SandboxRefused("engine: the proxy is on networks ${addresses.keys}")
        val address = addresses.getValue(internal)
        if (!Regex("[0-9]{1,3}(\\.[0-9]{1,3}){3}").matches(address)) throw SandboxRefused("engine: the proxy has no internal address")
        return EgressProxy(provider, "http://$address:${EgressProxy.PORT}", process, listener)
    } catch (failure: Exception) {
        process.destroy()
        throw failure
    }
}
