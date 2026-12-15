package wordperch.study

import wordperch.study.providers.InferencePath
import kotlinx.serialization.Serializable

/** Opaque choice IDs are bound to model revisions. They never contain account secrets. */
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
    /**
     * With a reader's own OpenRouter key, use free models only (#207): on unless the reader turns it off. Free models
     * may keep what they're sent; a paid model is never chosen while this is on, whatever credit the key has.
     */
    val openRouterFreeOnly: Boolean = true,
    /** The `:free` model the reader chose, or null for their server's choice. */
    val openRouterFreeModel: String? = null,
    /**
     * When the reader accepted that OpenRouter's free models may keep and use what they send (#207), in epoch seconds;
     * null until they do, or after they withdraw it. While Free models only is on, nothing runs on OpenRouter without it.
     */
    val openRouterFreeAcceptedAt: Long? = null,
    /** The models the reader starred in the chat's model menu (#241), at most 24, in the order they starred them. */
    val chatFavorites: List<AiModelChoice> = emptyList(),
) {
    fun rank(id: String) = favorites.indexOf(id).takeIf { it >= 0 } ?: Int.MAX_VALUE
    fun selection(task: String) = tasks[task] ?: defaultModel
}

/**
 * One request's receipt. It never holds a question, passage or answer.
 *
 * [charge] says what is known about payment: `none` (this server or a practice sample), `allowance` (a plan's
 * allowance), `estimate` (credits the provider estimated), `confirmed` (usage the provider reported) or `unknown`.
 * A missing [cost] never means free. [resolution] is `not_charged` once the reader checked an unknown request with
 * the provider. [requestedModel] is set only when the provider answered with a different model.
 */
@Serializable
data class ModelReceipt(
    val id: String, val task: String, val model: String, val destination: String, val state: String, val time: Long,
    val provider: String? = null,
    val charge: String = "none",
    val inputTokens: Long? = null,
    val outputTokens: Long? = null,
    /** In millionths of [currency]. */
    val cost: Long? = null,
    val currency: String? = null,
    val requestedModel: String? = null,
    val resolution: String? = null,
    /** The receipt of the answer this one was compared with (#67): both stay in activity, linked. */
    val compares: String? = null,
) {
    /** The result is unknown and nobody has said it wasn't charged. */
    val uncertain get() = state == "unknown" && charge != "none" && resolution == null
}

/** The owner's per-reader request limits. Null means no limit. */
@Serializable
data class UsageLimits(val daily: Int? = null, val monthly: Int? = null)

@Serializable
data class UsageCost(val currency: String, val amount: Long, val estimated: Boolean = false)

/**
 * A reader's own totals: requests sent to a model in the last 24 hours and the last 30 days, the limits that apply,
 * and what the providers reported for the 30 days. [unpriced] counts requests whose cost isn't known.
 */
@Serializable
data class UsageSummary(
    val day: Int = 0,
    val month: Int = 0,
    val limits: UsageLimits = UsageLimits(),
    val uncertain: Int = 0,
    val costs: List<UsageCost> = emptyList(),
    val unpriced: Int = 0,
    /** The reader's own spend bounds for providers they pay with their own key (#17). Only the reader sees these. */
    val spend: List<UsageSpend> = emptyList(),
) {
    private fun ratio(used: Int, limit: Int?) = if (limit == null) 0.0 else used.toDouble() / limit

    /** `stopped` at a limit, `warning` from 80 %, otherwise `ok`. */
    val level: String get() {
        val worst = maxOf(ratio(day, limits.daily), ratio(month, limits.monthly), spend.maxOfOrNull { it.ratio } ?: 0.0,
            if (spend.any { it.stopped }) 1.0 else 0.0)
        return when {
            worst >= 1.0 -> "stopped"
            worst >= WARNING -> "warning"
            else -> "ok"
        }
    }

    /** `daily`, `monthly` or `spend`: the limit that stops requests now, if any. */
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

/**
 * One provider's spend in the last 24 hours against the reader's own bounds, in millionths of [currency] (#17).
 * [spent] counts reported costs, and each request whose cost isn't confirmed at its reserved ceiling.
 */
@Serializable
data class UsageSpend(val provider: String, val currency: String, val spent: Long, val perTask: Long, val daily: Long) {
    val ratio get() = if (daily <= 0) 1.0 else spent.toDouble() / daily
    /** One more request at the per-request bound would pass the daily bound. */
    val stopped get() = spent + perTask > daily
}

/** What the owner sees for one reader: totals only, never tasks, books, models or times. */
@Serializable
data class ReaderUsage(val reader: String, val name: String, val usage: UsageSummary)

/** The reader's own answer about an unknown request. */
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
    val pairingAvailable: Boolean = false, val planTrialAvailable: Boolean = false,
    val automaticModelId: String? = null,
    val highlightChoices: List<TrialChoice> = emptyList(),
    val reviews: List<ModelReview> = emptyList(),
    val companionPractice: Boolean = false,
    val personalPassages: Boolean = false,
    /** The reader's own totals. Null on shared screens and older servers. */
    val usage: UsageSummary? = null,
)

