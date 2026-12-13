package wordperch.server

import java.nio.file.Files
import kotlin.test.*
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.providers.*
import wordperch.study.*

class ModelReviewTest {
    @get:Rule val root = TemporaryFolder()
    private val a = ModelOption("local:a", "A", "Ollama", "local", readingTasks)
    private val b = a.copy(id = "local:b", label = "B")
    private val state = IntelligenceState(models = listOf(a, b))
    private val answers = ExplainPack.answerable.map { ReviewCase(it, "useful", 1800, 850) }
    private val refusals = ExplainPack.abstain.map { ReviewCase(it, "abstain") }
    private val quick = ReviewRun(a.id, 0, answers.drop(1) + answers.first().copy(outcome = "fallback") + refusals)
    private val precise = ReviewRun(b.id, 0, answers.map { it.copy(coldMs = 2200, warmMs = 1200) } + refusals)
    private val batch = ReviewBatch("explain", ExplainPack.id, "a".repeat(64), listOf(quick, precise))

    @Test fun onlyCompleteMatchedReportsReachEligibleReaders() {
        val path = root.newFile().toPath()
        Files.writeString(path, Json.encodeToString(batch))
        val report = ModelReviews.load(path.toString())
        val rated = state.copy(reviews = report.visibleTo(state))
        assertEquals(2, rated.reviews.size)
        assertEquals(a, rated.suggestion("explain", ModelPriority.FAST)?.model)
        assertEquals(b, rated.suggestion("explain", ModelPriority.QUALITY)?.model)
        assertEquals(a, rated.suggestion("explain", ModelPriority.BALANCED)?.model)
        assertEquals(16, rated.reviews.first().useful)
        assertEquals(17, rated.reviews.first().answerable)
        assertEquals(7, rated.reviews.first().abstained)
        assertNull(rated.suggestion("quiz", ModelPriority.FAST))
        assertTrue(report.visibleTo(state.copy(models = listOf(a))).isEmpty())
        for (changed in listOf(b.copy(id = "local:new"), b.copy(billing = "plan"),
            b.copy(status = "offline"), b.copy(tasks = listOf("quiz")), b.copy(destination = "openai"))) {
            assertTrue(report.visibleTo(state.copy(models = listOf(a, changed))).isEmpty())
        }
        Files.writeString(path, "{")
        assertTrue(ModelReviews.load(path.toString()).visibleTo(state).isEmpty())
        assertTrue(ModelReviews.load(null).visibleTo(state).isEmpty())
    }

    @Test fun rejectPartialPacksUnsafeOutputUnmatchedRevisionsAndMissingTimings() {
        fun reject(run: ReviewRun) = assertTrue(ModelReviews.review(batch.copy(
            runs = listOf(run, precise))).visibleTo(state).isEmpty())
        reject(quick.copy(safetyFailures = 1))
        reject(quick.copy(cases = quick.cases.dropLast(1)))
        reject(quick.copy(cases = quick.cases.dropLast(1) + quick.cases.first()))
        reject(quick.copy(cases = quick.cases.dropLast(1) + refusals.last().copy(outcome = "useful")))
        reject(quick.copy(cases = quick.cases.drop(1) + quick.cases.first().copy(outcome = "incomplete")))
        reject(quick.copy(cases = quick.cases.drop(1) + quick.cases.first().copy(warmMs = null)))
        reject(precise)
        for (incorrect in listOf(batch.copy(pack = "unknown"), batch.copy(task = "ask"), batch.copy(cohort = ""))) {
            assertTrue(ModelReviews.review(incorrect).visibleTo(state).isEmpty())
        }
    }
}
