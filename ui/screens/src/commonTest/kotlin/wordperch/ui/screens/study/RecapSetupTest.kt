package wordperch.ui.screens.study

import kotlin.test.*
import kotlinx.coroutines.test.runTest
import wordperch.study.RecapBoundary
import wordperch.study.RecapScopes
import wordperch.study.StudyRequest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words

/** The personal recap's setup (#61): what each choice covers, and the request it makes. */
class RecapSetupTest {
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private val scopes = RecapScopes(12, RecapBoundary(12, 12, "The Crossing"), RecapBoundary(9, 12, "The Crossing"), listOf("Mara", "Tamsin"))

    @Test fun everyScopeSaysWhereItEnds() {
        assertEquals("Chapter 12, ‘The Crossing’", recapBoundary(RecapScope.Chapter, scopes, null))
        assertEquals("Chapters 9–12 · Up to Chapter 12, ‘The Crossing’", recapBoundary(RecapScope.Since, scopes, null))
        assertEquals("Chapters 1–12 · Up to Chapter 12, ‘The Crossing’", recapBoundary(RecapScope.All, scopes, null))
        assertEquals("Chapter 4", recapBoundary(RecapScope.Chapter, scopes, 4))
        val untitled = scopes.copy(current = RecapBoundary(12, 12), since = RecapBoundary(12, 12))
        assertEquals("Up to Chapter 12", recapBoundary(RecapScope.Since, untitled, null))
    }

    @Test fun theChoicesMakeOneRequestNeverPastThePlace() {
        val initial = StudyRequest("recap")
        assertEquals(StudyRequest("recap", depth = "quick", from = 9), recapRequest(initial, RecapScope.Since, scopes, false, null))
        assertEquals(StudyRequest("recap", chapter = 12, depth = "deep", person = "Mara"),
            recapRequest(initial, RecapScope.Chapter, scopes, true, "Mara"))
        assertEquals(StudyRequest("recap", depth = "quick"), recapRequest(initial, RecapScope.All, scopes, false, null))
        assertEquals(4, recapRequest(StudyRequest("recap", 4), RecapScope.Chapter, scopes, false, null).chapter)
    }

    @Test fun onlyAnUnscopedRecapStartsWithTheSetup() {
        assertTrue(StudyRequest("recap").needsRecapSetup())
        assertFalse(StudyRequest("recap", from = 9).needsRecapSetup())
        assertFalse(StudyRequest("recap", person = "Mara").needsRecapSetup())
        assertFalse(StudyRequest("quiz").needsRecapSetup())
        assertFalse(StudyRequest("recap", operationId = "op", compareTo = "first").needsRecapSetup())
    }

    @Test fun theResultShowsItsScope() {
        assertEquals("Since you last read · Chapters 9–12 · Mara", recapEyebrow(StudyRequest("recap", from = 9, person = "Mara"), 12))
        assertEquals("Chapter 12", recapEyebrow(StudyRequest("recap", 12), 12))
        assertEquals("Mara", recapEyebrow(StudyRequest("recap", person = "Mara"), 12))
        assertEquals("Previously in", recapEyebrow(StudyRequest("recap"), 12))
    }
}
