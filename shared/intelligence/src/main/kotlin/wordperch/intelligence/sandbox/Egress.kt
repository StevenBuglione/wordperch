package wordperch.intelligence.sandbox

import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/**
 * One line of the egress proxy's log: what was asked for and what the proxy decided. The proxy never sees request
 * content, because it only tunnels CONNECT to port 443 and never terminates TLS.
 */
data class EgressEvent(val event: String, val host: String?, val port: String?, val decision: String?, val reason: String?) {
    companion object {
        fun parse(line: String): EgressEvent? = runCatching {
            val json = Json.parseToJsonElement(line) as JsonObject
            fun text(key: String) = json[key]?.jsonPrimitive?.contentOrNull
            EgressEvent(text("event") ?: return null, text("host"), text("port"), text("decision"), text("reason"))
        }.getOrNull()
    }
}

/**
 * Which hosts the proxy lets an agent reach on port 443: the recipe's list, where `*.example.com` admits any name
 * below `example.com` but not `example.com` itself, or any public host name when the owner allows open web access.
 * Addresses that resolve to private, loopback or link-local networks are always refused by the proxy.
 */
sealed interface EgressPolicy {
    data class Hosts(val hosts: List<String>) : EgressPolicy {
        init {
            require(hosts.isNotEmpty() && hosts.all { HOST.matches(it) && !it.substringAfterLast('.').all(Char::isDigit) }) {
                "egress hosts must be lowercase host names"
            }
        }
    }
    data object OpenWeb : EgressPolicy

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
                EgressEvent.parse(line)?.let { event -> log += event; runCatching { listener(event) } }
            }
        }
    }

    /** Everything the proxy has reported so far. */
    val events: List<EgressEvent> get() = log.toList()
    val running get() = process.isAlive

    override fun toString() = "EgressProxy($provider)"

    override fun close() {
        process.destroy()
        reader.join(5_000)
    }

    companion object {
        const val PORT = 3128
        const val USER = "65534:65534"
    }
}

/**
 * Starts [provider]'s egress proxy from [image], a local image whose program takes `-listen`, `-allow` and `-open`
 * as in `tools/dev/opencode/egress`. It starts on the egress network, joins the internal network, and its address
 * there becomes the agents' `HTTPS_PROXY`.
 */
fun AgentRuntime.startEgress(provider: String, image: String, policy: EgressPolicy, listener: (EgressEvent) -> Unit = {}): EgressProxy {
    val internal = internalNetwork(provider)
    val outbound = egressNetwork(provider)
    val arguments = listOf("-listen", ":${EgressProxy.PORT}") + when (policy) {
        is EgressPolicy.Hosts -> listOf("-allow", policy.hosts.joinToString(","))
        EgressPolicy.OpenWeb -> listOf("-open")
    }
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
