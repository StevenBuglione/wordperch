package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.graphics.*
import androidx.compose.ui.Modifier
import androidx.compose.foundation.layout.Box
import wordperch.ui.kit.WpTheme
import wordperch.ui.tokens.Mode
import wordperch.ui.tokens.Device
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

    @Test fun charactersFollowTheFinishedChaptersOfThisBookOnly() {
        val j = sampleAt(DETAIL).journey
        j.startFresh()
        assertTrue(j.titleContent(false).knownCharacters.isEmpty())
        j.show(PAGE)
        j.chapter = 2
        assertTrue(j.titleContent(false).knownCharacters.isEmpty())
        j.chapter = 3
        assertEquals(listOf(0, 2), j.titleContent(false).knownCharacters)
        j.chapter = 7
        assertEquals(people.indices.toList(), j.titleContent(false).knownCharacters)
        assertTrue(j.titleContent(true).knownCharacters.isEmpty())
        j.book = 1
        assertTrue(j.titleContent(false).knownCharacters.isEmpty())
    }

    @Test fun portraitCanReplaceItsSymbolWithoutChangingTheTarget() = runDesktopComposeUiTest(90,90) {
        val portrait = mutableStateOf<ImageBitmap?>(null)
        setContent {
            WpTheme(Device.PHONE, Mode.DARK, reduceMotion = true) {
                Box(Modifier.action("Mara") {}) { PersonBadge(StoryMark.COMPASS, 68.dp, portrait.value) }
            }
        }
        val target = onNodeWithContentDescription("Mara")
        val before = target.fetchSemanticsNode().boundsInRoot
        fun centerPixel() = target.captureToImage().toPixelMap()[34,34]
        val original = centerPixel()
        runOnIdle {
            // Exercise the image slot with a test swatch. No portrait enters the catalog.
            portrait.value = ImageBitmap(4,4).also { bitmap ->
                Canvas(bitmap).drawRect(0f, 0f, 4f, 4f, Paint().apply { color = Color.Magenta })
            }
        }
        assertEquals(before, target.fetchSemanticsNode().boundsInRoot)
        assertEquals(Color.Magenta, centerPixel())
        runOnIdle { portrait.value = null }
        assertEquals(original, centerPixel())
    }

    @Test fun earlyProfilesStopAtTheFirstKnownPassage() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(DETAIL)
        c.journey.chapter = 3
        setContent { Review(c, Viewport.PHONE, false, true) }
        onNodeWithContentDescription("Jory").assertDoesNotExist()
        onRoot().performTouchInput { swipeUp() }
        onNodeWithContentDescription("Elin").assertIsDisplayed().performClick()
        onNodeWithText(moments.first().passage).assertExists()
        onNodeWithText("AI biography   ·   Through Chapter 7").assertDoesNotExist()
        onNodeWithContentDescription("Relationships").assertDoesNotExist()
        onNodeWithContentDescription("Back").performClick()
        onNodeWithContentDescription("Elin").assertIsDisplayed()
        runOnIdle { assertEquals(3, c.journey.chapter) }
    }

    @Test fun authorAndCastShelfAreReachableFromTheHeroWithARemote() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(DETAIL)
        setContent { Review(c, Viewport.TV, false, true) }
        fun key(k: Key) = onRoot().performKeyInput { pressKey(k) }
        fun focus(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().assertIsFocused()
        repeat(3) { key(Key.DirectionRight) }
        focus("About Mae Linden")
        key(Key.Enter)
        focus(BOOK)
        onNodeWithContentDescription(titles[1]).assertIsDisplayed()
        key(Key.Escape)
        focus("About Mae Linden")
        key(Key.DirectionDown)
        focus("Show characters")
        key(Key.Enter)
        focus("Mara")
        key(Key.Enter)
        onNodeWithText("AI biography   ·   Through Chapter 7").assertIsDisplayed()
        key(Key.Escape)
        focus("Mara")
        key(Key.DirectionRight)
        focus("Jory")
        runOnIdle { assertEquals(0, c.journey.detailSection); assertEquals(7, c.journey.chapter) }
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
