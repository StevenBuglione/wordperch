package wordperch.ui.catalog.preview

import androidx.compose.foundation.layout.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*

@OptIn(ExperimentalTestApi::class)
class ConversationTest {
    @Test fun explainKeepsDraftOnExpansionAndResize() = runDesktopComposeUiTest(402, 874) {
        val c = Conversation(Scene.EXPLAIN)
        val viewport = mutableStateOf(Viewport.PHONE)
        setContent { Review(c, viewport.value, paper = false, still = true) }
        onNode(hasSetTextAction()).performTextInput("What does the bell mean?")
        onNodeWithContentDescription("Expand chat").performClick()
        runOnIdle { viewport.value = Viewport.SMALL }
        onNodeWithText("What does the bell mean?").assertIsDisplayed()
        onNodeWithContentDescription("Send").performClick()
        runOnIdle { assertEquals(listOf("What does the bell mean?"), c.turns.toList()) }
        onNodeWithContentDescription("Back").performClick()
        onNodeWithContentDescription("Explain").assertIsDisplayed()
    }

    @Test fun modelSelectionAndContextReachTheComposer() = runDesktopComposeUiTest(402, 874) {
        val c = Conversation(Scene.ASK)
        setContent { Review(c, Viewport.PHONE, paper = false, still = true) }
        fun press(name: String) = onNodeWithContentDescription(name).performClick()
        press("Choose model")
        press("Effort")
        press("High")
        press("All models")
        press("Haiku 5.5")
        press("Add context")
        press("Note")
        press("Sample dictation")
        press("Send")
        runOnIdle {
            assertEquals("High", c.effort)
            assertEquals("Haiku 5.5", models[c.model].first)
            assertEquals(NOTE + "\n" + Topic.KEY.prompt, c.question)
            assertEquals("", c.draft)
        }
        press("Save to Notebook")
        press("View in Notebook")
        onNodeWithText("Mara and the key").assertIsDisplayed()
    }

    @Test fun voiceCanMuteReadTheSourceAndReturnToTyping() = runDesktopComposeUiTest(360, 800) {
        val c = Conversation(Scene.ASK)
        setContent { Review(c, Viewport.SMALL, paper = false, still = true) }
        fun press(name: String) = onNodeWithContentDescription(name).performClick()
        press("Start voice")
        press("Mute")
        onNodeWithText("Muted").assertIsDisplayed()
        press("Unmute")
        press("Switch voice state")
        press("Chapter 6 · The river gate")
        press("Open in reader")
        press("Return to chat")
        press("Type instead")
        runOnIdle { assertEquals(Surface.CHAT, c.surface) }
    }

    @Test fun swipeDownDismissesExplanation() = runDesktopComposeUiTest(402, 874) {
        val c = Conversation(Scene.EXPLAIN)
        setContent { Review(c, Viewport.PHONE, paper = false, still = true) }
        onRoot().performTouchInput { swipeDown(startY = 355f, endY = 730f) }
        runOnIdle { assertEquals(Surface.READING, c.surface) }
    }

