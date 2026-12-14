package wordperch.server.providers

import java.nio.file.Files
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.PrepareImage
import wordperch.intelligence.sandbox.UpdateRecord

/**
 * `wordperch agents check` (#208): whether this build can offer each provider in `WORDPERCH_AI_PROVIDERS` on this
 * host, before the household update lists any. It never signs in, uses no account and changes no reader data.
 *
 * For an agent program it does what the server would: it finds the rootless engine, starts the egress proxy, then
 * builds, qualifies and verifies the program's image from the owner's installation. The image stays on the engine, so
 * the server's own first check finds it. Its ledger is temporary.
 *
 * The answer, one JSON object: `ready` and `reason` for each provider, and an `environment` failure (no engine, no
 * proxy, no image) that leaves every provider off, so the update never lists a provider the host can't run.
 */
internal object AgentCheck {
    /** Providers this build can list, and those that run in the agent runtime. */
    val SUPPORTED = listOf("openrouter", "claude", "codex")
    private val AGENTS = setOf("claude", "codex", "openrouter")

    /** The program each agent-backed provider runs: readers' OpenRouter keys run through OpenCode (#157). */
    private fun program(provider: String) = if (provider == "openrouter") OpenCodeProvider.PROGRAM else provider
    const val NO_ENGINE = "AI agents need a rootless Docker or Podman on this host, and none is ready"

    fun run(env: Map<String, String>, log: (String) -> Unit = {}): JsonObject {
        val listed = env["WORDPERCH_AI_PROVIDERS"].orEmpty().split(',').map { it.trim().lowercase() }.filter { it.isNotEmpty() }.distinct()
        val results = linkedMapOf<String, Pair<Boolean, String?>>()
        for (id in listed) results[id] = when {
            id in AccountRoutes.waiting -> false to AccountRoutes.waiting.getValue(id)
            id !in SUPPORTED -> false to "This build of WordPerch doesn't offer $id"
            id == "openrouter" -> listOf("WORDPERCH_OPENROUTER_MODEL", "WORDPERCH_OPENROUTER_ENDPOINT", "WORDPERCH_OPENROUTER_CEILING_USD")
                .filter { env[it].isNullOrBlank() }
                .let { missing -> if (missing.isEmpty()) null else false to "OpenRouter needs ${missing.joinToString()}" }
                // The server's own check of the route, so a ceiling of 0 or a malformed model is reported here.
                ?: runCatching { AccountRoutes.openRouterRoute(env) }.exceptionOrNull()?.let { false to (it.message ?: "invalid") }
                ?: if (env["WORDPERCH_OPENCODE_ARCHIVE"].isNullOrBlank()) false to AgentImages.OPENCODE_WAITING else true to null
            // Codex's image comes only from the archive the owner placed (#170): without it, only Codex waits.
            id == "codex" && env["WORDPERCH_CODEX_ARCHIVE"].isNullOrBlank() -> false to AgentImages.CODEX_WAITING
            else -> true to null
        }
        var environment: String? = null
        val facts = buildJsonObject {
            val agents = listed.filter { it in AGENTS && results[it]?.first == true }
            if (agents.isEmpty()) return@buildJsonObject
            environment = agentChecks(env, agents, results, log) { name, value -> put(name, value) }
        }
        return buildJsonObject {
            put("ready", environment == null && results.values.any { it.first })
            environment?.let { put("environment", it) }
            putJsonObject("providers") {
                for ((id, result) in results) putJsonObject(id) {
                    put("ready", environment == null && result.first)
                    (result.second ?: environment)?.let { put("reason", it) }
                }
            }
            for ((key, value) in facts) put(key, value)
        }
    }

    /** The engine, the proxy and each agent's image, in order. Returns why the host can't run agents, or null. */
    private fun agentChecks(
        env: Map<String, String>, agents: List<String>, results: MutableMap<String, Pair<Boolean, String?>>,
        log: (String) -> Unit, record: (String, String) -> Unit,
    ): String? {
        log("Looking for a rootless Docker or Podman")
        val status = runCatching { EngineDiscovery.detect(EngineDiscovery.standard(env = { env[it]?.takeIf(String::isNotBlank) }), allowRootful = false) }
            .getOrElse { return "The container engine could not be checked: ${it.message}" }
        if (status !is EngineStatus.Ready) return NO_ENGINE
        record("engine", "${status.facts.kind.name.lowercase()} ${status.facts.version}")
        log("Starting the egress proxy")
        val egress = AgentEgress.system(env)
        try {
            for (agent in agents) runCatching { egress.url(agent) }.onFailure {
                return "The egress proxy did not start: ${it.message ?: it.javaClass.simpleName}"
            }
            record("proxy", "started")
            val ledger = Files.createTempDirectory("wordperch-agent-check")
            val images = AgentImages.system(env + ("WORDPERCH_AGENT_UPDATES" to AgentImages.MANUAL), ledger) { runtime ->
                AgentImages.builtInPlans(runtime, env, AgentEgress.lazyImage { PrepareImage.bundled(runtime) }, { program -> egress.url(program) })
            }
            try {
                val managed = images as? AgentImages.Managed ?: return NO_ENGINE
                for (provider in agents) {
                    val agent = program(provider)
                    log("Building and qualifying the $agent image")
                    if (!managed.request(agent)) { results[provider] = false to "This build has no image recipe for $agent"; continue }
                    managed.settle()
                    val update = managed.last()[agent]
                    if (update == null || update.outcome !in setOf(UpdateRecord.Outcome.UPDATED, UpdateRecord.Outcome.UNCHANGED))
                        return "The $agent image did not qualify: " + (update?.reasons?.joinToString("; ")?.ifEmpty { null } ?: "no result")
                    val verified = runCatching { managed.verified(agent) }.getOrElse { return "The $agent image did not verify: ${it.message}" }
                    record("${agent}Version", verified.version)
                    record("${agent}Sha256", verified.sha256)
                    record("${agent}Image", verified.image)
                }
            } finally {
                (images as? AutoCloseable)?.close()
                ledger.toFile().deleteRecursively()
            }
        } finally {
            (egress as? AutoCloseable)?.close()
        }
        return null
    }
}
