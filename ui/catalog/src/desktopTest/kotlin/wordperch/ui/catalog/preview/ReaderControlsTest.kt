package wordperch.ui.catalog.preview

import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class ReaderControlsTest {
    @Test fun readerSwitchesModesAtTheSameWordAndXrayPauses() = runDesktopComposeUiTest(402, 874) {
        val c = sampleAt(FOCUS)
        val j = c.journey
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(name: String) = onNodeWithContentDescription(name).assertIsDisplayed().performClick()
        tap("Faster")
        runOnIdle { assertEquals(375, j.wordsPerMinute); assertFalse(j.playing) }
        tap("Reading speed")
        tap("500 WPM")
        runOnIdle { assertEquals(500, j.wordsPerMinute); assertFalse(j.adjustingSpeed) }
        tap("Next sentence")
        val at = runOnIdle { j.beat.also { assertTrue(it > 0) } }
        for (mode in listOf(PAGE, LISTEN, FOCUS)) {
            onNodeWithContentDescription(mode.label).assertDoesNotExist()
            tap("Reading mode")
            tap(mode.label)
            runOnIdle { assertEquals(mode, j.current); assertFalse(j.playing); assertEquals(at, j.beat) }
        }
        tap("Play")
        tap("X-Ray")
        val paused = runOnIdle { j.beat.also { assertEquals(XRAY, j.current); assertFalse(j.playing) } }
        tap("Mara")
        runOnIdle { assertEquals(StudyPage.BIO, c.study.current?.page); c.back() }
        tap("Back")
        runOnIdle { assertEquals(FOCUS, j.current); assertEquals(paused, j.beat); assertFalse(j.playing) }
    }

    @Test fun landscapeControlsAndShortcutsRemainAvailable() = runDesktopComposeUiTest(874, 402) {
        val c = sampleAt(FOCUS)
        setContent { Review(c, Viewport.LANDSCAPE, true, true) }
        for (label in listOf("Slower", "Faster", "Play", "Reading mode", "X-Ray", "Chat", "Chapters")) {
            onNodeWithContentDescription(label).assertIsDisplayed()
        }
        onNodeWithContentDescription("Reading position").performTouchInput { click(center) }
        runOnIdle { assertTrue(c.journey.beat > 5) }
        onNodeWithContentDescription("Reading speed").performClick()
        onNodeWithContentDescription("600 WPM").assertIsDisplayed().performClick()
        runOnIdle { assertEquals(600, c.journey.wordsPerMinute) }
    }

    @Test fun dockStaysPutAndMenuCanBeCancelledWithoutLosingYourPlace() = runDesktopComposeUiTest(360, 800) {
        val c = sampleAt(PAGE)
        setContent { Review(c, Viewport.SMALL, true, true) }
        val dock = listOf("Reading mode", "X-Ray", "Display", "Chat")
        fun positions() = dock.map { onNodeWithContentDescription(it).assertIsDisplayed().fetchSemanticsNode().boundsInRoot }
        val original = positions()
        assertTrue(original.first().top > 680)
        for (mode in listOf(FOCUS, LISTEN, PAGE)) {
            onNodeWithContentDescription("Reading mode").performClick()
            onNodeWithContentDescription(mode.label).assertIsDisplayed().performClick()
            assertEquals(original, positions())
        }
        onNodeWithContentDescription("Reading mode").performClick()
        runOnIdle { c.back(); assertFalse(c.journey.choosingMode); assertEquals(PAGE, c.journey.current) }
        assertEquals(original, positions())
    }

    @Test fun activeReplyKeepsVoiceAndModelWithoutUsage() = runDesktopComposeUiTest(360, 800) {
        val c = Conversation(Scene.CHAT)
        setContent { Review(c, Viewport.SMALL, false, true) }
        onNode(hasSetTextAction()).performTextInput("Hold this draft")
        onNodeWithContentDescription("Choose model").assertIsDisplayed().performClick()
        onNodeWithContentDescription("Opus 5.5").performClick()
        onNodeWithContentDescription("Usage").assertDoesNotExist()
        onNodeWithContentDescription("Start voice").assertIsDisplayed().performClick()
        runOnIdle { assertEquals(Surface.VOICE, c.surface) }
        onNodeWithContentDescription("Back to chat").performClick()
        onNodeWithText("Hold this draft").assertIsDisplayed()
        onNodeWithText("Opus 5.5").assertIsDisplayed()
        onNodeWithContentDescription("Send").assertIsDisplayed()
    }
}
