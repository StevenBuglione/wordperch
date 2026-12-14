package wordperch.server.intelligence

import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.IntelligenceState
import wordperch.study.ModelOption

/**
 * The chat composer's model sheet (#211), from the choices Settings already lists for the reader: this server's own
 * models and the reader's connected accounts. Each choice id is one account route with its one model, so every
 * account lists one model. Discovery never sends book text.
 */
internal object AiModelCatalog {
    /** The modes a thread answers in, which the reader's defaults cover. */
    private val modes = AiThreadStore.ANSWERED

    fun of(state: IntelligenceState, chosen: Map<String, AiModelChoice>): AiModels {
        val accounts = state.models.map(::account)
        val known = accounts.map { it.id }.toSet()
        // A mode's default: the model last picked in a thread of that mode, else the reader's own default in Settings,
        // else the one "auto" would use now.
        val fallback = (state.settings.defaultModel.takeIf { it != "auto" } ?: state.automaticModelId)
            ?.takeIf { it in known }?.let { AiModelChoice(it) }
        val defaults = modes.mapNotNull { mode ->
            (chosen[mode]?.takeIf { it.account in known } ?: fallback)?.let { mode to it }
        }.toMap()
        return AiModels(accounts, defaults)
    }

    fun account(option: ModelOption): AiModelAccount {
        val local = option.billing == "local"
        val free = option.id.startsWith("account:") && option.label.endsWith(":free")
        val provider = if (local) "local" else option.destination.lowercase()
        val service = if (local) AiTaskProviders.HOME_LIBRARY else option.service
        return AiModelAccount(
            id = option.id,
            provider = provider,
            label = if (free) "Free · $service" else service,
            monogram = if (local) "HL" else service.take(1).uppercase(),
            account = if (local || free) null else AiTaskProviders.account(option.billing),
            costLine = when {
                local -> "Runs on your server"
                free || option.billing == "none" -> "No cost"
                option.billing == "allowance" -> "Uses your plan's limits"
                else -> "Uses your key's credits"
            },
            privacyLine = when {
                local -> "Stays on your server"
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
