package wordperch.intelligence.sandbox

import java.time.Duration
import java.time.Instant
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executors
import java.util.concurrent.ScheduledExecutorService
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/** One request the proxy refused, as the owner sees it: no content, headers or credentials, which it never sees. */
data class EgressRefusal(val time: String?, val method: String?, val host: String?, val port: String?, val reason: String?)

/**
 * One provider's egress proxy as the owner sees it (#176): whether it runs, which hosts it admits, how often the
 * server had to restart it and why, how many requests it admitted and refused, and the most recent refusals.
 */
data class EgressState(
    val provider: String,
    val status: Status,
    val hosts: List<String>,
    val openWeb: Boolean,
    /** When the running proxy started, or when the last start failed. */
    val since: Instant?,
    val restarts: Int,
    /** The last start or health-check failure, in the owner's words. */
    val problem: String?,
    val admitted: Long,
    val refused: Long,
    /** Most recent first, at most [EgressSupervisor.keep]. */
    val refusals: List<EgressRefusal>,
) {
    /** `STOPPED`: no agent has needed it yet. `RESTARTING`: it stopped and the server is starting it again. */
    enum class Status { STOPPED, RUNNING, RESTARTING, FAILED }
}

/**
 * The server's egress proxies, one per provider (#176). A proxy starts the first time a provider's agent needs one
 * ([url]); from then on [check] looks at each proxy every [every]: a proxy that stopped, or that is no longer on exactly
 * its provider's two networks, is replaced, and so is one whose policy changed. A start that fails is retried after a
 * growing pause, up to five minutes. The policy for each provider comes from [policy]: its declared hosts, and the
 * owner's open web choice. A provider without one gets no proxy, so its agents have no way out.
 *
 * The proxy's log reaches the owner only as counts and refusals (method, host, port, reason). It never holds content.
 */
