package wordperch.server.intelligence

import wordperch.server.providers.AccountRoute
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.IntelligenceState
import wordperch.study.ModelOption

/**
 * The chat composer's model sheet (#211): the reader's own Claude, ChatGPT and OpenRouter accounts, as Settings lists
 * them. A model this server runs itself is never offered or made a default: AI in the apps means those accounts. Each
 * choice id is one account route with its one model, so every account lists one model. Discovery never sends book text.
 */
internal object AiModelCatalog {
    /** The modes a thread answers in, which the reader's defaults cover. */
    private val modes = AiThreadStore.ANSWERED

    fun of(state: IntelligenceState, chosen: Map<String, AiModelChoice>): AiModels {
        val accounts = state.models.filter { offered(it.id) }.map(::account)
        val known = accounts.map { it.id }.toSet()
        // A mode's default: the account last picked in a thread of that mode, else the reader's default in Settings when
        // it is an account, else their first connected account.
        val fallback = (state.settings.defaultModel.takeIf { it in known } ?: state.automaticModelId?.takeIf { it in known }
            ?: accounts.firstOrNull { a -> a.models.all { it.hint == null } }?.id)?.let { AiModelChoice(it) }
        val defaults = modes.mapNotNull { mode ->
            (chosen[mode]?.takeIf { it.account in known } ?: fallback)?.let { mode to it }
        }.toMap()
        return AiModels(accounts, defaults)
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
            models = listOf(AiModel(option.label, option.label.removeSuffix(":free"), hint(option.status))),
        )
    }

    private fun hint(status: String) = when (status) {
        "ready" -> null
        "needs_sign_in" -> "Sign in again in Settings"
        else -> "Not reachable now"
    }
}
