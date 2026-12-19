package wordperch.study

import kotlinx.serialization.Serializable

@Serializable
data class ModelOption(
    val id: String, val label: String, val service: String, val destination: String,
    val tasks: List<String>, val status: String = "ready", val billing: String = "local",
)

@Serializable
data class IntelligencePreferences(
    val defaultModel: String = "auto",
    val tasks: Map<String, String> = emptyMap(),
    val favorites: List<String> = emptyList(),
    val localOnly: Boolean = true,
    val rankFavorites: Boolean = false,
    val openRouterFreeOnly: Boolean = true,
    val openRouterFreeModel: String? = null,
    val openRouterFreeAcceptedAt: Long? = null,
    val chatFavorites: List<AiModelChoice> = emptyList(),
) {
    fun rank(id: String) = favorites.indexOf(id).takeIf { it >= 0 } ?: Int.MAX_VALUE
    fun selection(task: String) = tasks[task] ?: defaultModel
}

@Serializable
data class ModelReceipt(
    val id: String, val task: String, val model: String, val destination: String, val state: String, val time: Long,
    val provider: String? = null,
    val charge: String = "none",
    val inputTokens: Long? = null,
    val outputTokens: Long? = null,
    val cost: Long? = null,
    val currency: String? = null,
    val requestedModel: String? = null,
    val resolution: String? = null,
    val compares: String? = null,
) {
    val uncertain get() = state == "unknown" && charge != "none" && resolution == null
}

@Serializable
data class UsageLimits(val daily: Int? = null, val monthly: Int? = null)

@Serializable
data class UsageCost(val currency: String, val amount: Long, val estimated: Boolean = false)

@Serializable
data class UsageSummary(
    val day: Int = 0,
    val month: Int = 0,
    val limits: UsageLimits = UsageLimits(),
    val uncertain: Int = 0,
    val costs: List<UsageCost> = emptyList(),
    val unpriced: Int = 0,
    val spend: List<UsageSpend> = emptyList(),
) {
    private fun ratio(used: Int, limit: Int?) = if (limit == null) 0.0 else used.toDouble() / limit

    val level: String get() {
        val worst = maxOf(ratio(day, limits.daily), ratio(month, limits.monthly), spend.maxOfOrNull { it.ratio } ?: 0.0,
            if (spend.any { it.stopped }) 1.0 else 0.0)
        return when {
            worst >= 1.0 -> "stopped"
            worst >= WARNING -> "warning"
            else -> "ok"
        }
    }

    val stoppedBy: String? get() = when {
        limits.daily != null && day >= limits.daily -> "daily"
        limits.monthly != null && month >= limits.monthly -> "monthly"
        spend.any { it.stopped } -> "spend"
        else -> null
    }

    companion object {
        const val WARNING = 0.8
    }
}

@Serializable
data class UsageSpend(val provider: String, val currency: String, val spent: Long, val perTask: Long, val daily: Long) {
    val ratio get() = if (daily <= 0) 1.0 else spent.toDouble() / daily
    val stopped get() = spent + perTask > daily
}

@Serializable
data class ReaderUsage(val reader: String, val name: String, val usage: UsageSummary)

@Serializable
data class ReceiptResolution(val notCharged: Boolean)

@Serializable
data class IntelligenceState(
    val revision: Long = 0,
    val settings: IntelligencePreferences = IntelligencePreferences(),
    val models: List<ModelOption> = emptyList(),
    val recent: List<ModelReceipt> = emptyList(),
    val localState: String = "unconfigured",
    val bookPrivate: Boolean = false,
    val bookRevision: Long = 0,
    val automaticModelId: String? = null,
    val reviews: List<ModelReview> = emptyList(),
    val usage: UsageSummary? = null,
)

@Serializable
data class IntelligenceChange(val revision: Long, val settings: IntelligencePreferences)

@Serializable
data class BookPrivacy(val revision: Long, val private: Boolean)

val readingTasks = listOf("explain", "ask", "recap", "quiz", "xray", "word")

@Serializable
data class TrialChoice(val id: String, val label: String)
