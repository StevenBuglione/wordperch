package wordperch.ui.catalog.preview

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class JourneyTest {
    @Test fun homeToReadingToFocusNeverStartsPlaybackAndBackReturnsHome() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(HOME)
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun press(label: String) = onNodeWithContentDescription(label).performClick()
        press("Resume")
        press("Reading mode")
        press("Focus")
        runOnIdle { assertEquals(FOCUS, c.journey.current); assertFalse(c.journey.playing) }
        press("Back")
        onNodeWithContentDescription("Resume").assertIsDisplayed()
        press("Resume")
        press("Reading mode")
        press("Listen")
        runOnIdle { assertFalse(c.journey.playing) }
        press("Play")
        press("Pause")
        press("Back")
        runOnIdle { assertEquals(HOME, c.journey.current) }
    }

    @Test fun tvCanBrowseAndResumeWithNoPhone() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(HOME)
        setContent { Review(c, Viewport.TV, false, true) }
        onNodeWithContentDescription("Resume").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Enter) }
        onNodeWithContentDescription("Reading mode").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Enter) }
        onNodeWithContentDescription("Page").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        onNodeWithContentDescription("Reading mode").assertIsFocused()
        onRoot().performKeyInput { pressKey(Key.Escape) }
        onNodeWithContentDescription("Resume").assertIsFocused()
        runOnIdle { assertEquals(PhoneLink.OFF,c.link) }
    }

    @Test fun selectingATranslationPreservesTheOriginalAndPlace() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(PAGE)
        setContent { Review(c, Viewport.PHONE, false, true) }
        onNodeWithContentDescription("Select passage").performClick()
        onNodeWithContentDescription("Translate").performScrollTo().performClick()
        onNodeWithContentDescription("Spanish").performClick()
        onNodeWithText("Mara suivit",substring = true).assertIsDisplayed()
        onNodeWithContentDescription("Back").performClick()
        onNodeWithText(PASSAGE).assertIsDisplayed()
        onNodeWithContentDescription("Back").performClick()
        runOnIdle { assertEquals(PAGE,c.journey.current) }
    }

    @Test fun aPrivateNoteAndItsSourcesStayOnThePersonalScreen() = runDesktopComposeUiTest(2322,1080) {
        val c = sampleAt(EDITOR)
        setContent {
            Row {
                Box(Modifier.size(1920.dp,1080.dp)) { Review(c,Viewport.TV,false,true) }
                if (c.link == PhoneLink.CONNECTED) Box(Modifier.size(402.dp,874.dp)) { Companion(c,true) }
            }
        }
        onNodeWithText(NOTE).assertDoesNotExist()
        onNodeWithContentDescription("Use phone").performClick()
        onAllNodesWithText(NOTE).assertCountEquals(1)
        onNodeWithContentDescription("Chapter 6   ·   " + BOOK).performClick()
        onAllNodesWithText(moments[1].passage).assertCountEquals(1)
        onNodeWithText("Continue on your phone").assertIsDisplayed()
        onNodeWithContentDescription("Return").performClick()
        onNodeWithContentDescription("Note options").performClick()
        onNodeWithContentDescription("Suggest an edit").performScrollTo().performClick()
        onNodeWithText("Continue on your phone").assertIsDisplayed()
        onNodeWithContentDescription("Back to the book").performClick()
        runOnIdle { assertEquals(PhoneLink.OFF, c.link); assertEquals(HOME,c.journey.current) }
        onNodeWithText(NOTE).assertDoesNotExist()
    }

    @Test fun draftAndUndoFollowAnEditAcrossLayouts() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(EDITOR)
        val wide = mutableStateOf(false)
        setContent {
            if (wide.value) Review(c,Viewport.TABLET,false,true)
            else Box(Modifier.size(360.dp,800.dp)) { Review(c,Viewport.SMALL,false,true) }
        }
        onNode(hasSetTextAction() and hasText(NOTE)).performTextReplacement("My own words")
        onNodeWithContentDescription("Note options").performClick()
        onNodeWithContentDescription("Suggest an edit").performScrollTo().performClick()
        runOnIdle { wide.value = true }
        onNodeWithText("My own words").assertIsDisplayed()
        onNodeWithContentDescription("Apply wording").performClick()
        onNodeWithContentDescription("Undo suggestion").performClick()
        onNodeWithText("My own words").assertIsDisplayed()
    }

    @Test fun practiceChoicesCanBeCorrectedAndClearedWithoutTyping() {
        val j = Journey()
        j.show(PAIRS)
        listOf(0,1).forEach { j.answerDrill(PAIRS,it) }
        assertTrue(j.hint)
        listOf(1,2,4,3,5,0).forEach { j.answerDrill(PAIRS,it) }
        assertTrue(j.checked)
        j.show(ORDER)
        assertFalse(j.checked)
        listOf(1,2,0).forEach { j.answerDrill(ORDER,it) }
        assertTrue(j.checked)
        j.show(BANK)
        listOf(2,1).forEach { j.answerDrill(BANK,it) }
        assertTrue(j.checked)
        j.resetChallenge()
        assertTrue(j.selected.isEmpty())
        assertFalse(j.checked)
    }

    @Test fun aFailedRevocationKeepsItsWarningUntilRetried() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(ACCOUNTS)
        setContent { Review(c,Viewport.PHONE,false,true) }
        onNodeWithContentDescription("ChatGPT").performClick()
        onNodeWithContentDescription("Disconnect").performClick()
        onNodeWithText("Provider confirmation pending").assertIsDisplayed()
        runOnIdle { assertTrue(c.journey.linked.isEmpty()) }
        onNodeWithContentDescription("Retry in preview").performClick()
        runOnIdle { assertEquals(ACCOUNTS, c.journey.current); assertEquals(-1,c.journey.pendingProvider) }
    }

    @Test fun returningToATabRestoresItsPlace() {
        val j = Journey()
        j.tab(LIBRARY)
        j.show(FIND)
        j.tab(BOOKS)
        j.tab(LIBRARY)
        assertEquals(FIND, j.current)
        j.tab(LIBRARY)
        assertEquals(LIBRARY,j.current)
    }
}
