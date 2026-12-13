package wordperch.ui.screens.study

import kotlin.test.*
import wordperch.study.StudyBlock
import wordperch.study.StudyPage
import wordperch.study.StudySource

class StudyEvidenceStateTest {
    private fun passage(chapter: Int, text: String, vararg names: String) =
        StudySource(chapter, "c$chapter", 0, text.length, text, names.toList())

    private val page = StudyPage("recap", 5, sources = listOf(
        passage(1, "Mara waited.", "Mara"),
        passage(2, "Jory greeted Mara. Jory waved.", "Jory", "Mara", "Jory"),
        passage(3, "Mara found the map.", "Mara", "Jory"),
        passage(4, "Jory crossed the river.", "Jory"),
        passage(5, "Mara and Jory returned.", "Mara", "Jory"),
    ), blocks = listOf(
        StudyBlock("Timeline", listOf(0, 1, 2, 3, 4)),
        StudyBlock("Characters", listOf(3, 2, 1, 0, 3)),
        StudyBlock("Highlights", listOf(4)),
    ))

    @Test fun onlyMatchingCitedPassagesAreReachableInReadingOrder() {
        val state = StudyEvidenceState(page)
        assertNull(state.position)
        state.select(EvidenceKind.Characters)
        assertEquals(listOf("Mara", "Jory"), state.names)
        assertEquals(listOf(0, 1, 2), state.passages)
        assertEquals(2, state.count(1))
        state.select(EvidenceKind.Characters, 1)
        assertEquals(listOf(1, 3), state.passages)
        state.move(-1)
        assertEquals(0, state.index)
        state.move(1)
        state.move(2)
        assertEquals(3, state.position?.source)
        assertEquals("Jory", state.name)
    }

    @Test fun tabAndPersonKeepIndependentChoices() {
        val state = StudyEvidenceState(page)
        state.select(EvidenceKind.Characters, 1)
        state.move(1)
        state.select(EvidenceKind.Characters, 0)
        state.move(2)
        state.select(EvidenceKind.Timeline)
        state.move(4)
        state.select(null)
        assertNull(state.position)
        state.select(EvidenceKind.Characters)
        assertEquals(2, state.position?.source)
        state.select(EvidenceKind.Characters, 1)
        assertEquals(3, state.position?.source)
        state.select(EvidenceKind.Timeline)
        assertEquals(4, state.position?.source)
    }

    @Test fun returningToACitationUsesOnlyAValidPointInTheRestoredLayer() {
        val point = EvidencePoint(EvidenceKind.Characters, 3, 1, fromPassage = true)
        val returned = StudyEvidenceState(page, point)
        assertTrue(returned.restoreFocus)
        assertEquals(point.copy(fromPassage = false), returned.position)
        assertFalse("Jory" in point.toString())
        for (stale in listOf(point.copy(person = -1), point.copy(source = 0), point.copy(source = 4),
            point.copy(kind = EvidenceKind.Connections), point.copy(source = 99))) {
            val fallback = StudyEvidenceState(page, stale)
            assertNull(fallback.position)
            assertFalse(fallback.restoreFocus)
        }
        assertTrue(StudyEvidenceState(page.copy(blocks = emptyList()), point).tabs.isEmpty())
    }

    @Test fun wholeNamesAreMarkedWithTheOriginalTextOffsets() {
        assertEquals(listOf(3..5, 17..19), nameRanges("📖 Ann met Anna. Ann’s map.", "Ann"))
        assertEquals(listOf(0..6), nameRanges("Jo Vale waited.", "Jo Vale"))
        assertTrue(nameRanges("Joanna", "Jo").isEmpty())
        assertTrue(nameRanges("No words", "").isEmpty())
    }
}
