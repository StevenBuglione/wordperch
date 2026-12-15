package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class PhoneChatTest {
    @Test fun slidingHistorySharesRecentsAndOpensTheSelectedConversation() = runDesktopComposeUiTest(402, 874) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.PHONE, paper = false, still = false) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        onRoot().performTouchInput { swipeRight(startX = 4f, endX = 291f) }
        onNodeWithText("Sections").assertIsDisplayed()
        onRoot().performTouchInput { swipeLeft(startX = 280f, endX = 20f) }
        onNodeWithText("Sections").assertDoesNotExist()
        tap("Chat history")
        onNodeWithContentDescription("Search chats").performClick()
        onNodeWithContentDescription("Search chats").assertIsFocused().performTextInput("harbour map")
        onNodeWithText("Mara and the key").assertDoesNotExist()
        tap("The harbour map")
        runOnIdle { assertEquals(Topic.MAP, c.topic); assertFalse(c.journey.visible) }
        tap("Back")
        onNodeWithText("Ask anything").assertIsDisplayed()
        tap("Chat history")
        tap("New chat")
        onNodeWithContentDescription("Choose model").assertIsDisplayed()
    }

    @Test fun tabSwitchKeepsReplySeparateFromNewChatAndRestoresItFromRecents() = runDesktopComposeUiTest(360, 800) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.SMALL, paper = true, still = true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        fun type(text: String) = onNode(hasSetTextAction()).performTextInput(text)
        type("Why did he stay?")
        tap("Send")
        runOnIdle { assertEquals("Why did he stay?", c.question) }
        type("An unfinished reply")
        tap("Library")
        tap("Ask")
        onNodeWithText("An unfinished reply").assertIsDisplayed()
        tap("Back")
        onNodeWithText("Ask anything").assertIsDisplayed()
        type("A new question")
        tap("Chat history")
        tap("Why did he stay?")
        onNodeWithText("An unfinished reply").assertIsDisplayed()
        tap("Ask")
        onNodeWithText("A new question").assertIsDisplayed()
        onNodeWithContentDescription("Ask").assertIsSelected()
    }

    @Test fun phoneOptionsCloseOnTheSameScreenAndHistoryHonorsArchive() = runDesktopComposeUiTest(402, 874) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.PHONE, paper = false, still = true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performClick()
        tap("Choose model")
        tap("Opus 5.5")
        runOnIdle { assertEquals(1, c.model); assertTrue(c.inbox) }
        tap("Chat history")
        tap("Options for Mara and the key")
        tap("Archive")
        onNodeWithText("Mara and the key").assertDoesNotExist()
        tap("Chat history")
        onNodeWithText("Mara and the key").assertDoesNotExist()
        tap("Archived")
        tap("Mara and the key")
        onNodeWithContentDescription("Usage").assertDoesNotExist()
        tap("Choose model")
        onNodeWithText("Model").assertIsDisplayed()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        onNodeWithText(Topic.KEY.answer).assertIsDisplayed()
    }

    @Test fun landscapeKeepsComposerAndAllTabsReachable() = runDesktopComposeUiTest(874, 402) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.LANDSCAPE, paper = false, still = true) }
        onNodeWithContentDescription("Sample dictation").performClick()
        onNodeWithContentDescription("Send").assertIsDisplayed().performClick()
        onNodeWithText("Reply").assertIsDisplayed()
        for (label in listOf("Home", "Library", "Ask", "Notebook")) {
            onNodeWithContentDescription(label).assertIsDisplayed()
        }
        onNodeWithContentDescription("Back").performClick()
        onNodeWithText("Ask anything").assertIsDisplayed()
    }

    @Test fun aVisualQuestionUsesTheSamePhoneChromeAndResumesFromTheList() = runDesktopComposeUiTest(402, 874) {
        val c = sampleAt(CHATS)
        setContent { Review(c, Viewport.PHONE, paper = false, still = true) }
        fun tap(name: String) = onNodeWithContentDescription(name).performClick()
        tap("Choose books")
        tap(BOOK)
        onNode(hasSetTextAction()).performTextInput("Why the key?")
        tap("Send")
        runOnIdle { assertEquals(KINSHIP, c.lab.page) }
        onNodeWithContentDescription("Ask").assertIsSelected()
        tap("Back")
        tap("Chat history")
        tap("Continue book chat")
        runOnIdle { assertEquals(KINSHIP, c.lab.page); assertTrue(c.lab.visible) }
    }

    @Test fun temporaryQuestionsStayOutOfTheChatList() {
        val c = sampleAt(CHATS)
        val before = c.journey.history.toList()
        c.startTemporary()
        c.draft = "A private question"
        c.send()
        c.back()
        assertTrue(c.inbox)
        assertEquals(before, c.journey.history)
        assertTrue(c.journey.matchingChats("A private question").isEmpty())
    }
}
