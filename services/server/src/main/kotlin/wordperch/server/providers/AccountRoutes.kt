package wordperch.server.providers

import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot
import wordperch.study.ModelOption
import wordperch.study.providers.Provider
import java.math.BigDecimal
import java.net.URI

/**
 * One reader-account provider a study task can run on (#191): its sign-in entry (#101), the model it is fixed to,
 * and what a request costs the reader before the provider reports it. The same [ReaderProviders] serves the sign-in
 * routes and the study routes, so "one task per reader" holds across both.
 */
internal class AccountRoute(val entry: AiSignIns.Entry, val model: String, val charge: String) {
    val id get() = entry.id
    val choiceId get() = PREFIX + entry.id
    val connections get() = entry.connections

    /** A `:free` model costs the reader nothing: a comparison on it is named, never confirmed (#67). */
    val free get() = model.endsWith(":free")

    /** Whether a comparison on this route costs the reader: their credits or their plan's quota (#67). */
    val paid get() = connections.payer != "local" && !free

    /** The picker's option for a reader whose account is [state] (`connected` or `needs_sign_in`). */
    fun option(state: String) = ModelOption(
        choiceId, model, connections.label, connections.recipient, connections.tasks.sorted(),
        status = if (state == "connected") "ready" else state, billing = connections.payer,
    )

    companion object {
        const val PREFIX = "account:"
    }
}

/**
 * The reader-account providers the operator turned on. A study task reaches one only when the reader chose it in
 * Settings, by its `account:<id>` choice: "auto" stays on this server's own models, and nothing falls back from an
 * account to another provider or the other way round.
 */
internal class AccountRoutes(private val listed: List<AccountRoute> = emptyList()) {
    val signIns = AiSignIns(listed.map { it.entry })

    /** The routes readers may use now: the operator's list, less any the owner switched off, such as Claude (#155). */
    val routes: List<AccountRoute> get() = listed.filter { signIns.allowed(it.id) }

    fun choice(id: String): AccountRoute? = routes.firstOrNull { it.choiceId == id }

    companion object {
        val NONE = AccountRoutes()

        /** Providers an operator may list but that can't serve a reader yet, and why. */
        internal val waiting = mapOf(
            "codex" to "Codex runs only once its ChatGPT route qualifies (#170).",
            "openai" to "OpenAI API keys run only once their route qualifies (#170).",
        )

        /**
         * `WORDPERCH_AI_PROVIDERS` lists the providers readers may connect, such as `openrouter`. None are on by
         * default. A provider that isn't qualified is refused here, so it can never become reachable by mistake.
         *
         * OpenRouter needs the one route every request names (#172): `WORDPERCH_OPENROUTER_MODEL`, its endpoint tag
         * `WORDPERCH_OPENROUTER_ENDPOINT` and a price ceiling in dollars, `WORDPERCH_OPENROUTER_CEILING_USD`.
         *
         * Claude runs each reader's own plan in [claude], the agent runtime (#175). When that can't run Claude, the
         * route stays listed and every request is refused with the reason; nothing runs Claude any other way.
         */
        fun fromEnvironment(env: Map<String, String>, vault: CredentialVault, openRouterBase: URI? = null,
                            claude: ClaudeHosting? = null): AccountRoutes {
            val listed = env["WORDPERCH_AI_PROVIDERS"].orEmpty().split(',').map { it.trim().lowercase() }.filter { it.isNotEmpty() }
            require(listed.distinct() == listed) { "WORDPERCH_AI_PROVIDERS lists a provider twice." }
            return AccountRoutes(listed.map { id ->
                waiting[id]?.let { throw IllegalArgumentException("WORDPERCH_AI_PROVIDERS can't include $id yet. $it") }
                when (id) {
                    "openrouter" -> openRouter(env, vault, openRouterBase)
                    "claude" -> claude(requireNotNull(claude) { "WORDPERCH_AI_PROVIDERS: Claude needs the agent runtime." })
                    else -> throw IllegalArgumentException("WORDPERCH_AI_PROVIDERS: unknown provider $id.")
                }
            })
        }

        fun openRouter(env: Map<String, String>, vault: CredentialVault, base: URI? = null): AccountRoute {
            fun need(name: String) = requireNotNull(env[name]?.trim()?.takeIf(String::isNotEmpty)) { "Set $name for OpenRouter." }
            val route = RouterRoute(need("WORDPERCH_OPENROUTER_MODEL"), need("WORDPERCH_OPENROUTER_ENDPOINT"),
                BigDecimal(need("WORDPERCH_OPENROUTER_CEILING_USD")))
            val provider = if (base == null) OpenRouterProvider(VaultKeys(vault), route) else OpenRouterProvider(VaultKeys(vault), route, base)
            return openRouter(provider, route.model)
        }

        /**
         * Each reader's own Claude plan (#69, #175), on Claude's fixed Haiku model. The plan's own limits are what a
         * request uses, so its charge is `allowance`. The reader signs in with Claude's own code, pasted once.
         */
        fun claude(hosting: ClaudeHosting) = AccountRoute(
            AiSignIns.Entry("claude", ClaudeProvider.DECLARATION.label, "claude.ai",
                ReaderProviders(ClaudeProvider(hosting), Provider.CLAUDE), method = "paste_code"),
            wordperch.intelligence.claude.ClaudeModel.HAIKU.alias, charge = "allowance",
        )

        /** OpenRouter bills the reader's own credits: until it reports a cost, a request's charge is unknown. */
        fun openRouter(provider: OpenRouterProvider, model: String) = AccountRoute(
            AiSignIns.Entry("openrouter", "OpenRouter", "openrouter.ai", ReaderProviders(provider, Provider.OPENROUTER),
                method = "api_key", slot = VaultSlot.OPENROUTER),
            model, charge = "unknown",
        )
    }
}
