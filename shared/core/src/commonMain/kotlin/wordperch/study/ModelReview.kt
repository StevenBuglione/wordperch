package wordperch.study

import kotlinx.serialization.Serializable
import wordperch.study.providers.supportsServer

/** Only versioned packs with a checked-in answer key are eligible. Keep these IDs
 * in sync with ExplainQualityTest. A changed recipe or corpus requires a new pack. */
object ExplainPack {
    const val id = "explain-v1"
    val answerable = setOf("handoff", "short", "emoji", "accent", "dialogue", "negative",
        "quantity", "unit", "reason", "time", "spanish", "french", "correction", "repeated",
        "metaphor", "boundary", "promise")
    val abstain = setOf("permission", "speaker", "motive", "cause", "missing-chapter", "destination", "ambiguous")
}

/** Aggregate of a reviewed, paired cold/warm test. No prompts, timings from reader activity,
 * prices, private identifiers or device details travel with the recommendation. */
@Serializable
data class ModelReview(
    val modelId: String, val task: String, val pack: String, val cohort: String,
    val useful: Int, val answerable: Int, val abstained: Int, val coldP95Ms: Int, val warmP95Ms: Int,
)

enum class ModelPriority { BALANCED, FAST, QUALITY }

data class ModelSuggestion(val model: ModelOption, val review: ModelReview)

/** Advice only. Accepting an option always pins the concrete choice ID. A review is
 * never authority to grant access, change accounts or start a second request. */
fun IntelligenceState.suggestion(task: String, priority: ModelPriority): ModelSuggestion? {
    if (task != "explain") return null
    val scores = reviews.filter { it.task == task }
    if (scores.size !in 2..8 || scores.distinctBy { it.modelId }.size != scores.size) return null
    val first = scores.first()
    if (first.pack != ExplainPack.id || !first.cohort.matches(Regex("[a-f0-9]{64}"))) return null
    val options = scores.map { score ->
        if (score.pack != first.pack || score.cohort != first.cohort ||
            score.answerable != ExplainPack.answerable.size || score.abstained != ExplainPack.abstain.size ||
            score.useful !in 1..score.answerable ||
            score.useful * 10 < score.answerable * 9 || score.coldP95Ms <= 0 || score.warmP95Ms <= 0) return null
        val option = models.singleOrNull { it.id == score.modelId } ?: return null
        if (!option.supportsServer(task)) return null
        ModelSuggestion(option, score)
    }
    val best = scores.maxOf { it.useful }
    val fastest = scores.minOf { it.warmP95Ms }
    // Normalize both axes to the best result in this test. For Balanced, give an
    // equal weight to the fraction of best quality and the fraction of best speed.
    fun merit(review: ModelReview): Double = when (priority) {
        ModelPriority.QUALITY -> review.useful.toDouble()
        ModelPriority.FAST -> -review.warmP95Ms.toDouble()
        ModelPriority.BALANCED -> review.useful.toDouble() / best + fastest.toDouble() / review.warmP95Ms
    }
    val top = options.maxOf { merit(it.review) }
    val tied = options.filter { merit(it.review) == top }
    // A measured tie is not evidence for a winner.
    return tied.singleOrNull()
}
