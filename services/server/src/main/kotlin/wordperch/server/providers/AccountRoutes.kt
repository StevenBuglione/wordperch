package wordperch.server.providers

import wordperch.plugin.api.Draft
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.StudyItem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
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
internal class AccountRoute(
    val entry: AiSignIns.Entry, val model: String, val charge: String,
    /**
     * The provider makes one grounded explanation rather than study sets, as an agent program does (#170, #175). The
     * reader's Explain still reaches it: [run] asks for that one explanation of the passages and hands it back as
     * a one-item set, which core grounds again like any other.
     */
    val explainsOnly: Boolean = false,
    /**
     * Readers' OpenRouter keys through OpenCode (#157, #207): while a reader's Free models only is on, their acceptance
     * of the free models' terms is their consent to send, and a free request spends nothing, so no spend approval
     * applies. Turned off, the route may spend and their approval with its limits does (#17).
     */
    val freeTerms: Boolean = false,
    /**
     * The reader may pick this account's model for each chat answer (#241): OpenRouter's, from its public list. Other
     * accounts run their one model.
     */
    val choosesModel: Boolean = false,
    /** Whether [reader] may pick [model] on this account for one answer (#241). */
    val accepts: (reader: String, model: String) -> Boolean = { _, _ -> false },
    /**
     * Every model this account offers [reader] for the chat's model menu (#241), its own first; empty when it lists
     * only its one model. OpenRouter's comes from its public list instead.
     */
    val models: (reader: String) -> List<wordperch.study.AiModel> = { emptyList() },
) {
    val id get() = entry.id
    val choiceId get() = PREFIX + entry.id
    val connections get() = entry.connections

    /** Runs [request] for [reader] on this route, with [receipt] settled as the provider reports. */
    suspend fun run(reader: String, request: TaskRequest, receipt: TaskReceipt = TaskReceipt.NONE): TaskResult {
        val study = request.study
        if (!explainsOnly || request.task != "explain" || study == null) return connections.run(reader, request, receipt)
        // Only the plain lens is one explanation; the others ask for a set this provider doesn't make.
        if (study.mode != "explain" || (study.lens ?: "meaning") != "meaning" || request.passages.isEmpty())
            throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val single = TaskRequest(reader, "explain", listOf(request.passages.joinToString("\n\n")), request.language,
            request.model, request.locator, onReference = request.onReference, maxCost = request.maxCost)
        val result = connections.run(reader, single, receipt)
        val answer = result.draft as? Draft.Explanation ?: throw ProviderFailure(ProviderProblem.FAILED, "ungrounded")
        val passage = request.passages.indexOfFirst { answer.evidence in it }
        // Evidence that runs across two passages is still the reader's text, but no one passage holds it: no quote.
        val item = if (passage >= 0) StudyItem(passage, "Meaning", answer.meaning, quote = answer.evidence)
            else StudyItem(0, "Meaning", answer.meaning)
        return TaskResult(Draft.StudySet(listOf(item)), result.usage)
    }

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
internal class AccountRoutes(
    private val listed: List<AccountRoute> = emptyList(),
    /**
     * Accounts a reader may connect that no task runs on here, such as OpenRouter for OpenCode (#207): OpenCode in the
     * agent runtime runs them (#157). They have a sign-in, a vault slot and consent, but no `account:` choice.
     */
    private val signInOnly: List<AiSignIns.Entry> = emptyList(),
    /** The operator's ChatGPT voice (#170), on the same Codex provider as their plan, when Codex is listed. */
    val voice: CodexVoice? = null,
) {
    val signIns = AiSignIns(listed.map { it.entry } + signInOnly)

    /** The routes readers may use now: the operator's list, less any the owner switched off, such as Claude (#155). */
    val routes: List<AccountRoute> get() = listed.filter { signIns.allowed(it.id) }

    fun choice(id: String): AccountRoute? = routes.firstOrNull { it.choiceId == id }

    /** The routes [reader] may pick: ChatGPT through Codex only for the operator (#170). */
    fun routesFor(reader: String): List<AccountRoute> = routes.filter { it.entry.notFor(reader) == null }
    /** The operator's list with the owner's own choices from Admin (#207). */
    operator fun plus(other: AccountRoutes) = AccountRoutes(listed + other.listed, signInOnly + other.signInOnly, voice ?: other.voice)

    /**
     * What the server's environment route for readers' OpenRouter keys needs (#157): the store holding each reader's
     * Free models only choice and acceptance, and OpenCode with each reader's own route.
     */
    class Readers(val store: wordperch.server.install.Store,
                  val openCode: (OpenRouterProvider, ReaderRoute) -> IntelligenceProvider)

    companion object {
        val NONE = AccountRoutes()

        /** Providers an operator may list but that can't serve a reader yet, and why. */
        internal val waiting = mapOf(
            "openai" to "OpenAI API keys run only once their route qualifies (#170).",
        )

        /**
         * `WORDPERCH_AI_PROVIDERS` lists the providers readers may connect, such as `openrouter`. None are on by
         * default. A provider that isn't qualified is refused here, so it can never become reachable by mistake.
         *
         * OpenRouter needs the one route every request names (#172): `WORDPERCH_OPENROUTER_MODEL`, its endpoint tag
         * `WORDPERCH_OPENROUTER_ENDPOINT` and a price ceiling in dollars, `WORDPERCH_OPENROUTER_CEILING_USD`. A reader's
         * OpenRouter key runs only through OpenCode in the agent runtime ([openCode], #157), and only on a free endpoint:
         * the in-process route is the lab's alone.
         *
         * Claude runs each reader's own plan in [claude], the agent runtime (#175). When that can't run Claude, the
         * route stays listed and every request is refused with the reason; nothing runs Claude any other way.
         *
         * `codex` is the operator's own ChatGPT plan through Codex (#170), from [codex] on the same agent runtime. It
         * serves only the reader [operator] names, from the owner's switch; while that is off, nobody sees it.
         */
        fun fromEnvironment(env: Map<String, String>, vault: CredentialVault, openRouterBase: URI? = null,
                            claude: ClaudeHosting? = null, codex: ((CredentialVault) -> CodexProvider)? = null,
                            operator: () -> String? = { null },
                            openCode: ((OpenRouterProvider) -> IntelligenceProvider)? = null,
                            speaker: () -> String? = { null },
                            off: ((provider: String, reason: String) -> Unit)? = null,
                            readers: Readers? = null): AccountRoutes {
            val named = env["WORDPERCH_AI_PROVIDERS"].orEmpty().split(',').map { it.trim().lowercase() }.filter { it.isNotEmpty() }
            // With [off], a provider whose settings are wrong stays off with its reason, and the others still run: an
            // optional provider never stops the server. Without it, the first mistake is thrown.
            fun <T : Any> guarded(id: String, build: () -> T?): T? = if (off == null) build() else try { build() }
                catch (failure: IllegalArgumentException) { off(id, failure.message ?: "its settings are invalid"); null }
            if (named.distinct() != named) guarded<Unit>("WORDPERCH_AI_PROVIDERS") {
                throw IllegalArgumentException("WORDPERCH_AI_PROVIDERS lists a provider twice.")
            }
            val listed = named.distinct()
            // One Codex provider serves both the plan and its voice, so they share each reader's single step.
            val codexProvider = if ("codex" !in listed || "codex" in waiting) null else guarded("codex") {
                requireNotNull(codex) { "WORDPERCH_AI_PROVIDERS: Codex needs the agent runtime." }(vault)
            }
            return AccountRoutes(listed.mapNotNull { id ->
                guarded(id) {
                    waiting[id]?.let { throw IllegalArgumentException("WORDPERCH_AI_PROVIDERS can't include $id yet. $it") }
                    when (id) {
                        // The household's route: readers' modes, their acceptance and the operator's named endpoint.
                        "openrouter" -> if (readers != null) openRouterRoute(env).let { route ->
                            readersOpenCode(readers.store, vault, { wordperch.server.admin.ReaderOpenCode(true, route.model, fixed = true) },
                                openRouterBase, readers.openCode, named = route)
                        } else openRouter(env, vault, requireNotNull(openCode) {
                            "WORDPERCH_AI_PROVIDERS: OpenRouter runs only through OpenCode, which needs the agent runtime."
                        }, openRouterBase)
                        "claude" -> claude(requireNotNull(claude) { "WORDPERCH_AI_PROVIDERS: Claude needs the agent runtime." })
                        // Already reported when its provider couldn't be made.
                        "codex" -> codexProvider?.let { codex(it, operator) }
                        else -> throw IllegalArgumentException("WORDPERCH_AI_PROVIDERS: unknown provider $id.")
                    }
                }
            }, voice = codexProvider?.let { CodexVoice(it, speaker, operator) })
        }

        /**
         * Readers' OpenRouter keys (#157): [openCode] runs every task through OpenCode, with [OpenRouterProvider] doing
         * only the checks, the key and the reconciliation, and refusing any endpoint with a price.
         */
        fun openRouter(env: Map<String, String>, vault: CredentialVault, openCode: (OpenRouterProvider) -> IntelligenceProvider,
                       base: URI? = null): AccountRoute = openRouter(openRouterRoute(env), vault, openCode, base)

        /**
         * The operator's one OpenRouter route from the environment, or why it can't run, in words an operator can act
         * on. `wordperch agents check` asks the same, so the household update reports a mistake before a build starts.
         */
        fun openRouterRoute(env: Map<String, String>): RouterRoute {
            fun need(name: String) = requireNotNull(env[name]?.trim()?.takeIf(String::isNotEmpty)) { "Set $name for OpenRouter." }
            val model = need("WORDPERCH_OPENROUTER_MODEL")
            val endpoint = need("WORDPERCH_OPENROUTER_ENDPOINT")
            val raw = need("WORDPERCH_OPENROUTER_CEILING_USD")
            val ceiling = raw.toBigDecimalOrNull()?.takeIf { it.signum() > 0 && it <= BigDecimal.ONE }
                ?: throw IllegalArgumentException("WORDPERCH_OPENROUTER_CEILING_USD is $raw: it must be more than 0 and at " +
                    "most 1 US dollar, such as 0.01. It is the most one request may cost.")
            require(endpoint != RouterRoute.ANY) { "WORDPERCH_OPENROUTER_ENDPOINT must name one endpoint tag, such as meta." }
            // Readers' keys run only free models on the operator's route; a paid one is each reader's own choice.
            require(model.endsWith(":free")) { "WORDPERCH_OPENROUTER_MODEL is $model: it must be a free model, such as meta/muse-ember-1.1:free." }
            return try { RouterRoute(model, endpoint, ceiling) } catch (failure: IllegalArgumentException) {
                throw IllegalArgumentException(when (failure.message) {
                    "model" -> "WORDPERCH_OPENROUTER_MODEL is $model: it must name one OpenRouter model, such as meta/muse-ember-1.1:free."
                    "endpoint" -> "WORDPERCH_OPENROUTER_ENDPOINT is $endpoint: it must name one endpoint tag, such as meta."
                    else -> "OpenRouter's route can't run: ${failure.message}."
                })
            }
        }

        /** [route] for readers, through OpenCode only (#157): [OpenRouterProvider] checks, holds the key and reconciles. */
        fun openRouter(route: RouterRoute, vault: CredentialVault, openCode: (OpenRouterProvider) -> IntelligenceProvider,
                       base: URI? = null): AccountRoute {
            val router = OpenRouterProvider(VaultKeys(vault), route, base ?: URI("https://openrouter.ai/api/v1"), freeOnly = true)
            return openRouter(openCode(router), route.model)
        }

        /**
         * Each reader's own Claude plan (#69, #175), on Haiku unless they pick Sonnet or Opus in the chat (#241): Claude
         * Code runs the newest model of that family the plan offers. The plan's own limits are what a request uses, so
         * its charge is `allowance`. The reader signs in with Claude's own code, pasted once.
         */
        fun claude(hosting: ClaudeHosting) = AccountRoute(
            AiSignIns.Entry("claude", ClaudeProvider.DECLARATION.label, "claude.ai",
                ReaderProviders(ClaudeProvider(hosting), Provider.CLAUDE), method = "paste_code"),
            wordperch.intelligence.claude.ClaudeModel.HAIKU.alias, charge = "allowance", explainsOnly = true,
            choosesModel = true,
            accepts = { _, model -> wordperch.intelligence.claude.ClaudeModel.of(model) != null },
            models = { _ -> claudeModels },
        )

        /** Claude's families as the chat's model menu lists them (#241), Haiku first as the route's own. */
        val claudeModels = wordperch.intelligence.claude.ClaudeModel.entries.map {
            wordperch.study.AiModel(it.alias, it.label, description = it.about, context = 200_000, reasoning = true, vision = true)
        }

        /**
         * What the chat's model menu lists for a ChatGPT plan (#241): Codex's own choice first, then every model Codex
         * listed for the plan; only the first until Codex has run once for this reader.
         */
        fun codexModels(provider: CodexProvider, reader: String): List<wordperch.study.AiModel> {
            val listed = provider.choices(reader)
            if (listed.isEmpty()) return emptyList()
            return listOf(wordperch.study.AiModel(provider.routeModel, CODEX_DEFAULT_LABEL, description = CODEX_DEFAULT_ABOUT)) +
                listed.map { wordperch.study.AiModel(it.slug, it.label, description = it.description, context = it.context,
                    reasoning = it.reasoning, vision = it.vision) }
        }
        const val CODEX_DEFAULT_LABEL = "Codex's choice"
        const val CODEX_DEFAULT_ABOUT = "Codex picks the model for your plan."

        /** Why a reader who doesn't operate the server can't connect ChatGPT through Codex yet (#170). */
        const val CODEX_NOT_FOR_YOU = "Not available for your account yet. Only the person who runs this server can " +
            "use their ChatGPT plan here until OpenAI says how other people's accounts may run on a shared server."

        /**
         * The operator's own ChatGPT plan through Codex (#170): one text Explain, run in the agent sandbox. [operator]
         * names the reader who operates the server, read from the owner's switch on every request, so turning it off
         * stops the route at once. Everyone else sees it listed as not for them, and every step refuses them.
         */
        fun codex(provider: CodexProvider, operator: () -> String?): AccountRoute {
            val isOperator = { reader: String -> operator() == reader }
            return AccountRoute(
                AiSignIns.Entry("codex", "ChatGPT", "auth.openai.com",
                    ReaderProviders(provider, Provider.CHATGPT, operator = isOperator),
                    method = "device_code", slot = VaultSlot.CODEX,
                    notFor = { reader -> if (isOperator(reader)) null else CODEX_NOT_FOR_YOU }),
                // Codex picks its own model unless one qualifies or the reader picks one its plan lists (#241); its cost is
                // the plan's allowance.
                provider.routeModel, charge = "allowance", explainsOnly = true, choosesModel = true,
                accepts = { reader, model -> provider.choices(reader).any { it.slug == model } },
                models = { reader -> codexModels(provider, reader) },
            )
        }

        /**
         * The owner's choice in Admin → AI (#207): readers may connect OpenCode, with their own OpenRouter key as its
         * first service. Used when the environment doesn't list OpenRouter, so a household turns this on without
         * editing any file. Nothing here answers a task: OpenCode in the agent runtime does (#157), so the key is
         * checked by OpenRouter, kept in the reader's vault and allowed with spend limits, and no `account:` choice is
         * offered until that route is registered.
         */
        fun fromSettings(store: wordperch.server.install.Store, vault: CredentialVault, base: URI? = null,
                         openCode: ((OpenRouterProvider, ReaderRoute) -> IntelligenceProvider)? = null): AccountRoutes {
            val owner = wordperch.server.admin.ServerSettings.readerOpenCode(store)
            if (!owner.on) return NONE
            if (openCode != null) return AccountRoutes(listOf(readersOpenCode(store, vault,
                { wordperch.server.admin.ServerSettings.readerOpenCode(store) }, base, openCode)))
            // The key check needs only OpenRouter's /key; this route is never sent a task.
            val signInOnly = RouterRoute(wordperch.server.admin.DEFAULT_FREE_MODEL, "free", BigDecimal("0.01"), Retention.FREE_SAMPLE)
            val keys = VaultKeys(vault)
            val provider = if (base == null) OpenRouterProvider(keys, signInOnly) else OpenRouterProvider(keys, signInOnly, base)
            return AccountRoutes(signInOnly = listOf(AiSignIns.Entry("openrouter", "OpenRouter", "openrouter.ai",
                ReaderProviders(provider, Provider.OPENROUTER), method = "api_key", slot = VaultSlot.OPENROUTER,
                harness = "opencode", cost = OPENCODE_COST, dataHandling = OPENCODE_DATA)))
        }

        /**
         * Readers' OpenRouter keys through OpenCode (#157), as the owner turned them on (#207). Each task runs on one
         * endpoint, named in every request, with no fallbacks:
         * - Free models only on (the default): the reader's own `:free` model, or the owner's, on the first endpoint
         *   whose every price is zero, which may keep what it's sent. Only once the reader accepted that; a busy free
         *   model is `openrouter_free_busy`, never a paid one.
         * - Off, as the reader chose: the same model's paid variant, zero-retention only, on its cheapest endpoint,
         *   billed to the reader's own key within their limit for one request and the key's own credit limit.
         */
        private fun readersOpenCode(store: wordperch.server.install.Store, vault: CredentialVault,
                                    owner: () -> wordperch.server.admin.ReaderOpenCode, base: URI?,
                                    openCode: (OpenRouterProvider, ReaderRoute) -> IntelligenceProvider,
                                    named: RouterRoute? = null): AccountRoute {
            val api = base ?: URI("https://openrouter.ai/api/v1")
            val keys = VaultKeys(vault)
            fun preferences(reader: String) = store.transaction { db -> Intelligence.preferences(db, reader).settings }
            // The operator's own route names its free model's endpoint and ceiling; any other free model takes its first
            // endpoint at no price.
            fun free(model: String) = OpenRouterProvider(keys, if (named != null && model == named.model)
                RouterRoute(model, named.endpoint, named.ceilingUsd, Retention.FREE_SAMPLE)
                else RouterRoute(model, RouterRoute.ANY, FREE_CEILING, Retention.FREE_SAMPLE), api, freeOnly = true)
            // The reader's own limit for one request bounds a paid task, within the operator's ceiling if one is named.
            fun zeroRetention(model: String) = OpenRouterProvider(keys, RouterRoute(model, RouterRoute.ANY, named?.ceilingUsd ?: BigDecimal.ONE), api)
            val first = owner().freeModel.takeIf(wordperch.server.admin.ReaderOpenCode::isFreeModel) ?: wordperch.server.admin.DEFAULT_FREE_MODEL
            val provider = openCode(free(first)) { reader, model ->
                val settings = preferences(reader)
                val now = owner()
                // A model picked for this answer (#241): a free one on its free endpoint, a paid one only once the reader
                // turned Free models only off, and then zero-retention only.
                when {
                    model != null && wordperch.server.admin.ReaderOpenCode.isFreeModel(model) -> free(model)
                    model != null && settings.openRouterFreeOnly -> throw ProviderFailure(ProviderProblem.UNSUPPORTED, "only free models run here")
                    model != null -> zeroRetention(model)
                    else -> now.freeModelFor(settings)?.let(::free)
                        ?: zeroRetention((settings.openRouterFreeModel?.takeIf(wordperch.server.admin.ReaderOpenCode::isFreeModel)
                            ?: now.freeModel).removeSuffix(":free"))
                }
            }
            val check = { reader: String -> owner().refusal(preferences(reader)) }
            // While Free models only is on, OpenRouter's rate limit or no free endpoint means free models are busy.
            val explain = { reader: String, reason: String ->
                if (reason == "openrouter_quota" && preferences(reader).openRouterFreeOnly) FREE_BUSY else reason
            }
            return AccountRoute(AiSignIns.Entry("openrouter", "OpenRouter", "openrouter.ai",
                ReaderProviders(provider, Provider.OPENROUTER, precheck = check, explain = explain), method = "api_key",
                slot = VaultSlot.OPENROUTER, harness = "opencode", cost = OPENCODE_COST, dataHandling = OPENCODE_DATA),
                owner().freeModel, charge = "unknown", freeTerms = true, choosesModel = true,
                accepts = { _, model -> OPENROUTER_MODEL.matches(model) })
        }

        /** An OpenRouter model id: `vendor/model`, optionally with a variant such as `:free`. */
        private val OPENROUTER_MODEL = Regex("""[A-Za-z0-9][A-Za-z0-9_.-]{0,79}/[A-Za-z0-9][A-Za-z0-9_.:-]{0,119}""")

        /** Free models are busy: a rate limit, or no free endpoint up. Nothing ran. */
        const val FREE_BUSY = "openrouter_free_busy"
        private val FREE_CEILING = BigDecimal("0.01")

        /** What a reader's OpenRouter key through OpenCode costs and sends, while Free models only is on by default. */
        const val OPENCODE_COST = "With Free models only on, OpenCode uses free models and your key pays nothing. " +
            "Turned off, a paid model may answer from your own OpenRouter credits, within the limits you set."
        const val OPENCODE_DATA = "OpenCode on your server sends the passage you choose and your question to OpenRouter " +
            "and the model's provider. Free models may keep and use what you send to improve their service."

        /** OpenRouter bills the reader's own credits: until it reports a cost, a request's charge is unknown. */
        fun openRouter(provider: IntelligenceProvider, model: String) = AccountRoute(
            AiSignIns.Entry("openrouter", "OpenRouter", "openrouter.ai", ReaderProviders(provider, Provider.OPENROUTER),
                method = "api_key", slot = VaultSlot.OPENROUTER),
            model, charge = "unknown",
        )
    }
}
