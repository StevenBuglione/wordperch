package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class AuthorPageTest {
    @Test fun worksAreScopedToAuthorAndSeriesStayInReadingOrder() {
        val mae = AuthorVisit(0, null)
        assertEquals(58, mae.books.distinct().size)
        assertEquals(58, mae.books.map { titles[it] }.distinct().size)
        assertEquals(6, mae.series.size)
        mae.open("Books")
        assertEquals(BOOK, titles[mae.results().first()])
        mae.sort = 1
        assertEquals("Blue Glass", titles[mae.results().first()])
        for (series in mae.series) {
            mae.open(series)
            assertEquals((1..mae.results().size).toList(), mae.results().map { sampleBooks[it].volume })
        }
        assertEquals(listOf(3), AuthorVisit(3, null).books)
    }

    @Test fun phoneReturnsFromAResultToTheSameSearchThenTheOriginalBook() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(DETAIL)
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        tap("About Mae Linden")
        tap("See all 58 Books")
        onNodeWithContentDescription("Search by title or series").performTextInput("North Line")
        onNodeWithText("6 books").assertIsDisplayed()
        tap("Reading order for The North Line")
        onNodeWithText("In reading order").assertIsDisplayed()
        tap("Northbound")
        tap("Back")
        onNodeWithText("In reading order").assertIsDisplayed()
        tap("Back")
        onNodeWithText("North Line").assertExists()
        tap("Northbound")
        onNodeWithContentDescription("Selected cover").assertIsDisplayed()
        tap("Back")
        onNodeWithText("North Line").assertExists()
        tap("Back")
        onNodeWithText("58 books   ·   6 series").assertIsDisplayed()
        tap("Back")
        onNodeWithContentDescription("Resume").assertIsDisplayed()
        runOnIdle { assertEquals(0, c.journey.book); assertEquals(0, c.journey.lastRead) }
    }

    @Test fun remoteMovesDownToSeriesAndRestoresTheChosenVolume() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(AUTHOR)
        setContent { Review(c, Viewport.TV, false, true) }
        fun press(key: Key) = onRoot().performKeyInput { pressKey(key) }
        fun focus(label: String) = onNodeWithContentDescription(label).assertIsFocused().assertIsDisplayed()
        focus(BOOK)
        press(Key.DirectionDown)
        focus("The Harbour novels")
        press(Key.DirectionRight)
        focus("The North Line")
        press(Key.Enter)
        focus("Northbound")
        press(Key.DirectionRight)
        focus("The Lost Car")
        press(Key.Enter)
        focus("Read")
        press(Key.Escape)
        focus("The Lost Car")
        press(Key.Escape)
        focus("The North Line")
    }

    @Test fun seriesOpensTheFirstVolumeAndReturnsWithoutChangingHistory() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(AUTHOR)
        setContent { Review(c, Viewport.TABLET, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        tap("Saltwater Bay")
        onNodeWithText("In reading order").assertIsDisplayed()
        tap("Saltwater")
        onNodeWithText("SALTWATER BAY   ·   BOOK 1").assertIsDisplayed()
        tap("Back")
        onNodeWithText("In reading order").assertIsDisplayed()
        tap("Back")
        onNodeWithContentDescription("Saltwater Bay").assertIsDisplayed()
    }
}
