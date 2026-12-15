package wordperch.ui.catalog.preview

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.ui.test.*
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class NotebookTourTest {
    @Test fun replayAndSeekingAgreeAcrossAllNotebookLayouts() {
        for (display in Viewport.entries) {
            val live = ReviewTour().apply { start(TourMode.NOTEBOOK, display) }
            val preview = ReviewTour().apply { start(TourMode.NOTEBOOK, display, play = false) }
            assertEquals(40, live.steps.size)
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
                assertEquals(n.desk.margin, other.desk.margin)
                assertEquals(n.first.edit.stage, other.first.edit.stage)
                assertEquals(n.desk.collection.map { it.name }, other.desk.collection.map { it.name })
                assertEquals(n.desk.offline, other.desk.offline)
                assertEquals(n.current.guide?.section, other.current.guide?.section)
                when (i) {
                    2 -> assertSame(n.second, n.current.parts.single().citation)
                    5 -> assertEquals("Checklist", n.current.parts.last().kind)
                    7 -> { assertEquals(false, n.desk.navigator); assertEquals("The map is a clock", n.current.name) }
                    10 -> assertSame(n.first, n.desk.live)
                    12 -> assertEquals(VoiceStage.INTERRUPTED, n.first.edit.stage)
                    14 -> { assertEquals(1, n.first.edit.changed); assertEquals(listOf("Trust"), n.first.topics) }
                    15 -> {
                        assertTrue(n.first.text.text.endsWith("that distinction."))
                        assertNull(n.first.edit.linked)
                        assertTrue(n.second in n.first.links)
                    }
                    17 -> assertSame(n.first, n.results().single())
                    22 -> assertTrue(n.science in n.first.links)
                    23 -> assertEquals(listOf(n.first, n.science), n.results())
                    27 -> { assertEquals("Agent", n.current.author); assertNotNull(n.current.guide) }
                    30 -> {
                        assertTrue(n.desk.offline)
                        assertTrue(checkNotNull(n.current.guide).revealed)
                        assertTrue(n.current.prompt.question.text.startsWith("How would"))
                    }
                    31 -> { assertEquals(AskTurn.GUIDE, c.askTurn); assertEquals(n.current.thread, c.activeThread) }
                    35 -> assertTrue(n.revealed)
                    36 -> assertTrue(n.desk.excerpt)
                    37 -> assertTrue(n.desk.explaining)
                    39 -> { assertEquals(EDITOR, c.journey.current); assertSame(n.first, n.current); assertNull(n.desk.card) }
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
        onNodeWithContentDescription("Open A map that tells time").performScrollTo().performClick()
        runOnIdle { assertSame(n.second, n.current) }
        onAllNodes(hasSetTextAction()).onLast().performTextReplacement("An independent draft")
        onNodeWithContentDescription("Open A promise kept").performScrollTo().performClick()
        runOnIdle { assertSame(n.first, n.current) }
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

    @Test fun deskEditsAreLocalAndUndoLeavesManualWritingAndExistingLinksAlone() {
        val n = Journal()
        val page = n.first
        val editor = page.edit
        editor.stage = VoiceStage.PROPOSED
        editor.topic = true
        editor.apply(page, n.second)
        assertEquals(listOf("Trust", "Time"), page.topics)
        val changed = checkNotNull(editor.inserted)
        changed.text.setTextAndPlaceCursorAtEnd("My own question")
        page.text.setTextAndPlaceCursorAtEnd("My own draft")
        editor.undo(page)
        assertEquals("My own draft", page.text.text.toString())
        assertSame(changed, page.parts.first())
        assertEquals("My own question", changed.text.text.toString())
        assertEquals(listOf("Trust"), page.topics)
        assertTrue(n.second in page.links)
        assertTrue(page.parts.none { it.linked != null })
    }

    @Test fun voiceControlsWorkBesideAnEditableDocument() = runDesktopComposeUiTest(1440, 900) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        setContent { Review(c, Viewport.WEB, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        tap("Collapse sidebar")
        tap("Voice editor")
        runOnIdle { assertNull(n.desk.live) }
        tap("Start voice editor")
        tap("Mute")
        runOnIdle { assertTrue(n.desk.muted) }
        tap("Unmute")
        tap("Preview changes")
        tap("Interrupt")
        tap("Revise proposal")
        tap("Add Time")
        tap("Apply selected")
        onAllNodes(hasSetTextAction())[1].performTextReplacement("Written after approval")
        tap("Undo these changes")
        runOnIdle {
            assertEquals("Written after approval", n.current.text.text.toString())
            assertEquals(listOf("Trust"), n.current.topics)
        }
        tap("Close margin")
        tap("End session")
        runOnIdle { assertNull(n.desk.live) }
    }

    @Test fun aWiderTabletDoesNotReopenNavigationOrResetTheSelection() = runDesktopComposeUiTest(1280, 834) {
        val c = sampleAt(BOOKS)
        val n = c.journey.journal
        val frame = mutableStateOf(Viewport.TABLET)
        setContent { Review(c, frame.value, false, true) }
        onNodeWithContentDescription("A promise kept").performClick()
        onNodeWithContentDescription("Sources & links").performClick()
        onNodeWithContentDescription("Show sidebar").assertIsDisplayed()
        val selection = runOnIdle { n.first.text.selection }
        runOnIdle { frame.value = Viewport.SLATE }
        onNodeWithContentDescription("Show sidebar").assertIsDisplayed()
        onNodeWithContentDescription("Close sources").assertIsDisplayed().performClick()
        onNodeWithContentDescription("Show sidebar").assertIsDisplayed().performClick()
        onNodeWithContentDescription("Collapse sidebar").assertIsDisplayed()
        runOnIdle { assertEquals(selection, n.first.text.selection) }
    }

    @Test fun guideAndPromptStayEditableAndBacklinksRetainIdentity() {
        val tour = ReviewTour().apply { start(TourMode.NOTEBOOK, Viewport.WEB, play = false); seek(30) }
        val c = checkNotNull(tour.current)
        val n = c.journey.journal
        val page = n.current
        val guide = checkNotNull(page.guide)
        guide.story.setTextAndPlaceCursorAtEnd("One mark for each hour")
        n.collect(n.science)
        n.follow(n.science)
        page.heading.setTextAndPlaceCursorAtEnd("Renamed guide")
        n.openCollection()
        n.query.setTextAndPlaceCursorAtEnd("mark for each")
        assertSame(page, n.results().single())
        n.select(page)
        assertSame(guide, n.current.guide)
        assertTrue(n.current.prompt.question.text.startsWith("How would"))
        assertTrue(n.science in n.current.links)
        assertEquals(1, c.ask.notes.size)
    }

    @Test fun reviewFromAPersonalDocumentRequiresAPrivateDisplay() = runDesktopComposeUiTest(1920, 1080) {
        val c = sampleAt(EDITOR)
        val n = c.journey.journal
        n.first.prompt.question.setTextAndPlaceCursorAtEnd("Private question")
        n.review(c)
        setContent { Review(c, Viewport.TV, false, true) }
        onNodeWithText("Private question").assertDoesNotExist()
        onNodeWithText("Continue on your phone").assertIsDisplayed()
    }
}
