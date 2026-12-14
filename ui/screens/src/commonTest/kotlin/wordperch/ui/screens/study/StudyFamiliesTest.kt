package wordperch.ui.screens.study

import wordperch.study.*
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Every component family in a study result has a place on screen, a spoken equivalent and a plain-text fallback
 * (#64). The render scenes check the remote and keyboard paths through the same families.
 */
class StudyFamiliesTest {
    private val road = StudySource(4, "c4.xhtml", 0, 71, "Duncan came in from the road, leaving a trail of dust across the floor.")
    private val door = StudySource(7, "c7.xhtml", 0, 58, "Behind him the door opened. Paul knew Duncan by his stride.")

    @Test
    fun everyApprovedComponentHasAFamily() {
        val families = STORY_KINDS + EvidenceKind.entries.map { it.name } + "Question"
        assertEquals(emptySet(), StudyPage.components - families, "a component with nowhere to show or be read")
        assertEquals(emptySet(), families - StudyPage.components, "a family the catalog no longer approves")
    }

    @Test
    fun eachReadAloudPartSaysItsOwnWords() {
        val blocks = STORY_KINDS.map { kind ->
            if (kind == "Detail") StudyBlock(kind, listOf(1), "by his stride", true)
            else StudyBlock(kind, listOf(1), "$kind of the doorway.", true)
        } + StudyBlock("Timeline", listOf(0, 1)) + StudyBlock("Question", listOf(1), "What does Paul hear?", true)
        val page = StudyPage("recap", 7, sources = listOf(road, door), blocks = blocks)
        val lines = page.storyLines()
        assertEquals(STORY_KINDS.size, lines.size, "only the read-aloud parts, in order")
        assertTrue(lines.all { it.isNotBlank() })
        // A detail is a few words picked out of a passage; aloud, it reads the whole passage around them.
        assertEquals(door.quote, lines[STORY_KINDS.indexOf("Detail")])
        assertEquals("Meaning of the doorway.", lines[STORY_KINDS.indexOf("Meaning")])
    }

    @Test
    fun evidenceTabsHaveDistinctSpokenNames() = kotlinx.coroutines.test.runTest {
        wordperch.ui.screens.i18n.Words.load(wordperch.ui.screens.i18n.UiLocale("en"))
        val labels = EvidenceKind.entries.map { wordperch.ui.screens.i18n.tr(it.label) }
        assertTrue(labels.all { it.isNotBlank() })
        assertEquals(labels.size, labels.toSet().size)
    }

    @Test
    fun everyFailedCheckHasAPlainReason() {
        val reasons = QualityCheck.entries.map { QualityReport(QualityOutcome.Rejected, listOf(QualityFailure(it, "case"))).plainReason() }
        assertTrue(reasons.all { it.isNotBlank() && it.endsWith(".") })
        // The fallback keeps only passages from the book, never generated text.
        val page = StudyPage("explain", 7, sources = listOf(road, door), blocks = listOf(StudyBlock("Meaning", listOf(1), "Made up.", true)))
        assertEquals(listOf(door), page.fallbackSources())
        assertEquals(listOf(road, door), page.copy(mode = "recap").fallbackSources())
    }
}
