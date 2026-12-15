package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class NotebookTourTest {
    @Test fun replayAndSeekingAgreeAcrossAllNotebookLayouts() {
        for (display in Viewport.entries) {
            val live = ReviewTour().apply { start(TourMode.NOTEBOOK, display) }
            val preview = ReviewTour().apply { start(TourMode.NOTEBOOK, display, play = false) }
            assertEquals(36, live.steps.size)
            assertEquals(5, live.steps.distinctBy { it.chapter }.size)
            for ((i, step) in live.steps.withIndex()) {
                preview.seek(i)
                val c = checkNotNull(live.current)
                val copy = checkNotNull(preview.current)
                val n = c.journey.journal
                val other = copy.journey.journal
                assertEquals(c.journey.current, copy.journey.current)
                assertEquals(n.current.name, other.current.name)
                assertEquals(n.current.text.text.toString(), other.current.text.text.toString())
                assertEquals(n.panel, other.panel)
                assertEquals(n.results().map { it.name }, other.results().map { it.name })
                assertEquals(n.sources, other.sources)
                assertEquals(n.focus, other.focus)
                if (display == Viewport.TV && c.journey.current?.privateOnTv() == true)
                    assertTrue(step.phone && c.link == PhoneLink.CONNECTED, step.caption)
                when (i) {
                    5 -> assertEquals("Checklist", n.second.parts.single().kind)
                    10 -> assertEquals(NOTE, n.first.text.text.toString())
                    12 -> { assertTrue(n.science in n.first.links); assertEquals("Trust", n.first.tag) }
                    17 -> assertEquals(2, n.results(true).size)
                    24 -> assertEquals("Agent", n.results().single().author)
                    27 -> { assertEquals(AskTurn.GUIDE, c.askTurn); assertEquals(n.current.thread, c.activeThread) }
                    30 -> assertNotNull(n.voicePage)
                    31 -> assertNull(n.voicePage)
                    35 -> assertTrue(c.journey.enabled("Finished"))
                }
                live.advance()
            }
            assertTrue(live.finished)
        }
    }

    @Test fun aDraftSurvivesLinkNavigationAndSearch() = runDesktopComposeUiTest(1440, 900) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        setContent { Review(c, Viewport.WEB, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        tap("Sources & links")
        tap("Open A map that tells time")
        onAllNodes(hasSetTextAction()).onLast().performTextReplacement("An independent draft")
        tap("Open A promise kept")
        tap("Search notebook")
        runOnIdle {
            n.query.setTextAndPlaceCursorAtEnd("independent")
            assertEquals(n.second, n.results().single())
            assertEquals(NOTE, n.current.text.text.toString())
        }
        tap("A map that tells time")
        runOnIdle { assertEquals("An independent draft", n.current.text.text.toString()) }
    }

    @Test fun sharedScreenKeepsPersonalNotesPrivate() = runDesktopComposeUiTest(1920, 1080) {
        val c = sampleAt(BOOKS)
        setContent { Review(c, Viewport.TV, false, true) }
        onNodeWithText(NOTE).assertDoesNotExist()
        onNodeWithContentDescription("Review cards").assertIsFocused().performClick()
        onNodeWithContentDescription("Show answer").assertIsFocused().performClick()
        onNodeWithContentDescription("Next card").assertIsFocused().performClick()
        onNodeWithContentDescription("Close review").performClick()
        onNodeWithContentDescription("Open privately").performClick()
        onNodeWithText("Continue on your phone").assertIsDisplayed()
        onNodeWithText(NOTE).assertDoesNotExist()
    }

    @Test fun followingALinkAndReturningRespectsTheOriginalDraft() {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        c.openNote(n.first)
        c.openNote(n.second, linked = true)
        c.openNote(n.science, linked = true)
        c.back()
        assertEquals(n.second, n.current)
        c.back()
        assertEquals(n.first, n.current)
        c.back()
        assertEquals(BOOKS, c.journey.current)
        c.visit(PAGE)
        c.newNote(fromReader = true)
        c.returnToJournal()
        assertEquals(PAGE, c.journey.current)
        assertFalse(c.journey.playing)
    }

    @Test fun organizingPreservesExistingLinksAndCustomTags() {
        val n = Journal()
        n.first.links.add(n.science)
        n.first.tag = "My topic"
        n.organize()
        n.organize()
        assertEquals(1, n.first.links.count { it == n.science })
        assertEquals("My topic", n.first.tag)
    }
}