@Serializable
data class IntelligenceChange(val revision: Long, val settings: IntelligencePreferences)

@Serializable
data class BookPrivacy(val revision: Long, val private: Boolean)

val readingTasks = listOf("explain", "ask", "recap", "quiz", "xray", "word")

@Serializable
data class LinkCode(val code: String, val expires: Long, val confirmation: String? = null, val kind: String = "demo") {
    override fun toString() = "LinkCode(redacted)"
}

@Serializable
data class LinkedDevice(
    val id: String, val online: Boolean, val kind: String = "demo",
    val choices: List<TrialChoice> = emptyList(), val closed: Boolean = false, val trial: DemoResult? = null,
    val handoff: CompanionHandoff? = null,
)

@Serializable
data class TrialChoice(val id: String, val label: String)

/** Fixed recipient and payer for each independently enrolled personal route.
 * No server-provided label can change the disclosure or silently switch payment. */
enum class HighlightTarget(val prefix: String, val recipient: String, val path: InferencePath) {
    PRACTICE("practice:", "My computer", InferencePath.PRACTICE),
    SAMPLE("notes-sample:", "My computer", InferencePath.SAMPLE),
    CHATGPT("notes-chatgpt:", "OpenAI", InferencePath.PLAN),
    PERSONAL("passage-plan:", "OpenAI", InferencePath.PLAN);

    val fixedSample get() = this == SAMPLE || this == CHATGPT

    val destination get() = path.destination
    val billing get() = path.payer

    fun accepts(choice: TrialChoice): Boolean = choice.id.startsWith(prefix) &&
        choice.id.removePrefix(prefix).matches(Regex("[a-zA-Z0-9_-]{43}")) &&
        choice.label.length in 1..100 && choice.label == choice.label.trim() && choice.label.any(Char::isLetter) &&
        choice.label.all { it.isLetterOrDigit() || it in " ._-+():/" } && "://" !in choice.label &&
        (this != PRACTICE || choice.label == "Practice reader")

    companion object {
        fun from(id: String?) = id?.let { value -> entries.firstOrNull { value.startsWith(it.prefix) } }
        const val sampleQuote = "Mara left the old iron key with Jory by the river."
    }
}

@Serializable
data class TrialRequest(val device: String, val operation: String, val model: String, val kind: String)

@Serializable
data class LinkConfirmation(val code: String, val confirmation: String) {
    override fun toString() = "LinkConfirmation(redacted)"
}

@Serializable
data class LinkCancellation(val code: String) {
    override fun toString() = "LinkCancellation(redacted)"
}

@Serializable
data class DemoRequest(val device: String, val operation: String)

@Serializable
data class DemoResult(
    val operation: String, val status: String, val answer: String? = null,
    val model: String? = null, val kind: String = "demo",
) {
    override fun toString() = "DemoResult(redacted)"
}
