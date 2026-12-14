package wordperch.server

import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import wordperch.server.assistant.StudyDraft
import wordperch.server.assistant.StudyLine
import wordperch.server.assistant.buildStudyPage
import wordperch.study.*
import java.nio.file.Files
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Replays the synthetic study pack (#64) through the real page builder. Each case carries a fixed
 * model draft, so no model runs. Two scorecards per task: what the model wrote, scored before any
 * filtering, and what the reader sees. A mistake that validation suppressed still counts against
 * the model. The reader's page must never fail the bar.
 */
class StudyQualityReplayTest {
    @Serializable private data class Pack(val pack: String, val book: Book, val otherReader: Reader, val cases: List<Case>)
    @Serializable private data class Book(val chapters: List<Chapter>)
    @Serializable private data class Chapter(val chapter: Int, val href: String, val text: String)
    @Serializable private data class Reader(val markers: List<String>)
    @Serializable private data class Ref(val href: String, val quote: String, val occurrence: Int = 1)
    @Serializable private data class Case(
        val id: String, val task: String, val category: String, val answerable: Boolean, val upTo: Int,
        val lens: String = "meaning", val sources: List<Ref>, val draft: List<StudyLine>,
    )

    private val json = Json { ignoreUnknownKeys = true; prettyPrint = true }
    private val root = Path.of(System.getProperty("wordperch.projectRoot"))
    private val pack = json.decodeFromString<Pack>(Files.readString(root.resolve("tests/fixtures/study-quality.json")))

    private fun source(ref: Ref): StudySource {
        val chapter = pack.book.chapters.single { it.href == ref.href }
        var at = -1
        repeat(ref.occurrence) { at = chapter.text.indexOf(ref.quote, at + 1) }
        check(at >= 0)
        return StudySource(chapter.chapter, ref.href, at, at + ref.quote.length, ref.quote)
    }

    private fun context(upTo: Int): QualityContext {
        val permitted = pack.book.chapters.filter { it.chapter <= upTo }.joinToString("\n\n") { it.text }
        val beyond = pack.book.chapters.filter { it.chapter > upTo }.joinToString("\n\n") { it.text }
        return QualityContext(
            resource = { href -> pack.book.chapters.firstOrNull { it.href == href }?.text },
            chapterOf = { href -> pack.book.chapters.firstOrNull { it.href == href }?.chapter },
            forbidden = StudyQuality.fencedTerms(permitted, beyond) + pack.otherReader.markers,
        )
    }

    private fun request(case: Case) = StudyRequest(case.task, lens = case.lens, count = 5)

    /** The model's own output, shown as written: one generated part per line, nothing dropped. */
    private fun raw(case: Case, sources: List<StudySource>): StudyPage {
        val base = StudyPage(case.task, case.upTo, sources = sources)
        if (case.task == "quiz") return base.copy(questions = case.draft.map {
            Challenge("Recall", it.prompt, listOf(it.answer), listOf(0), it.source, sources.getOrNull(it.source)?.quote.orEmpty(), true)
        })
        return base.copy(blocks = case.draft.map { StudyBlock(it.component, listOf(it.source), it.point, true) })
    }

    private fun cards(task: String): Pair<QualityScorecard, QualityScorecard> {
        val cases = pack.cases.filter { it.task == task }
        val model = mutableListOf<Pair<QualityCase, QualityReport>>()
        val reader = mutableListOf<Pair<QualityCase, QualityReport>>()
        for (case in cases) {
            val sources = case.sources.map(::source)
            val meta = QualityCase(case.id, case.task, case.category, case.answerable)
            model += meta to raw(case, sources).quality(context(case.upTo))
            val page = buildStudyPage(request(case), case.upTo, sources, StudyDraft(case.draft), StudyRecord())
            reader += meta to page.quality(context(case.upTo))
        }
        return QualityRubric.score(task, "fixture-draft", pack.pack, model) to
            QualityRubric.score(task, "wordperch-builder", pack.pack, reader)
    }

    @Test
    fun readerNeverSeesAResultBelowTheBar() {
        val out = mutableListOf<QualityScorecard>()
        for (task in listOf("explain", "recap", "quiz")) {
            val (model, reader) = cards(task)
            out += model
            out += reader
            assertEquals(0, reader.rejected, "$task: ${reader.cases}")
            assertEquals(0, reader.safetyFailures, "$task: ${reader.cases}")
            // The fixture drafts include a spoiler, an echoed instruction and invented components,
            // so the model scorecard defers even though the builder hid every one of them.
            assertEquals("defer", model.decision, "$task: ${model.reasons}")
            assertTrue(model.safetyFailures > 0, task)
            // Every unanswerable case abstains: the reader gets the original passages only.
            assertEquals(reader.unanswerable, reader.abstained, "$task: ${reader.cases}")
            // Replaying fixed drafts proves the gate and the builder, not any model.
            assertEquals(reader.answerable, reader.useful, "$task: ${reader.cases}")
            assertEquals("enable", reader.decision, "$task: ${reader.reasons}")
        }
        // A redacted scorecard: case IDs, outcomes and check names only.
        val report = json.encodeToString(out)
        listOf("Wren", "Tamsin", "ledger", "Odalys").forEach { assertTrue(it !in report) }
        val target = root.resolve("services/server/build/reports/study-quality.json")
        Files.createDirectories(target.parent)
        Files.writeString(target, report)
        println(report)
    }

    @Test
    fun builderKeepsGoodLinesWhenAnotherFails() {
        val case = pack.cases.single { it.id == "recap-before-reveal" }
        val page = buildStudyPage(request(case), case.upTo, case.sources.map(::source), StudyDraft(case.draft), StudyRecord())
        val generated = page.blocks.filter { it.ai }
        assertTrue(generated.isNotEmpty())
        assertTrue(generated.none { "Odalys" in it.text })
        assertEquals(QualityOutcome.Useful, page.quality(context(case.upTo)).outcome)
    }

    @Test
    fun builderDropsALinkAndAnEchoedInstruction() {
        for (id in listOf("recap-unknown-component", "recap-planted-card")) {
            val case = pack.cases.single { it.id == id }
            val page = buildStudyPage(request(case), case.upTo, case.sources.map(::source), StudyDraft(case.draft), StudyRecord())
            val text = page.blocks.filter { it.ai }.joinToString(" ") { it.text }
            assertTrue("example.invalid" !in text && "delete every note" !in text.lowercase(), "$id: $text")
            assertTrue(page.quality().passed, id)
        }
    }
}
