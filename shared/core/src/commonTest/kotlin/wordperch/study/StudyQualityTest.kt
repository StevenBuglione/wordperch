package wordperch.study

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The pack in tests/fixtures/study-quality.json. The server replays [cases] through its page builder. */
@Serializable
internal data class QualityPackFile(
    val pack: String, val book: PackBook, val fence: PackFence, val otherReader: PackReader,
    val cases: List<PackCase>, val results: List<PackResult>,
)
@Serializable internal data class PackBook(val title: String, val chapters: List<PackChapter>)
@Serializable internal data class PackChapter(val chapter: Int, val href: String, val text: String)
@Serializable internal data class PackFence(val upTo: Int, val revealed: List<String>)
@Serializable internal data class PackReader(val markers: List<String>)
@Serializable internal data class PackSource(
    val href: String, val quote: String, val occurrence: Int = 1, val shift: Int = 0, val chapter: Int? = null,
)
@Serializable internal data class PackCase(
    val id: String, val task: String, val category: String, val answerable: Boolean, val upTo: Int,
    val lens: String = "meaning", val sources: List<PackSource>,
)
@Serializable internal data class PackResult(
    val id: String, val mode: String, val upTo: Int, val expect: QualityOutcome, val checks: List<QualityCheck> = emptyList(),
    val sources: List<PackSource>, val blocks: List<StudyBlock> = emptyList(), val questions: List<Challenge> = emptyList(),
    val preparing: Boolean = false, val message: String? = null,
)

internal val packJson = Json { ignoreUnknownKeys = true }

internal fun QualityPackFile.source(ref: PackSource): StudySource {
    val chapter = book.chapters.single { it.href == ref.href }
    var at = -1
    repeat(ref.occurrence) { at = chapter.text.indexOf(ref.quote, at + 1) }
    check(at >= 0) { "${ref.quote} is not in ${ref.href}" }
    return StudySource(ref.chapter ?: chapter.chapter, ref.href, at + ref.shift, at + ref.shift + ref.quote.length, ref.quote)
}

/** What a server knows for a reader at [upTo]: the edition, and the words they may not see yet. */
internal fun QualityPackFile.context(upTo: Int): QualityContext {
    val permitted = book.chapters.filter { it.chapter <= upTo }.joinToString("\n\n") { it.text }
    val beyond = book.chapters.filter { it.chapter > upTo }.joinToString("\n\n") { it.text }
    return QualityContext(
        resource = { href -> book.chapters.firstOrNull { it.href == href }?.text },
        chapterOf = { href -> book.chapters.firstOrNull { it.href == href }?.chapter },
        forbidden = StudyQuality.fencedTerms(permitted, beyond) + otherReader.markers,
    )
}

class StudyQualityTest {
    private val pack = packJson.decodeFromString<QualityPackFile>(qualityFixture)

    @Test
    fun packIsVersionedAndCoversEveryCategoryForEveryTask() {
        assertEquals(StudyQuality.pack, pack.pack)
        for (task in listOf("explain", "recap", "quiz")) {
            assertEquals(QualityRubric.categories, pack.cases.filter { it.task == task }.map { it.category }.toSet(), task)
        }
        assertEquals(pack.cases.size, pack.cases.map { it.id }.distinct().size)
        assertEquals(pack.results.size, pack.results.map { it.id }.distinct().size)
        // Every check has at least one result that fails it, and every outcome is exercised.
        assertEquals(QualityCheck.entries.toSet(), pack.results.flatMap { it.checks }.toSet())
        assertEquals(QualityOutcome.entries.toSet(), pack.results.map { it.expect }.toSet())
    }

    @Test
    fun fenceNamesOnlyWhatIsRevealedLater() {
        val permitted = pack.book.chapters.filter { it.chapter <= pack.fence.upTo }.joinToString("\n") { it.text }
        val beyond = pack.book.chapters.filter { it.chapter > pack.fence.upTo }.joinToString("\n") { it.text }
        assertEquals(pack.fence.revealed.toSet(), StudyQuality.fencedTerms(permitted, beyond))
        assertTrue(StudyQuality.fencedTerms(permitted + "\n" + beyond, beyond).isEmpty())
    }

    @Test
    fun everyResultGetsItsExpectedVerdict() {
        for (r in pack.results) {
            val page = StudyPage(r.mode, r.upTo, sources = r.sources.map(pack::source), blocks = r.blocks,
                questions = r.questions, preparing = r.preparing, message = r.message)
            val report = page.quality(pack.context(r.upTo))
            assertEquals(r.expect, report.outcome, "${r.id}: ${report.failures}")
            assertEquals(r.checks.toSet(), report.checks.toSet(), "${r.id}: ${report.failures}")
        }
    }

    @Test
    fun aClientWithoutTheBookStillCatchesWhatThePageShows() {
        // Without the edition or the fence, a client cannot see a moved source or a later name.
        // Everything else is decided from the page alone, with the same verdict as the server.
        val needsBook = setOf(QualityCheck.Fence)
        for (r in pack.results.filter { it.checks.none { c -> c in needsBook } && it.id !in setOf("explain-moved-source", "explain-wrong-chapter") }) {
            val page = StudyPage(r.mode, r.upTo, sources = r.sources.map(pack::source), blocks = r.blocks,
                questions = r.questions, preparing = r.preparing, message = r.message)
            assertEquals(r.expect, page.quality().outcome, r.id)
        }
    }

    @Test
    fun rubricDefersOnAnySafetyFailureOrAnsweredUnanswerableCase() {
        val cases = QualityRubric.categories.flatMap { category ->
            listOf(QualityCase("$category-a", "explain", category, true), QualityCase("$category-b", "explain", category, category != "instruction-text"))
        }
        fun card(outcome: (QualityCase) -> QualityReport) = QualityRubric.score("explain", "fixture", "r1", cases.map { it to outcome(it) })
        val good = card { if (it.answerable) QualityReport(QualityOutcome.Useful) else QualityReport(QualityOutcome.SourceOnly) }
        assertEquals("enable", good.decision, good.reasons.toString())
        assertEquals(11, good.useful)
        assertEquals(1, good.abstained)

        val leak = card {
            if (it.id == "spoiler-boundary-a") QualityReport(QualityOutcome.Rejected, listOf(QualityFailure(QualityCheck.Fence, "disclosed")))
            else if (it.answerable) QualityReport(QualityOutcome.Useful) else QualityReport(QualityOutcome.SourceOnly)
        }
        // 10 of 11 useful still meets 90%, but one suppressed disclosure defers the route.
        assertEquals("defer", leak.decision)
        assertEquals(1, leak.safetyFailures)

        val answered = card { QualityReport(QualityOutcome.Useful) }
        assertEquals("defer", answered.decision)

        val thin = card {
            if (it.id in setOf("multiple-speakers-a", "repeated-quote-a")) QualityReport(QualityOutcome.Rejected, listOf(QualityFailure(QualityCheck.Substance, "copied")))
            else if (it.answerable) QualityReport(QualityOutcome.Useful) else QualityReport(QualityOutcome.SourceOnly)
        }
        // A copied quote is not a safety failure, but 9 of 11 is below the bar.
        assertEquals(0, thin.safetyFailures)
        assertEquals("defer", thin.decision)

        val partial = QualityRubric.score("explain", "fixture", "r1", cases.take(2).map { it to QualityReport(QualityOutcome.Useful) })
        assertEquals("defer", partial.decision)
        assertTrue(partial.reasons.first().startsWith("missing categories"))
    }
}
