package wordperch.server.intelligence

import wordperch.server.providers.AccountRoute
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.IntelligencePreferences
import wordperch.study.IntelligenceState
import wordperch.study.ModelOption

/**
 * The chat's model menu (#211, #241): the reader's own Claude, ChatGPT and OpenRouter accounts, as Settings lists them,
 * with each account's models. A model this server runs itself is never offered or made a default: AI in the apps means
 * those accounts. Claude and ChatGPT run their one model; OpenRouter lists its public catalogue, free models first, and
 * paid ones the reader may pick once they turned Free models only off. Discovery never sends book text.
 */
internal object AiModelCatalog {
    /** The modes a thread answers in, which the reader's defaults cover. */
    private val modes = AiThreadStore.ANSWERED

    /** OpenRouter's public list. Nothing is fetched until Main sets the real one, so tests never reach the network. */
    @Volatile var openRouter = OpenRouterModels(fetch = { null })

    /**
     * [chosen] is the model last picked in a thread of each mode, [recent] the models of the reader's latest chats,
     * newest first; [choosers] are the OpenRouter accounts whose model the reader picks per answer, and [listed] the
     * models each other account offers, its own first (#241).
     */
    fun of(state: IntelligenceState, chosen: Map<String, AiModelChoice>, recent: List<AiModelChoice> = emptyList(),
           choosers: Set<String> = emptySet(), listed: Map<String, List<AiModel>> = emptyMap()): AiModels {
        val settings = state.settings
        val accounts = state.models.filter { offered(it.id) }.map {
            when {
                it.id in choosers -> openRouterAccount(it, settings)
                listed[it.id].isNullOrEmpty() -> account(it)
                else -> account(it).let { a ->
                    val why = a.models.first().hint
                    a.copy(models = listed.getValue(it.id).map { m -> if (why == null) m else m.copy(hint = why) })
                }
            }
        }
        val byId = accounts.associateBy { it.id }
        // A choice names one of the reader's accounts and, when given, a model it lists; a model the account no longer
        // lists falls back to the account's own.
        fun usable(choice: AiModelChoice): AiModelChoice? {
            val account = byId[choice.account] ?: return null
            return if (choice.model == null || account.models.any { it.id == choice.model && it.hint == null }) choice
                else choice.copy(model = null)
        }
        // A mode's default: the model last picked in a thread of that mode, else the reader's default in Settings when
        // it is an account, else their first connected account.
        val fallback = (settings.defaultModel.takeIf { it in byId } ?: state.automaticModelId?.takeIf { it in byId }
            ?: accounts.firstOrNull { a -> a.models.any { it.hint == null } }?.id)?.let { AiModelChoice(it) }
        val defaults = modes.mapNotNull { mode -> (chosen[mode]?.let(::usable) ?: fallback)?.let { mode to it } }.toMap()
        return AiModels(accounts, defaults,
            favorites = settings.chatFavorites.mapNotNull { f -> usable(f)?.takeIf { it == f } },
            recent = recent.mapNotNull { r -> usable(r)?.takeIf { it == r && it.model != null } }.distinct().take(5))
    }

    /** Whether a choice is one the chat may offer: a reader's own account, never a model this server runs. */
    fun offered(choice: String) = choice.startsWith(AccountRoute.PREFIX)

    fun account(option: ModelOption): AiModelAccount {
        val free = option.label.endsWith(":free")
        val provider = option.destination.lowercase()
        val service = option.service
        return AiModelAccount(
            id = option.id,
            provider = provider,
            label = if (free) "Free · $service" else service,
            monogram = service.take(1).uppercase(),
            account = if (free) null else AiTaskProviders.account(option.billing),
            costLine = when {
                free || option.billing == "none" -> "No cost"
                option.billing == "allowance" -> "Uses your plan's limits"
                else -> "Uses your key's credits"
            },
            privacyLine = when {
                free -> "Free models may keep what's sent"
                else -> "Sent to ${AiTaskProviders.destination(provider)} under your account's settings"
            },
            free = free,
            models = listOf(AiModel(option.label, option.label.removeSuffix(":free"), hint(option.status),
                free = free, section = if (free) "free" else null)),
        )
    }

    /**
     * A reader's OpenRouter key (#241): every model OpenRouter lists that writes text. While Free models only is on, the
     * paid ones say how to use them. The model the reader runs now comes first, so an account picked without a model
     * answers as it always has.
     */
    fun openRouterAccount(option: ModelOption, settings: IntelligencePreferences): AiModelAccount {
        val freeOnly = settings.openRouterFreeOnly
        val own = settings.openRouterFreeModel?.takeIf { it.endsWith(":free") } ?: option.label
        val current = if (freeOnly) own else own.removeSuffix(":free")
        val unavailable = hint(option.status)
        val listed = openRouter.all().orEmpty()
        val models = buildList {
            add(listed.firstOrNull { it.id == current }
                ?: AiModel(current, current.substringAfter('/').removeSuffix(":free"), free = current.endsWith(":free"),
                    section = if (current.endsWith(":free")) "free" else "paid"))
            for (m in listed) if (m.id != current) add(m)
        }.map { m ->
            val why = unavailable ?: if (freeOnly && !m.free) PAID_OFF else null
            if (why == m.hint) m else m.copy(hint = why)
        }
        return AiModelAccount(
            id = option.id, provider = "openrouter", label = option.service, monogram = option.service.take(1).uppercase(),
            account = if (freeOnly) null else AiTaskProviders.account(option.billing),
            costLine = if (freeOnly) "Free models only: no cost" else "Paid models use your key's credits",
            privacyLine = if (freeOnly) "Free models may keep what's sent" else "Paid models keep nothing; free ones may keep what's sent",
            free = freeOnly, models = models,
        )
    }

    /** Why a paid OpenRouter model can't be picked while Free models only is on. */
    const val PAID_OFF = "Turn off Free models only in Settings to use paid models"

    private fun hint(status: String) = when (status) {
        "ready" -> null
        "needs_sign_in" -> "Sign in again in Settings"
        else -> "Not reachable now"
    }
}
