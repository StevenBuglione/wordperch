package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class TitleStageTest {
    @Test fun synopsisAndTimeReflectTheSelectedEdition() {
        val j = sampleAt(DETAIL).journey
        val story = j.titleContent(false)
        assertEquals(192, story.edition?.book?.minutes)
        assertEquals(12, story.edition?.book?.minutesLeft)
        assertEquals("The crossing", story.active?.name)
        assertEquals(2, story.parts.sumOf { it.notes })
        j.chapter = 2
        val earlier = j.titleContent(false)
        assertEquals(168, earlier.edition?.book?.minutesLeft)
        assertEquals(0, earlier.parts.sumOf { it.notes })
        assertFalse(earlier.canRecap)
        j.book = 8
        val sample = j.titleContent(false)
        assertTrue(sample.parts.isEmpty())
        assertNull(sample.current)
        assertNull(sample.edition?.book?.minutesLeft)
        assertNull(sample.series)
        assertFalse(sample.started)
    }

    @Test fun remoteOpensContentsAndReturnsToTheBook() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(DETAIL)
        setContent { Review(c,Viewport.TV,false,true) }
        fun press(key: Key) = onRoot().performKeyInput { pressKey(key) }
        fun focus(label: String) = onNodeWithContentDescription(label).assertIsFocused().assertIsDisplayed()
        focus("Resume")
        onNodeWithText("12 min left").assertIsDisplayed()
        onNodeWithContentDescription(chapters.last()).assertIsDisplayed()
        press(Key.DirectionDown)
        focus("Chapters")
        press(Key.Enter)
        focus(chapters.last())
        press(Key.Escape)
        focus("Resume")
        press(Key.DirectionRight)
        focus("Listen")
        press(Key.DirectionRight)
        focus("Discover")
        press(Key.Enter)
        onNodeWithText("A promise and a map").assertIsDisplayed()
        press(Key.Escape)
        focus("Resume")
        press(Key.Enter)
        runOnIdle { assertEquals(PAGE, c.journey.current); assertFalse(c.journey.playing) }
    }

    @Test fun directChapterSelectionKeepsTheFirstReadFreeOfSpoilers() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(FRESH)
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).performScrollTo().performClick()
        tap(BOOK)
        onNodeWithContentDescription("Read").assertIsDisplayed()
        onNodeWithContentDescription("Catch me up").assertDoesNotExist()
        onNodeWithText("12 min left").assertDoesNotExist()
        tap("Discover")
        onNodeWithContentDescription("Chapter 6").assertDoesNotExist()
        onNodeWithContentDescription("Back").performClick()
        tap(chapters.first())
        runOnIdle { assertEquals(1, c.journey.chapter); assertFalse(c.journey.playing) }
    }

    @Test fun relatedBookOpensAtTheTopWithoutOverwritingHistory() = runDesktopComposeUiTest(834,1194) {
        val c = sampleAt(DETAIL)
        setContent { Review(c, Viewport.PAD, false, true) }
        onNodeWithText("224").performScrollTo().assertIsDisplayed()
        onNodeWithText("48,000").assertExists()
        onNodeWithContentDescription(titles[1]).performScrollTo().performClick()
        onNodeWithContentDescription("Selected cover").assertIsDisplayed()
        onNodeWithText(sampleBooks[1].summary).assertIsDisplayed()
        onNodeWithText("12 min left").assertDoesNotExist()
        runOnIdle { assertEquals(0, c.journey.lastRead) }
    }
}