class EgressSupervisor(
    private val runtime: AgentRuntime,
    private val image: () -> String,
    private val policy: (provider: String) -> EgressPolicy?,
    private val clock: () -> Instant = Instant::now,
    private val pause: (failures: Int) -> Duration = { failures ->
        Duration.ofSeconds(minOf(300L, 1L shl minOf(failures - 1, 9)))
    },
    val keep: Int = 20,
) : AutoCloseable {
    private class Slot(val provider: String) {
        var proxy: EgressProxy? = null
        var policy: EgressPolicy? = null
        var status = EgressState.Status.STOPPED
        var since: Instant? = null
        var restarts = 0
        var failures = 0
        var problem: String? = null
        var retryAt: Instant? = null
        val admitted = AtomicLong()
        val refused = AtomicLong()
        val refusals = ArrayDeque<EgressRefusal>()
    }

    private val slots = ConcurrentHashMap<String, Slot>()
    private var executor: ScheduledExecutorService? = null
    @Volatile private var closed = false

    /** The proxy's address for [provider]'s agents. Starts the proxy, or replaces one that is not healthy. */
    fun url(provider: String): String {
        val slot = slots.computeIfAbsent(provider, ::Slot)
        synchronized(slot) {
            ensure(slot, waitForPause = false)
            return slot.proxy?.url ?: throw SandboxRefused(slot.problem ?: "The egress proxy is not running")
        }
    }

    /** Looks at every proxy started so far, and replaces any that stopped, left its networks or whose policy changed. */
    fun check() {
        for (slot in slots.values) synchronized(slot) { runCatching { ensure(slot, waitForPause = true) } }
    }

    /** Every provider whose proxy has been asked for, plus any in [known] that has not, as [EgressState.Status.STOPPED]. */
    fun states(known: List<String> = emptyList()): List<EgressState> {
        val providers = (known + slots.keys).distinct()
        return providers.map { provider ->
            val slot = slots[provider]
            if (slot == null) {
                val planned = runCatching { policy(provider) }.getOrNull()
                EgressState(provider, EgressState.Status.STOPPED, planned?.hosts.orEmpty(), planned?.openWeb ?: false,
                    null, 0, null, 0, 0, emptyList())
            } else synchronized(slot) {
                val planned = slot.policy ?: runCatching { policy(provider) }.getOrNull()
                EgressState(provider, slot.status, planned?.hosts.orEmpty(), planned?.openWeb ?: false, slot.since,
                    slot.restarts, slot.problem, slot.admitted.get(), slot.refused.get(),
                    synchronized(slot.refusals) { slot.refusals.toList() })
            }
        }
    }

    /** Health checks on a daemon thread, every [every]. */
    @Synchronized
    fun start(every: Duration = Duration.ofSeconds(30)) {
        if (executor != null || closed) return
        executor = Executors.newSingleThreadScheduledExecutor { Thread(it, "egress-health").apply { isDaemon = true } }.also {
            it.scheduleWithFixedDelay({ runCatching { check() } }, every.toMillis(), every.toMillis(), TimeUnit.MILLISECONDS)
        }
    }

    @Synchronized
    override fun close() {
        closed = true
        executor?.shutdownNow()
        executor = null
        for (slot in slots.values) synchronized(slot) {
            slot.proxy?.let { runCatching { it.close() } }
            slot.proxy = null
            slot.status = EgressState.Status.STOPPED
        }
    }

    private fun ensure(slot: Slot, waitForPause: Boolean) {
        if (closed) throw SandboxRefused("The server is stopping")
        val now = clock()
        val wanted = policy(slot.provider)
        val running = slot.proxy
        if (wanted == null) {
            running?.let { runCatching { it.close() } }
            slot.proxy = null
            slot.status = EgressState.Status.FAILED
            slot.problem = "No hosts are declared for ${slot.provider}"
            throw SandboxRefused(slot.problem!!)
        }
        if (running != null) {
            val unhealthy = health(running)
            if (unhealthy == null && wanted == slot.policy) return
            runCatching { running.close() }
            slot.proxy = null
            if (unhealthy != null) {
                slot.restarts++
                slot.problem = unhealthy
                slot.status = EgressState.Status.RESTARTING
            }
        }
        if (waitForPause && slot.retryAt?.isAfter(now) == true) return
        try {
            val proxy = runtime.startEgress(slot.provider, image(), wanted) { event -> observe(slot, event) }
            slot.proxy = proxy
            slot.policy = wanted
            slot.status = EgressState.Status.RUNNING
            slot.since = now
            slot.failures = 0
            slot.retryAt = null
        } catch (failure: Exception) {
            slot.failures++
            slot.retryAt = now + pause(slot.failures)
            slot.status = EgressState.Status.FAILED
            slot.since = now
            slot.problem = "The proxy could not start: ${failure.message?.take(200) ?: failure::class.simpleName}"
            throw SandboxRefused(slot.problem!!)
        }
    }

    /** Why a running proxy is not healthy, or null. */
    private fun health(proxy: EgressProxy): String? {
        if (!proxy.running) return "The proxy stopped"
        val addresses = try { runtime.addresses(proxy.container) } catch (failure: Exception) {
            // Stopped and already removed (it runs with auto-remove): Docker answers 404, and Podman, while it is
            // still removing the container, 500 "no such container". Anything else means the engine stopped answering.
            val message = failure.message.orEmpty()
            return if ("returned 404" in message || "no such container" in message) "The proxy stopped"
                else "The container engine did not answer"
        }
        val internal = runtime.internalNetwork(proxy.provider)
        // A container the engine has stopped keeps its networks but loses its addresses, before its output ends.
        if (addresses.isNotEmpty() && addresses.values.all { it.isBlank() }) return "The proxy stopped"
        if (addresses.keys != setOf(internal, runtime.egressNetwork(proxy.provider))) return "The proxy left its networks"
        if (proxy.url != "http://${addresses.getValue(internal)}:${EgressProxy.PORT}") return "The proxy's address changed"
        return null
    }

    private fun observe(slot: Slot, event: EgressEvent) {
        when {
            event.event == "open" && event.decision == "allow" -> slot.admitted.incrementAndGet()
            event.decision == "deny" -> {
                slot.refused.incrementAndGet()
                synchronized(slot.refusals) {
                    slot.refusals.addFirst(EgressRefusal(event.time, event.method, event.host, event.port, event.reason))
                    while (slot.refusals.size > keep) slot.refusals.removeLast()
                }
            }
        }
    }
}
