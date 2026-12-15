package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class ReadingThreadTest {
    @Test fun walkthroughReturnsToTheExactLineAndResumesTheSameConversation() {
        val c = sampleAt(PAGE)
        c.journey.beat = 6
        val expected = listOf(null,null,ANCHOR_IDEA,ANCHOR_IDEA,KINSHIP,KINSHIP,THREADLINE,PROOF,THREADLINE,null)
        c.walk.labels.indices.forEach { step ->
            c.walk.next(c)
            assertEquals(expected[step], c.lab.page.takeIf { c.lab.visible })
            assertEquals(PAGE, c.journey.current)
            assertEquals(6, c.journey.beat)
        }
        assertTrue(c.canResumeBookChat)
        c.askFromPage()
        assertTrue(c.lab.expanded)
        assertEquals(listOf(ANCHOR_IDEA,KINSHIP,THREADLINE), c.lab.history.map { it.page })
        c.back()
        c.journey.chapter = 3
        assertFalse(c.canResumeBookChat)
        c.askFromPage()
        assertEquals(c.journey.sampleText,c.lab.quote)
        assertFalse(c.lab.atMap)
    }

    @Test fun phoneSelectionThroughSourceAndBackInOneTap() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(PAGE)
        setContent { Review(c,Viewport.PHONE,false,true) }
        fun tap(name: String) {
            val target = onNodeWithContentDescription(name)
            if (!target.isDisplayed()) target.performScrollTo()
            target.assertIsDisplayed().performClick()
        }
        tap("Select passage")
        tap("Explain")
        tap("Check source")
        onNodeWithText(moments.first().passage).assertIsDisplayed()
        tap("Return")
        tap("Who taught her?")
        onNodeWithText("Elin").assertIsDisplayed()
        tap("Expand chat")
        tap("Timeline")
        tap("Back")
        onNodeWithText(c.journey.readerText).assertIsDisplayed()
        tap("Resume chat")
        onNodeWithText(moments[2].title).assertIsDisplayed()
        runOnIdle { assertFalse(c.journey.playing) }
    }

    @Test fun normalChatAcceptsVisualRequestsAndKeepsEarlierMessages() = runDesktopComposeUiTest(1440,900) {
        val c = Conversation(Scene.CHAT)
        setContent { Review(c,Viewport.WEB,false,true) }
        onNode(hasSetTextAction()).performTextInput("Show me a timeline")
        onNodeWithContentDescription("Send").performClick()
        onNodeWithText("Show me a timeline").assertIsDisplayed()
        onNodeWithText(Topic.KEY.answer).assertExists()
        onNodeWithText(moments[0].title).assertIsDisplayed()
        onNodeWithContentDescription("Choose model").performClick()
        onNodeWithContentDescription("Opus 5.5").performClick()
        runOnIdle {
            assertEquals(THREADLINE, c.lab.page)
            assertEquals(1, c.model)
        }
    }

    @Test fun tvRemoteClosesTheThreadAtThePausedWord() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(FOCUS)
        c.journey.beat = 5
        c.askFromPage()
        setContent { Review(c,Viewport.TV,false,true) }
        onNodeWithContentDescription("Who taught her?").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Enter) }
        onNodeWithText("Elin").assertIsDisplayed()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        runOnIdle {
            assertFalse(c.lab.visible)
            assertEquals(FOCUS, c.journey.current)
            assertEquals(5, c.journey.beat)
            assertFalse(c.journey.playing)
        }
    }

    @Test fun aSwipePutsTheDiscussionAwayWithoutLosingADraft() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(PAGE)
        c.askFromPage()
        setContent { Review(c,Viewport.PHONE,false,true) }
        onNode(hasSetTextAction()).performTextInput("What if he left?")
        onRoot().performTouchInput { swipeDown(startY=360f,endY=765f) }
        runOnIdle { assertFalse(c.lab.visible) }
        onNodeWithContentDescription("Resume chat").performClick()
        onNodeWithText("What if he left?").assertIsDisplayed()
    }
}
