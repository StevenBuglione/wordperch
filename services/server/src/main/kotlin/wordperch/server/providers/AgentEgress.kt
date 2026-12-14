package wordperch.server.providers

import java.security.SecureRandom
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EgressPolicy
import wordperch.intelligence.sandbox.EgressState
import wordperch.intelligence.sandbox.EgressSupervisor
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.buildBundledEgressImage
import wordperch.plugin.api.ProviderDeclaration

/**
 * Which hosts each agent program's proxy admits (#176). The hosts are the provider's own declaration, its
 * `HarnessRecipe.egress`, plus [hookHosts]: the `network:` hosts the owner granted to hooks (#108) of the plugin that
 * declares that same provider. Another plugin's hooks never widen it, and WordPerch's own providers have no hooks.
 * [openWeb] is the owner's open web choice for agent tasks, off unless turned on.
 */
internal class EgressPlans(
    private val declarations: () -> List<ProviderDeclaration>,
    private val hookHosts: (provider: String) -> List<String> = { emptyList() },
    private val openWeb: () -> Boolean = { false },
) {
    /** The providers that run an agent program, and so may need a proxy. */
    val providers: List<String> get() = declarations().filter { it.recipe != null }.map { it.id }

    fun label(provider: String): String = declarations().firstOrNull { it.id == provider }?.label ?: provider

    fun policy(provider: String): EgressPolicy? {
        val recipe = declarations().firstOrNull { it.id == provider }?.recipe ?: return null
        // A granted hook host that isn't a plain host name is left out rather than widening anything.
        val hooks = hookHosts(provider).map { it.trim().lowercase() }.filter { HOST.matches(it) }
        val hosts = (recipe.egress + hooks).distinct()
        return if (hosts.isEmpty() && !openWeb()) null else EgressPolicy(hosts, openWeb())
    }

    companion object {
        private val HOST = Regex("(\\*\\.)?[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*\\.[a-z][a-z0-9-]*")

        /** The providers WordPerch itself runs as agent programs (#88). */
        val builtIn: List<ProviderDeclaration> get() = listOf(ClaudeProvider.DECLARATION, CodexProvider.DECLARATION, OpenCodeProvider.DECLARATION)

        /** `WORDPERCH_AGENT_OPEN_WEB=on` lets agent tasks reach any public host beside their declared ones. */
        fun openWeb(env: Map<String, String>): Boolean = when (val value = env["WORDPERCH_AGENT_OPEN_WEB"]?.trim().orEmpty()) {
            "", "off" -> false
            "on" -> true
            else -> throw IllegalArgumentException("WORDPERCH_AGENT_OPEN_WEB must be on or off, not $value")
        }
    }
}

/**
 * The server's egress proxies (#176): one per provider, started the first time that provider's agent needs it,
 * health-checked every 30 seconds and restarted when it stops, leaves its networks or its hosts change. Agents
 * reach the internet only through [url].
 */
internal interface AgentEgress {
    /** The proxy address for [provider]'s agents. Throws [SandboxRefused] when it can't run. */
    fun url(provider: String): String
    /** Each provider's proxy, for the owner. */
    fun states(): List<Pair<String, EgressState>>

    companion object {
        /** No engine: nothing runs, and every provider shows as needing one. */
        fun none(plans: EgressPlans = EgressPlans({ emptyList() })) = object : AgentEgress {
            override fun url(provider: String) = throw SandboxRefused("Needs Docker or Podman on your server")
            override fun states() = emptyList<Pair<String, EgressState>>()
        }

        /** The server's own: the engine at its standard place, and the proxy that ships with the server. */
        fun system(env: Map<String, String>): AgentEgress {
            // Read once, so a mistyped setting stops the server at startup instead of the first task.
            val open = EgressPlans.openWeb(env)
            val plans = EgressPlans({ EgressPlans.builtIn }, openWeb = { open })
            val status = runCatching { EngineDiscovery.detect(EngineDiscovery.standard(env = { env[it]?.takeIf(String::isNotBlank) }), allowRootful = false) }
                .getOrNull() as? EngineStatus.Ready ?: return none(plans)
            // The proxy mounts no volume, so this key never names anything that lasts.
            val runtime = AgentRuntime(status, ByteArray(32).also(SecureRandom()::nextBytes))
            return Supervised(runtime, plans, image = lazyImage { runtime.buildBundledEgressImage() }).also { it.start() }
        }

        /** Builds the image once, the first time a proxy needs it; a failure is retried at the next start. */
        internal fun lazyImage(build: () -> String): () -> String {
            var built: String? = null
            return { synchronized(build) { built ?: build().also { built = it } } }
        }
    }

    class Supervised(runtime: AgentRuntime, private val plans: EgressPlans, image: () -> String) : AgentEgress, AutoCloseable {
        private val supervisor = EgressSupervisor(runtime, image, plans::policy)

        fun start() = supervisor.start()
        override fun url(provider: String) = supervisor.url(provider)
        override fun states() = supervisor.states(plans.providers).map { plans.label(it.provider) to it }
        override fun close() = supervisor.close()
    }
}
