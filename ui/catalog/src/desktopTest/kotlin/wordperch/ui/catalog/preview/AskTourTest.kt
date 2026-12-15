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
            assertEquals(55, live.steps.size)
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
                assertEquals(c.askBooks, other.askBooks, step.caption)
                assertEquals(c.context, other.context, step.caption)
                if (step.phone) assertEquals(Viewport.TV, step.frame)
                when (i) {
                    4, 15 -> assertEquals(PAGE, c.journey.current)
                    7 -> assertEquals(Panel.SOURCE, c.panel)
                    14 -> assertEquals(TIME, c.askTurn)
                    16, 42 -> assertTrue(c.askBooks.free)
                    19 -> assertEquals(AskBooks.all, c.askBooks)
                    21 -> assertEquals(AskBooks.tides, c.askBooks)
                    24 -> assertEquals(0, c.askThread.choice)
                    25 -> assertEquals(1, c.askThread.choice)
                    27 -> assertTrue(c.ask.notes.isEmpty())
                    29 -> assertEquals(BOOKS, c.journey.current)
                    30 -> {
                        assertEquals(GUIDE, c.askTurn)
                        assertEquals(c.activeThread, c.ask.notes.single().thread)
                    }
                    37 -> assertTrue(c.ask.pairedSource && c.speaking && step.phone)
                    40 -> assertEquals(Viewport.TABLET, step.frame)
                    41 -> assertEquals(listOf(WHY, BOND, TIME), c.askThread.path.toList())
                    50 -> assertEquals(WAIT, c.askTurn)
                    51 -> assertEquals(AskTurn.OFFLINE, c.askTurn)
                    54 -> assertEquals(listOf(FREE, RESULT), c.askThread.path.toList())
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
        tap("Choose books")
        tap(BOOK)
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

    @Test fun phoneStartsBlankAndCanNarrowALibraryConversation() = runDesktopComposeUiTest(402, 874) {
        val c = sampleAt(CHATS)
        val reading = c.journey.book
        setContent { Review(c, Viewport.PHONE, paper = false, still = true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        onNodeWithText("Ask anything").assertIsDisplayed()
        onNodeWithText("Mara and the key").assertDoesNotExist()
        val plus = onNodeWithContentDescription("Add context").fetchSemanticsNode().boundsInRoot
        val voice = onNodeWithContentDescription("Start voice").fetchSemanticsNode().boundsInRoot
        assertEquals(plus.center.y, voice.center.y, 1f)
        assertTrue(voice.height >= 44f)
        tap("My library")
        tap("Find a theme across books")
        tap("Source The Last Light")
        runOnIdle {
            assertEquals(AskBooks.all, c.askBooks)
            assertEquals(1, c.askThread.event)
        }
        tap("Reading context")
        tap("Select multiple")
        tap(BOOK)
        tap("A World of Tides")
        tap("Use 2 books")
        runOnIdle {
            assertEquals(AskBooks.tides, c.askBooks)
            assertEquals(AskBooks.all, c.askThread.messages.single().books)
            assertEquals(reading, c.journey.book)
        }
        tap("Sample dictation")
        tap("Send")
        runOnIdle { assertEquals(AskTurn.COMPARE, c.askTurn) }
        tap("New chat")
        runOnIdle { assertTrue(c.askBooks.free && c.inbox); c.openSession(c.journey.recentThread) }
        runOnIdle { assertEquals(AskBooks.tides, c.askBooks); assertEquals(AskTurn.COMPARE, c.askTurn) }
        tap("Remove books")
        runOnIdle { assertTrue(c.askBooks.free) }
    }

    @Test fun attachmentAndBookPickersPreserveTheDraftAndTheReadingPosition() = runDesktopComposeUiTest(1440, 900) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.WEB, paper = false, still = true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        onNode(hasSetTextAction()).performTextInput("Help me study")
        tap("Add context")
        tap("Choose books")
        onNodeWithContentDescription("Search title or author").performTextInput("Cal West")
        tap("A World of Tides")
        tap("Add context")
        tap("Change books")
        tap("Cancel")
        tap("Add context")
        tap("Notes & highlights")
        tap("A promise · Note")
        tap("Remove A promise · Note")
        tap("Add context")
        tap("Passages")
        tap("A World of Tides · Ch. 1")
        runOnIdle {
            assertEquals("Help me study", c.draft)
            assertEquals(0, c.journey.lastRead)
            assertEquals(listOf(3), c.askBooks.ids)
        }
        tap("Send")
        runOnIdle {
            assertEquals(CLIPS, c.askTurn)
            assertEquals("A World of Tides · Ch. 1", c.askThread.messages.single().clips)
            assertTrue(c.context.isEmpty())
        }
    }

    @Test fun remoteCanWidenAndClearTheConversation() = runDesktopComposeUiTest(1920, 1080) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.TV, paper = false, still = true) }
        fun key(k: Key) = onRoot().performKeyInput { pressKey(k) }
        key(Key.DirectionUp)
        onNodeWithContentDescription("Reading context").assertIsFocused()
        key(Key.Enter)
        onNodeWithContentDescription("My library").assertIsFocused()
        key(Key.Enter)
        runOnIdle { assertTrue(c.askBooks.library) }
        onNodeWithContentDescription("Start voice").assertIsFocused()
        key(Key.DirectionUp)
        key(Key.Enter)
        key(Key.DirectionLeft)
        onNodeWithContentDescription("No book").assertIsFocused()
        key(Key.Enter)
        runOnIdle { assertTrue(c.askBooks.free) }
    }

    @Test fun remoteCanChooseACoverAndPrivateNotesStayOffTv() = runDesktopComposeUiTest(1920, 1080) {
        val c = sampleAt(CHATS).apply { pickBooks() }
        setContent { Review(c, Viewport.TV, paper = false, still = true) }
        fun key(k: Key) = onRoot().performKeyInput { pressKey(k) }
        onNodeWithContentDescription("My library").assertIsFocused()
        key(Key.DirectionDown)
        val title = onNode(isFocused()).fetchSemanticsNode().config[androidx.compose.ui.semantics.SemanticsProperties.ContentDescription].first()
        assertTrue(title in titles)
        key(Key.Enter)
        runOnIdle { assertEquals(title, c.askBooks.label); c.pickBooks(BookPicker.NOTES) }
        onNodeWithText("Continue on your phone").assertIsDisplayed()
        onNodeWithText(NOTE).assertDoesNotExist()
    }
}
