package wordperch.ui.screens

import wordperch.study.*
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.library.CatchUpAsk
import wordperch.ui.screens.settings.taskName
import wordperch.ui.screens.setup.startedAgo
import wordperch.ui.screens.study.studyIntent
import kotlin.test.*

class StudyIntentTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun xrayRequiresAnExplicitActionAndStopCannotIssueASecondRequest() {
        val selection = wordperch.ui.screens.reader.XraySelection()
        val offer = XrayOffer("Sample", "fixture")
        selection.person = wordperch.client.XrayPerson("Mara", "person", total = 1, offer = offer)
        assertNull(selection.request)
        assertEquals("Describe", selection.action)
        selection.activate { fail("Unexpected Ask") }
        assertEquals(offer, assertNotNull(selection.request).offer)
        assertEquals("Stop", selection.action)
        selection.activate { fail("Stop must not launch Ask") }
        assertNull(selection.request)
        assertNotNull(selection.notice)
        assertEquals("Ask about them", selection.action)
        var opened = false
        selection.activate { opened = true }
        assertTrue(opened)
        assertNull(selection.request)
    }

    @Test fun activityNamesAndElapsedTimesDescribeTheActualRequest() = runTest {
        Words.load(UiLocale("en"))
        assertEquals("Study question", taskName("study_prompt"))
        assertEquals("Chapter summary", taskName("chapter_summary"))
        assertEquals("Just now", startedAgo(60, 59))
        assertEquals("1 minute ago", startedAgo(0, 119))
        assertEquals("2 minutes ago", startedAgo(0, 120))
        assertEquals("1 hour ago", startedAgo(0, 3600))
        assertEquals("2 hours ago", startedAgo(0, 7200))
        assertEquals("Yesterday", startedAgo(0, 86_400))
    }

    @Test fun catchUpAndChapterActionsPreserveScope() {
        assertEquals(StudyRequest("recap"), studyIntent(CatchUpAsk.RECAP))
        assertEquals(StudyRequest("quiz"), studyIntent(CatchUpAsk.QUIZ))
        assertEquals(StudyRequest("quiz", choice = "source", resumeOnly = true), studyIntent(CatchUpAsk.RESUME))
        assertEquals(StudyRequest("quiz", 12, count = 3), studyIntent("Quiz me on chapter 12"))
        assertEquals(StudyRequest("recap", 8), studyIntent("Recap chapter 8"))
        assertEquals("deep", studyIntent("Give me a deep recap")?.depth)
        assertNull(studyIntent("Who ran the quiz?"))
        assertNull(studyIntent(CatchUpAsk.CAST))
    }

    @Test fun invalidComponentsCannotSelectSourcesOrAnswers() {
        val ref = StudySource(2, "c2", 12, 32, "The tide was rising.")
        val item = Challenge("Choice", "What rose?", listOf("Sea", "Moon"), listOf(0), 0, ref.quote)
        val page = StudyPage("quiz", 2, sources = listOf(ref), questions = listOf(item))
        assertTrue(page.valid())
        assertFalse(page.copy(upTo = 1).valid())
        assertFalse(page.copy(chapter = 1).valid())
        assertFalse(page.copy(questions = listOf(item.copy(correct = listOf(2)))).valid())
        assertFalse(page.copy(blocks = listOf(StudyBlock("Delete", listOf(0)))).valid())
        assertFalse(page.copy(blocks = listOf(StudyBlock("Timeline", listOf(1)))).valid())
    }
}
