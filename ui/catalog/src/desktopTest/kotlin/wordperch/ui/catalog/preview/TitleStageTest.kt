package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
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
        assertEquals(12, story.partMinutesLeft(6))
        assertNull(story.partMinutesLeft(5))
        assertEquals("The crossing", story.active?.name)
        assertEquals(2, story.parts.sumOf { it.notes })
        j.chapter = 2
        val earlier = j.titleContent(false)
        assertEquals(168, earlier.edition?.book?.minutesLeft)
        assertEquals(28, earlier.partMinutesLeft(1))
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

    @Test fun coverCropsKeepTheirAspectAndNeverCrossIntoANeighbouringCover() {
        for (audio in listOf(false, true)) {
            val cell = if (audio) IntSize(512, 512) else IntSize(512, 768)
            val titles = if (audio) names.indices else sampleBooks.indices
            for (id in titles) for (display in Viewport.entries) {
                val aspect = display.w / (display.h * if (display.wide || display.short) 1f else .76f)
                val rect = jacketFrame(id, audio, cell, aspect)
                assertTrue(rect.left > 0 && rect.top > 0 && rect.right < cell.width && rect.bottom < cell.height)
                assertEquals(aspect, rect.width.toFloat() / rect.height, .03f)
            }
        }
        val frames = chapters.indices.map { jacketFrame(0, false, IntSize(512, 768), 16f / 9, it) }
        assertEquals(chapters.size, frames.distinct().size)
    }

    @Test fun compactControlsKeepSingleLineLabels() = runDesktopComposeUiTest(360,800) {
        val c = sampleAt(DETAIL)
        setContent { Review(c, Viewport.SMALL, false, true) }
        val text = onNodeWithText("Discover", useUnmergedTree = true).getUnclippedBoundsInRoot()
        assertTrue(text.bottom - text.top < 30.dp)
        onNodeWithContentDescription("Resume").assertHeightIsAtLeast(44.dp)
        onNodeWithContentDescription("Discover").assertWidthIsAtLeast(100.dp)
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
        onNodeWithContentDescription("Selected cover").assertIsNotDisplayed()
        press(Key.DirectionDown)
        focus(chapters.last())
        press(Key.DirectionLeft)
        focus(chapters[5])
        press(Key.DirectionUp)
        focus("Chapters")
        onNodeWithContentDescription("Selected cover").assertIsNotDisplayed()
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
