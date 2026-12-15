package wordperch.ui.catalog.preview

import androidx.compose.ui.test.*
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.runtime.mutableStateOf
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.Box
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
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
        onNodeWithContentDescription("X-Ray").assertDoesNotExist()
        onNodeWithContentDescription("Pause").performTouchInput { click(center) }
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

    @Test fun playbackIsCenteredOnEveryDisplay() = runDesktopComposeUiTest(1920,1280) {
        val frame = mutableStateOf(Viewport.PHONE)
        val c = sampleAt(FOCUS)
        setContent {
            val screen = frame.value
            Box(Modifier.size(screen.w.dp, screen.h.dp)) {
                Review(c, screen, false, true)
            }
        }
        for (screen in Viewport.entries) {
            runOnIdle { frame.value = screen }
            fun bounds(name: String) = onNodeWithContentDescription(name).assertIsDisplayed().fetchSemanticsNode().boundsInRoot
            val play = bounds("Play")
            assertEquals(screen.w / 2f, play.center.x, 1f, screen.label)
            assertTrue(bounds("Previous sentence").right <= play.left)
            assertTrue(bounds("Next sentence").left >= play.right)
            assertEquals(screen.h / 2f, play.center.y, 1f, screen.label)
            assertTrue(bounds("Reading speed").top >= play.bottom, screen.label)
            assertTrue(bounds("Reading position").top >= play.bottom)
            assertTrue(bounds("Reading mode").top >= play.bottom)
        }
    }

    @Test fun paperPlaybackIsBlackAndPauseRestoresTheSameWord() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(FOCUS)
        setContent { Review(c, Viewport.TABLET, true, true) }
        val at = onNodeWithText("Mara").fetchSemanticsNode().boundsInRoot
        mainClock.autoAdvance = false
        onNodeWithContentDescription("Play").performTouchInput { click(center) }
        mainClock.advanceTimeBy(48)
        assertEquals(at, onNodeWithText("Mara").fetchSemanticsNode().boundsInRoot)
        for (item in listOf("Reading position", "Reading mode", "Play", "Reading speed", "Chapters", "Chat"))
            onNodeWithContentDescription(item).assertDoesNotExist()
        onNodeWithContentDescription("Chapter progress").assertIsDisplayed()
        val pixels = onRoot().captureToImage().toPixelMap()
        for (x in listOf(0,597,1193)) for (y in listOf(0,70,625,720,833)) assertEquals(Color.Black, pixels[x,y])
        mainClock.advanceTimeBy(430)
        val beat = runOnIdle { c.journey.beat }
        assertTrue(beat > 0)
        onRoot().performKeyInput { pressKey(Key.Spacebar) }
        mainClock.advanceTimeBy(48)
        mainClock.autoAdvance = true
        onNodeWithContentDescription("Play").assertIsDisplayed()
        onNodeWithContentDescription("Chapter progress").assertDoesNotExist()
        runOnIdle { assertEquals(beat, c.journey.beat); assertFalse(c.journey.playing) }
        onRoot().performKeyInput { pressKey(Key.Spacebar) }
        onNodeWithContentDescription("Pause").assertExists()
        onRoot().performKeyInput { pressKey(Key.Spacebar) }
        onNodeWithContentDescription("Play").assertIsDisplayed()
    }

    @Test fun remoteCanPauseWithoutFocusingAnInvisibleControl() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(FOCUS)
        setContent { Review(c, Viewport.TV, false, true) }
        fun press(key: Key) = onRoot().performKeyInput { pressKey(key) }
        onNodeWithContentDescription("Play").assertIsFocused()
        press(Key.Enter)
        onNodeWithContentDescription("Pause").assertIsFocused()
        onNodeWithContentDescription("Bookmark").assertDoesNotExist()
        press(Key.Enter)
        onNodeWithContentDescription("Play").assertIsFocused()
        press(Key.Escape)
        runOnIdle { assertEquals(HOME, c.journey.current); assertFalse(c.journey.playing) }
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
