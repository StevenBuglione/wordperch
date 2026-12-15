package wordperch.ui.catalog.preview

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.*

@OptIn(ExperimentalTestApi::class)
class StudyTest {
    @Test fun tvPassageStaysOnPhoneAndQuizResumesOnTablet() = runDesktopComposeUiTest(2322, 1080) {
        val c = Conversation(Scene.HANDOFF)
        val tv = mutableStateOf(true)
        setContent {
            if (tv.value) Row {
                Box(Modifier.size(1920.dp, 1080.dp)) { Review(c, Viewport.TV, false, true) }
                Box(Modifier.size(402.dp, 874.dp)) { Companion(c, true) }
            } else Box(Modifier.size(1194.dp, 834.dp)) { Review(c, Viewport.TABLET, false, true) }
        }
        onNodeWithContentDescription("Read on my phone").performClick()
        onAllNodesWithText(moments.first().passage).assertCountEquals(1)
        onNodeWithContentDescription("Next moment").assertIsFocused()
        onNodeWithContentDescription("Return").performClick()
        onNodeWithContentDescription("Quiz me").performClick()
        onAllNodesWithText("The ferry bell").onLast().performClick()
        runOnIdle { tv.value = false }
        onNodeWithText("Try again.", substring = true).assertIsDisplayed()
        onNodeWithContentDescription("Explain").performClick()
        onNodeWithContentDescription("Read Chapter 2 passage").performClick()
        onNodeWithText(moments[0].passage).assertIsDisplayed()
        onNodeWithContentDescription("Return").performClick()
        onNodeWithContentDescription("Back to quiz").performClick()
        runOnIdle { assertEquals(0, c.study.choice) }
        onNodeWithContentDescription("The tide lines").performClick()
        onNodeWithContentDescription("Next").performClick()
        onNodeWithText(questions[1].prompt).assertIsDisplayed()
    }

    @Test fun remoteStepsThroughTheStoryAndReturnsToTheSameMoment() = runDesktopComposeUiTest(1920, 1080) {
        val c = Conversation(Scene.RECAP)
        setContent { Review(c, Viewport.TV, false, true) }
        fun press(key: Key) = onRoot().performKeyInput { pressKey(key) }
        onNodeWithContentDescription("Next moment").assertIsFocused()
        press(Key.Enter)
        onNodeWithText(moments[1].title).assertIsDisplayed()
        press(Key.DirectionUp)
        press(Key.Enter)
        onNodeWithText(moments[1].passage).assertIsDisplayed()
        press(Key.Escape)
        onNodeWithText(moments[1].title).assertIsDisplayed()
        press(Key.Escape)
        onNodeWithContentDescription("Ask with phone").assertIsFocused()
    }

    @Test fun swipingAndSwitchingToTextDoesNotLeaveABackStackOfSlides() = runDesktopComposeUiTest(402, 874) {
        val c = Conversation(Scene.RECAP)
        setContent { Review(c, Viewport.PHONE, false, true, illustrated = false) }
        onRoot().performTouchInput { swipeLeft() }
        onNodeWithText(moments[1].title).assertIsDisplayed()
        onNodeWithContentDescription("Short recap").performClick()
        onNodeWithText("The story so far").assertIsDisplayed()
        onNodeWithContentDescription("Back").performClick()
        runOnIdle { assertFalse(c.study.active) }
    }

    @Test fun connectionsAndInterpretationsReuseTheSamePerson() = runDesktopComposeUiTest(1440, 900) {
        val c = Conversation(Scene.PEOPLE)
        setContent { Review(c, Viewport.WEB, true, true) }
        fun tap(name: String) = onNodeWithContentDescription(name).performClick()
        tap("Mara")
        tap("Connections")
        tap("Jory")
        repeat(2) { tap(curiosities[1]); tap("Back to Jory") }
        tap("Timeline")
        tap("Stays after his watch ends")
        onNodeWithText(moments[1].passage).assertIsDisplayed()
        tap("Return")
        tap("Back")
        runOnIdle {
            assertEquals(listOf(1), c.study.unlocked.toList())
            assertEquals(Stop(StudyPage.PERSON, 1), c.study.current)
        }
    }

    @Test fun voiceAndChatAreADetourWithAStableQuestionAndDraft() = runDesktopComposeUiTest(360, 800) {
        val c = Conversation(Scene.DRAFT)
        val original = c.draft
        c.open(Topic.QUIZ)
        setContent { Review(c, Viewport.SMALL, false, true) }
        fun tap(name: String) = onNodeWithContentDescription(name).performClick()
        tap("The ferry bell")
        tap("Voice")
        tap("Chat")
        onNode(hasSetTextAction()).performTextInput("Why not the bell?")
        tap("Send follow-up")
        onNodeWithText("The bell tells", substring = true).assertIsDisplayed()
        tap("Back to quiz")
        onNodeWithText("Try again.", substring = true).assertIsDisplayed()
        tap("Back")
        onNodeWithText(original).assertIsDisplayed()
    }

    @Test fun playbackOnlyAdvancesWhenRequestedAndStopsForAReference() {
        val s = StudySession(Scene.RECAP)
        s.advance()
        assertEquals(0, s.current?.index)
        s.playing = true
        s.advance()
        assertEquals(1, s.current?.index)
        s.show(StudyPage.PASSAGE, 1)
        s.advance()
        s.back()
        assertFalse(s.playing)
        assertEquals(Stop(StudyPage.MOMENTS, 1), s.current)
    }

    @Test fun reviewUsesFirstAttemptsAndOnlyOffersMissedQuestions() {
        val s = StudySession(Scene.QUIZ)
        questions.forEachIndexed { index, q ->
            if (index != 1) repeat(2) { s.answer((q.correct + 1) % 3) }
            s.answer(q.correct)
            s.answer((q.correct + 1) % 3)
            assertTrue(s.correct)
            s.next()
        }
        assertEquals(1, s.score)
        assertEquals(StudyPage.RESULT, s.current?.page)
        s.show(StudyPage.REVIEW)
        assertEquals(0, s.reviewing)
        s.rememberAnswer()
        assertEquals(2, s.reviewing)
        s.rememberAnswer()
        assertTrue(s.reviewed)
        s.restart()
        assertEquals(-1, s.choice)
        assertFalse(s.completed)
        assertEquals(0, s.step)
    }
}