    @Test fun tvRemoteOpensAndDismissesSource() = runDesktopComposeUiTest(1920, 1080) {
        val c = Conversation(Scene.CHAT)
        setContent { Review(c, Viewport.TV, paper = false, still = true) }
        onNodeWithContentDescription("Chapter 6 · The river gate").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Enter) }
        onNodeWithContentDescription("Close").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        runOnIdle { assertNull(c.panel) }
    }

    @Test fun swipeUpExpandsWithoutLosingTheQuote() = runDesktopComposeUiTest(402, 874) {
        val c = Conversation(Scene.EXPLAIN)
        setContent { Review(c, Viewport.PHONE, paper = false, still = false) }
        onRoot().performTouchInput { swipeUp(startY = 352f, endY = 142f) }
        onNodeWithText(PASSAGE).assertIsDisplayed()
        runOnIdle { assertEquals(Surface.CHAT, c.surface) }
    }

    @Test fun webSearchDoesNotReplaceTheDraft() = runDesktopComposeUiTest(1440, 900) {
        val c = Conversation(Scene.DRAFT)
        setContent { Review(c, Viewport.WEB, paper = true, still = false) }
        val original = c.draft
        onNodeWithContentDescription("Choose model").performClick()
        onNodeWithContentDescription("All models").performClick()
        onNodeWithText("Find a model or provider").performTextInput("GPT")
        onNodeWithContentDescription("Haiku 5.5").assertDoesNotExist()
        onNodeWithContentDescription("GPT-4.1").performClick()
        onNodeWithText(original).assertIsDisplayed()
        runOnIdle { assertEquals(NOTE, c.context) }
    }

    @Test fun quizShowsFeedbackAndAllowsAnotherTry() = runDesktopComposeUiTest(402, 874) {
        val c = Conversation(Scene.SUMMARY)
        setContent { Review(c, Viewport.PHONE, paper = false, still = false) }
        onNodeWithContentDescription("Quiz me").performClick()
        onNodeWithContentDescription("The ferry bell").performClick()
        onNodeWithText("Try again.", substring = true).assertIsDisplayed()
        onNodeWithContentDescription("The tide lines").performClick()
        onNodeWithText("Exactly.", substring = true).assertIsDisplayed()
    }

    @Test fun remoteAloneCanStartAQuizAndReturnToTheBook() = runDesktopComposeUiTest(1920, 1080) {
        val c = Conversation(Scene.ASK)
        setContent { Review(c, Viewport.TV, paper = false, still = true) }
        fun key(key: Key) = onRoot().performKeyInput { pressKey(key) }
        onNodeWithContentDescription("Ask with phone").assertIsFocused()
        key(Key.DirectionDown)
        onNodeWithContentDescription("Catch me up").assertIsFocused()
        key(Key.DirectionRight)
        key(Key.Enter)
        onNodeWithContentDescription("The ferry bell").assertIsFocused()
        key(Key.DirectionRight)
        key(Key.Enter)
        onNodeWithText("Exactly.", substring = true).assertIsDisplayed()
        key(Key.Escape)
        onNodeWithContentDescription("Ask with phone").assertIsFocused()
    }

    @Test fun tvDoesNotInheritThePrivateDraftWhenChangingFrames() = runDesktopComposeUiTest(1920, 1080) {
        val c = Conversation(Scene.DRAFT).forDisplay()
        setContent { Review(c, Viewport.TV, paper = false, still = true) }
        onNodeWithContentDescription("Ask with remote").performClick()
        onNodeWithText(NOTE, substring = true).assertDoesNotExist()
        onNodeWithText(c.draft).assertDoesNotExist()
        onNode(hasSetTextAction()).performTextInput("What happened?")
        onNodeWithContentDescription("Send").performClick()
        onNodeWithText("What happened?").assertIsDisplayed()
        runOnIdle { assertEquals(NOTE, c.context) }
    }

    @Test fun phoneControlsTheDisplayWithoutProjectingTheDraft() = runDesktopComposeUiTest(2322, 1080) {
        val c = Conversation(Scene.ASK)
        setContent {
            Row {
                Box(Modifier.size(1920.dp, 1080.dp)) { Review(c, Viewport.TV, paper = false, still = true) }
                if (c.link != PhoneLink.OFF) Box(Modifier.size(402.dp, 874.dp)) { Companion(c, true) }
            }
        }
        onNodeWithContentDescription("Ask with phone").performClick()
        onNodeWithText("Connect to TV").performClick()
        onNode(hasSetTextAction()).performTextInput("Private draft")
        onAllNodesWithText("Private draft").assertCountEquals(1)
        onNodeWithText("Talk").performClick()
        onNodeWithText("Listening on your phone").assertIsDisplayed()
        onAllNodesWithText("Finish question").onLast().performClick()
        onNodeWithText(c.spoken).assertIsDisplayed()
        onNodeWithText("Show passage on TV").performClick()
        onNodeWithText("Jory was still", substring = true).assertIsDisplayed()
        onNodeWithText("Return to answer").performClick()
        onNodeWithContentDescription("End call").performClick()
        onNodeWithContentDescription("Save answer privately").performClick()
        onAllNodesWithText("Saved privately").assertCountEquals(1)
        onNodeWithContentDescription("Disconnect").performClick()
        runOnIdle {
            assertEquals(PhoneLink.OFF, c.link)
            assertEquals("", c.phoneDraft.text.toString())
        }
    }
}
