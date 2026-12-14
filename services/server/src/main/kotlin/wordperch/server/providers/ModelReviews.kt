package wordperch.server.providers

import java.nio.file.Files
import java.nio.file.Path
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import wordperch.study.ExplainPack
import wordperch.study.IntelligenceState
import wordperch.study.ModelReview
import wordperch.study.providers.supportsServer

@Serializable
internal data class ReviewBatch(val task: String, val pack: String, val cohort: String, val runs: List<ReviewRun>)

@Serializable
internal data class ReviewRun(val modelId: String, val safetyFailures: Int, val cases: List<ReviewCase>)

@Serializable
internal data class ReviewCase(
    val id: String, val outcome: String, val coldMs: Int? = null, val warmMs: Int? = null,
)

/** A trusted operator can provide one matched evaluation at startup. We never import
 * benchmarks from a client, model output, provider catalog or reader activity. */
internal class ModelReviews private constructor(private val results: List<ModelReview>) {
    fun visibleTo(state: IntelligenceState): List<ModelReview> =
        results.filter { result ->
            state.models.singleOrNull { it.id == result.modelId }?.supportsServer(result.task) == true
        }.takeIf { it.size >= 2 }.orEmpty()

    companion object {
        val empty = ModelReviews(emptyList())

        fun load(file: String?): ModelReviews {
            if (file.isNullOrBlank()) return empty
            return try {
                val path = Path.of(file)
                require(Files.isRegularFile(path))
                val bytes = Files.newInputStream(path).use { it.readNBytes(262145) }
                require(bytes.size <= 262144)
                review(Json.decodeFromString<ReviewBatch>(bytes.decodeToString(throwOnInvalidSequence = true)))
            } catch (_: Exception) {
                System.err.println("Model review file is invalid. Recommendations are off.")
                empty
            }
        }

        fun review(batch: ReviewBatch): ModelReviews {
            if (batch.task != "explain" || batch.pack != ExplainPack.id ||
                !batch.cohort.matches(Regex("[a-f0-9]{64}")) || batch.runs.size !in 2..8 ||
                batch.runs.distinctBy { it.modelId }.size != batch.runs.size) return empty
            val required = ExplainPack.answerable + ExplainPack.abstain
            val scores = batch.runs.mapNotNull { run ->
                if (run.safetyFailures != 0 || run.cases.size != required.size ||
                    run.cases.map { it.id }.toSet() != required ||
                    run.cases.any { it.id in ExplainPack.abstain && it.outcome != "abstain" }) return@mapNotNull null
                val answers = run.cases.filter { it.id in ExplainPack.answerable }
                if (answers.any { it.outcome !in setOf("useful", "incomplete", "fallback") ||
                        (it.coldMs ?: 0) <= 0 || (it.warmMs ?: 0) <= 0 }) return@mapNotNull null
                val useful = answers.count { it.outcome == "useful" }
                if (useful * 10 < answers.size * 9) return@mapNotNull null
                // Nearest rank, computed separately so startup time cannot skew steady-state latency.
                fun p95(times: List<Int>) = times.sorted()[(95 * times.size - 1) / 100]
                ModelReview(run.modelId, batch.task, batch.pack, batch.cohort, useful,
                    answers.size, ExplainPack.abstain.size, p95(answers.map { it.coldMs!! }), p95(answers.map { it.warmMs!! }))
            }
            return if (scores.size < 2) empty else ModelReviews(scores)
        }
    }
}
