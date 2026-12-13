package wordperch.study

import kotlinx.serialization.Serializable

/** A fixed, no-charge practice request. A display may never nominate a provider,
 * a device, a model, a price or a passage. Only the initiating session sees the answer. */
@Serializable
data class CompanionRequest(val operation: String) {
    override fun toString() = "CompanionRequest(redacted)"
}

@Serializable
data class CompanionHandoff(
    val operation: String, val target: String, val code: String,
    val status: String = "waiting", val answer: String? = null,
) {
    override fun toString() = "CompanionHandoff(redacted)"
}

/** Only the reader who paired the computer can choose an offered model.
 * A null model declines. The connector still requires separate local approval. */
@Serializable
data class CompanionReview(val operation: String, val code: String, val model: String? = null) {
    override fun toString() = "CompanionReview(redacted)"
}
