package wordperch.ui.catalog.preview

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class SeriesSearchTest {
    @Test fun progressMovesOnlyOnReadAndCanBeUndone() {
        val c = sampleAt(SERIES)
        val j = c.journey
        val series = checkNotNull(j.seriesVisit)
        assertEquals(northLine[2], series.current(j))
        assertEquals(northLine[3], series.next(j, northLine[2]))
        c.inspectVolume(northLine[4])
        c.back()
        assertEquals(northLine[2], series.current(j))
        assertEquals(0, j.lastRead)
        series.complete(j, northLine[2])
        assertEquals(northLine[3], series.current(j))
        assertFalse(j.started(northLine[3]))
        series.undoCompletion(j)
        assertEquals(northLine[2], series.current(j))
        assertEquals(45, j.progress(northLine[2]))
        northLine.forEach { j.markRead(it) }
        assertNull(series.current(j))
        j.startFresh()
        assertTrue(northLine.none { j.finished(it) || j.started(it) })
        assertEquals(northLine.first(), series.current(j))
    }

    @Test fun searchDistinguishesLinkedRecordsAndFormats() {
        assertEquals(ResultKind.AUTHOR, searchCatalog("  MAE lIn ").first().kind)
        assertEquals(ResultKind.SERIES, searchCatalog("north LINE").first().kind)
        assertEquals(ResultKind.BOOK, searchCatalog("northbound").first().kind)
        assertEquals(ResultKind.AUDIOBOOK, searchCatalog("quiet north").first().kind)
        assertEquals(setOf(ResultKind.SHOW, ResultKind.BOOK), searchCatalog("After Hours").map { it.kind }.toSet())
        assertEquals("The Lost Car", searchCatalog("north line book 2").single().name)
        assertTrue(searchCatalog("winter sun").isEmpty())
        assertEquals("The North Line", searchCatalog("n").first().name)
        assertEquals("north line", spellingSuggestion("nroth line", false))
        assertEquals("north line", spellingSuggestion("nortth line", true))
        assertNull(spellingSuggestion("winter sun", false))
    }

    @Test fun phoneSearchPreservesSeriesAndReturnsToTheSameQuery() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(FIND)
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        onNodeWithContentDescription("Books, series, authors, audio").performTextInput("north")
        tap("Series")
        tap("Series · The North Line")
        tap("Up next · Cold Iron")
        onNodeWithText("Cold Iron").assertIsDisplayed()
        tap("Back")
        tap("Mark as read")
        onNodeWithContentDescription("Read book 4").assertIsDisplayed()
        tap("Undo")
        onNodeWithContentDescription("Resume").assertIsDisplayed()
        tap("Back")
        onNodeWithText("north").assertExists()
        runOnIdle { assertEquals(ResultKind.SERIES, c.journey.catalogSearch.scope) }
        tap("Clear")
        onNodeWithContentDescription("Book · The River Gate").assertIsDisplayed()
    }

    @Test fun librarySeriesBrowseIsSeparateFromGeneralSearch() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(LIBRARY)
        setContent { Review(c, Viewport.TABLET, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        tap("Library options")
        tap("Series")
        tap("Series · The Glass House")
        runOnIdle {
            assertEquals(7, c.journey.seriesVisit?.expected)
            assertEquals(6, c.journey.seriesVisit?.ids?.size)
        }
        tap("Back")
        onNodeWithContentDescription("Search series").assertIsDisplayed()
        tap("Back")
        tap("Search")
        onNodeWithContentDescription("Books, series, authors, audio").assertIsDisplayed()
    }

    @Test fun seriesFromDetailsPreservesTheBookThatLedThere() = runDesktopComposeUiTest(834,1194) {
        val c = sampleAt(DETAIL)
        setContent { Review(c, Viewport.PAD, false, true) }
        onNodeWithContentDescription("The Harbour novels").performScrollTo().performClick()
        onNodeWithContentDescription("The Last Light").performClick()
        onNodeWithContentDescription("Back").performClick()
        onNodeWithContentDescription("Back").performClick()
        runOnIdle {
            assertEquals(0, c.journey.book)
            assertEquals(DETAIL, c.journey.current)
            assertEquals(7, c.journey.chapter)
        }
    }

    @Test fun remoteCanSearchAndReturnToTheSeries() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(FIND)
        setContent { Review(c, Viewport.TV, false, true) }
        fun press(key: Key) = onRoot().performKeyInput { pressKey(key) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        onNodeWithContentDescription("a").assertIsFocused()
        for (letter in "north") tap(letter.toString())
        tap("Space")
        tap("l")
        tap("Delete")
        onNodeWithText("north ").assertExists()
        tap("Series · The North Line")
        onNodeWithContentDescription("Resume").assertIsFocused()
        press(Key.Escape)
        onNodeWithContentDescription("Series · The North Line").assertIsFocused()
    }

    @Test fun readerResumesAtTheSavedWordAndDoesNotAutoplay() = runDesktopComposeUiTest(1194,834) {
        val c = sampleAt(SERIES)
        setContent { Review(c, Viewport.TABLET, false, true) }
        onNodeWithContentDescription("Resume").performClick()
        runOnIdle {
            assertEquals(PAGE, c.journey.current)
            assertEquals(northLine[2], c.journey.lastRead)
            assertEquals(5, c.journey.beat)
            assertFalse(c.journey.playing)
        }
    }
}
