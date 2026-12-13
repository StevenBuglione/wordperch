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
) {
    fun rank(id: String) = favorites.indexOf(id).takeIf { it >= 0 } ?: Int.MAX_VALUE
    fun selection(task: String) = tasks[task] ?: defaultModel
}

@Serializable
data class ModelReceipt(
    val id: String, val task: String, val model: String, val destination: String, val state: String, val time: Long,
)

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
