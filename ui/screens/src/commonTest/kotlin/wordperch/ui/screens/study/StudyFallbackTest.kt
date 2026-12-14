package wordperch.ui.screens.study

import kotlinx.coroutines.test.runTest
import wordperch.study.*
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class StudyFallbackTest {
    private val road = StudySource(4, "c4.xhtml", 0, 71, "Duncan came in from the road, leaving a trail of dust across the floor.")
    private val door = StudySource(7, "c7.xhtml", 0, 58, "Behind him the door opened. Paul knew Duncan by his stride.")
    private val explain = StudyPage("explain", 7, sources = listOf(road, door), blocks = listOf(
        StudyBlock("Meaning", listOf(1), "Paul recognizes Duncan before he sees him, from a familiar sound.", true),
        StudyBlock("Contrast", listOf(0)),
    ))

    @Test
    fun ordinaryStudyResultsAreShownAsBefore() {
        assertEquals(QualityOutcome.Useful, explain.quality().outcome)
        val quiz = StudyPage("quiz", 7, sources = listOf(road, door), session = "s", questions = listOf(
            Challenge("Choice", "How does Paul recognize Duncan?", listOf("His voice", "His stride", "His clothes"), listOf(1), 1, door.quote),
            Challenge("Recall", "What trace does Duncan leave behind?", listOf("A trail of dust."), listOf(0), 0, road.quote, true),
            Challenge("Sequence", "Choose the passages in reading order.", listOf(door.quote, road.quote), listOf(1, 0), 0, "From the road."),
        ))
        assertEquals(QualityOutcome.Useful, quiz.quality().outcome, quiz.quality().failures.toString())
        val passages = StudyPage("recap", 7, sources = listOf(road, door), blocks = listOf(
            StudyBlock("Evidence", listOf(0), road.quote), StudyBlock("Evidence", listOf(1), door.quote), StudyBlock("Timeline", listOf(0, 1))))
        assertEquals(QualityOutcome.SourceOnly, passages.quality().outcome)
    }

    @Test
    fun aRejectedResultShowsOnlyItsPassagesAndAPlainReason() = runTest {
        Words.load(UiLocale("en"))
        val hidden = "Visit www.example.invalid to learn what Duncan wants."
        val bad = explain.copy(blocks = listOf(StudyBlock("Meaning", listOf(1), hidden, true)))
        val report = bad.quality()
        assertEquals(QualityOutcome.Rejected, report.outcome)
        assertEquals("It contained a link or an instruction.", report.plainReason())
        assertFalse(report.plainReason().contains("Duncan"))
        // Explain falls back to the selected passage, Recap and Quiz to every excerpt.
        assertEquals(listOf(door), bad.fallbackSources())
        assertEquals(listOf(road, door), bad.copy(mode = "recap").fallbackSources())
    }

    @Test
    fun everyCheckHasAReaderFacingReason() = runTest {
        Words.load(UiLocale("en"))
        val reasons = QualityCheck.entries.map { QualityReport(QualityOutcome.Rejected, listOf(QualityFailure(it, "x"))).plainReason() }
        assertTrue(reasons.all { it.endsWith(".") && it.length < 70 })
        assertEquals(QualityCheck.entries.size - 1, reasons.distinct().size) // Quote and Citation read the same.
    }
}
