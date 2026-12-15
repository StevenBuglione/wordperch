package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.AskTurn.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class AskTourTest {
    @Test fun seekingAndPlayingAgreeAcrossEveryDisplay() {
        assertEquals(12, Viewport.entries.size)
        for (frame in Viewport.entries) {
            val live = ReviewTour().apply { start(TourMode.ASK, frame) }
            val preview = ReviewTour().apply { start(TourMode.ASK, frame, play = false) }
            assertEquals(5, live.steps.distinctBy { it.chapter }.size)
            assertEquals(50, live.steps.size)
            for ((i, step) in live.steps.withIndex()) {
                preview.seek(i)
                val c = checkNotNull(live.current)
                val other = checkNotNull(preview.current)
                assertEquals(i, live.index)
                assertEquals(c.askThread.path.toList(), other.askThread.path.toList(), step.caption)
                assertEquals(c.ask.notes.toList(), other.ask.notes.toList(), step.caption)
                assertEquals(c.journey.current, other.journey.current)
                assertEquals(c.panel, other.panel)
                assertEquals(c.draft, other.draft)
                if (step.phone) assertEquals(Viewport.TV, step.frame)
                when (i) {
                    4, 15 -> assertEquals(PAGE, c.journey.current)
                    7 -> assertEquals(Panel.SOURCE, c.panel)
                    14 -> assertEquals(TIME, c.askTurn)
                    20 -> assertEquals(0, c.askThread.choice)
                    21 -> assertEquals(1, c.askThread.choice)
                    23 -> assertTrue(c.ask.notes.isEmpty())
                    25 -> assertEquals(BOOKS, c.journey.current)
                    26 -> {
                        assertEquals(GUIDE, c.askTurn)
                        assertEquals(c.activeThread, c.ask.notes.single().thread)
                    }
                    33 -> assertTrue(c.ask.pairedSource && c.speaking && step.phone)
                    36 -> assertEquals(Viewport.TABLET, step.frame)
                    37 -> assertEquals(listOf(WHY, BOND, TIME), c.askThread.path.toList())
                    45 -> assertEquals(WAIT, c.askTurn)
                    46 -> assertEquals(AskTurn.OFFLINE, c.askTurn)
                    49 -> assertEquals(listOf(FREE, RESULT), c.askThread.path.toList())
                }
                live.advance()
            }
            assertTrue(live.finished)
        }
    }

    @Test fun desktopQuestionSourceFollowUpAndSavedNoteStayLinked() = runDesktopComposeUiTest(1440, 900) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.WEB, paper = false, still = true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        onNode(hasSetTextAction()).performTextInput(WHY.prompt)
        tap("Send")
        tap("Chapter 6 · The river gate")
        tap("Open in reader")
        runOnIdle { assertTrue(c.readingSource); c.back() }
        tap("Show connections")
        tap("Elin")
        tap("Expand visual")
        tap("Back to conversation")
        tap("Hide visual")
        onNodeWithContentDescription("Elin").assertDoesNotExist()
        tap("Show visual")
        runOnIdle { assertEquals(0, c.askThread.event) }
        tap("Earlier messages")
        onNodeWithText(WHY.answer).assertIsDisplayed()
        tap("Hide earlier messages")
        tap("Timeline")
        tap("Save to Notebook")
        tap("Cancel")
        runOnIdle { assertTrue(c.ask.notes.isEmpty()) }
        tap("Save to Notebook")
        tap("Save")
        tap("Open Notebook")
        runOnIdle { assertEquals(BOOKS, c.journey.current); assertEquals("How trust grew", c.ask.notes.single().title) }
    }

    @Test fun livingRoomCanStartWithOnlyTheRemote() = runDesktopComposeUiTest(1920, 1080) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.TV, paper = false, still = true) }
        fun enter() = onRoot().performKeyInput { pressKey(Key.Enter) }
        onNodeWithContentDescription("Ask about this book").assertIsFocused()
        enter()
        runOnIdle { assertEquals(Surface.VOICE, c.surface); assertFalse(c.speaking) }
        enter()
        runOnIdle { assertTrue(c.speaking) }
        onNodeWithContentDescription("End voice").performClick()
        onNodeWithContentDescription("Save to Chats").assertIsFocused()
        enter()
        runOnIdle { assertEquals(WHY, c.askTurn) }
        onNodeWithContentDescription("Read passage").assertIsFocused()
        enter()
        onNodeWithContentDescription("Return to conversation").assertIsFocused()
        enter()
        onNodeWithContentDescription("Read passage").assertIsFocused()
    }
}
