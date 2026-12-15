package wordperch.ui.catalog.preview

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.v2.runDesktopComposeUiTest
import kotlin.test.*
import wordperch.ui.catalog.preview.Place.*

@OptIn(ExperimentalTestApi::class)
class SearchJourneyTest {
    @Test fun recallUsesReadingEvidenceAndNeverInventsAMatch() {
        val j = Journey()
        assertEquals("The Last Light", lookup(j, voiceSample).single().name)
        assertEquals(listOf("The Last Light", "Salt & Stars"), lookup(j, "a lighthouse").map { it.name })
        assertEquals("Salt & Stars", lookup(j, "audiobook about a lighthouse").single().name)
        assertEquals("Cold Iron", lookup(j, "What comes after Signal Fire?").single().name)
        assertEquals("Cold Iron", lookup(j, "next in The North Line").single().name)
        assertEquals("After Rain", lookup(j, "After Rain").first().name)
        assertEquals("After Hours", lookup(j, "After Hours").first().name)
        assertTrue(lookup(j, "winter sun").isEmpty())
        assertTrue(lookup(j, "what comes after Last Stop?").isEmpty())
        assertTrue(lookup(j, "Books I started").all { j.started(it.id) })
        j.startFresh()
        assertTrue(lookup(j, voiceSample).isEmpty())
        assertTrue(lookup(j, "Books I started").isEmpty())
    }

    @Test fun privateAndUnreadContentStayOutOfPublicMatches() {
        val j = Journey()
        assertTrue(lookup(j, "trust").none { it.kind == ResultKind.NOTE })
        assertTrue(lookup(j, "trust", notes = true).any { it.kind == ResultKind.NOTE })
        assertEquals(ResultKind.PASSAGE, lookup(j, "one hour for each line").first().kind)
        assertEquals(ResultKind.PERSON, lookup(j, "Jory").first().kind)
        j.catalogSearch.apply {
            type("trust")
            submit()
            includeNotes = true
        }
        j.choose("reader", 1)
        assertTrue(lookup(j, "trust", notes = true).none { it.kind == ResultKind.NOTE })
        assertFalse(j.catalogSearch.includeNotes)
        assertTrue(j.catalogSearch.recent.isEmpty())
        assertEquals("", j.catalogSearch.query.text.toString())
        j.startFresh()
        assertTrue(lookup(j, "one hour for each line").isEmpty())
        assertTrue(lookup(j, "Jory").isEmpty())
    }

    @Test fun webLookupNeverFadesTheShelfEvenWhenReversed() = runDesktopComposeUiTest(1440,900) {
        val c = sampleAt(HOME)
        setContent { Review(c, Viewport.WEB, false, false) }
        fun shelfPixels(): List<Color> {
            val image = onRoot().captureToImage().toPixelMap()
            return (100..780 step 40).flatMap { y -> (100..900 step 80).map { x -> image[x, y] } }
        }
        val before = shelfPixels()
        assertTrue(before.distinct().size > 10)
        mainClock.autoAdvance = false
        try {
            onNodeWithContentDescription("Search").performClick()
            mainClock.advanceTimeBy(112)
            runOnIdle { assertEquals(FIND, c.journey.current) }
            assertEquals(before, shelfPixels())
            runOnIdle { c.back() }
            mainClock.advanceTimeBy(64)
            assertEquals(before, shelfPixels())
            runOnIdle { c.journey.search(quick = true) }
            mainClock.advanceTimeBy(340)
            onNodeWithContentDescription("Books, series, authors, audio").assertIsFocused()
            assertEquals(before, shelfPixels())
            onNodeWithContentDescription("Close search").performClick()
            mainClock.advanceTimeBy(260)
            onNodeWithContentDescription("Search").assertIsDisplayed()
            assertEquals(before, shelfPixels())
        } finally {
            mainClock.autoAdvance = true
        }
    }

    @Test fun narrowWebExpandsInPlaceAndHonorsReduceMotion() = runDesktopComposeUiTest(600,760) {
        val c = sampleAt(LIBRARY)
        setContent { Review(c, Viewport.COMPACT, false, true) }
        onNodeWithContentDescription("Search").performClick()
        onNodeWithContentDescription("Books, series, authors, audio").assertIsFocused().performTextInput("north")
        onNodeWithContentDescription("Series · The North Line").assertIsDisplayed()
        onNodeWithContentDescription("Close search").performClick()
        onNodeWithContentDescription("Search").assertIsDisplayed()
        runOnIdle { assertEquals(LIBRARY, c.journey.current) }
    }

    @Test fun desktopLookupHandlesKeyboardAndReturnsToTheSameShelf() = runDesktopComposeUiTest(1440,900) {
        val c = sampleAt(LIBRARY)
        setContent { Review(c, Viewport.WEB, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        fun press(k: Key) = onRoot().performKeyInput { pressKey(k) }
        tap("Search")
        onNodeWithContentDescription("Books, series, authors, audio").assertIsFocused().performTextInput("north")
        press(Key.DirectionDown)
        press(Key.DirectionDown)
        press(Key.Enter)
        runOnIdle { assertEquals(DETAIL, c.journey.current); assertEquals("Northbound", titles[c.journey.book]) }
        tap("Back")
        onNodeWithContentDescription("Book · Northbound").assertIsDisplayed()
        tap("See all results")
        onNodeWithText("north").assertExists()
        tap("Back")
        runOnIdle { assertEquals(LIBRARY, c.journey.current) }
    }

    @Test fun phoneRemembersAResultAndCanRemoveItsHistory() = runDesktopComposeUiTest(402,874) {
        val c = sampleAt(FIND)
        setContent { Review(c, Viewport.PHONE, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        tap("Voice search")
        tap("Search")
        tap("Book · The Last Light")
        tap("Back")
        onNodeWithText("From your reading last winter").assertIsDisplayed()
        tap("Clear")
        tap("Repeat $voiceSample")
        tap("Clear")
        tap("Remove $voiceSample")
        onNodeWithText("Recent").assertDoesNotExist()
    }

    @Test fun tvReceivesOnlyTheSubmittedQueryAndRestoresFocus() = runDesktopComposeUiTest(1920,1080) {
        val c = sampleAt(FIND)
        val s = c.journey.catalogSearch
        setContent { Review(c, Viewport.TV, false, true) }
        fun tap(label: String) = onNodeWithContentDescription(label).assertIsDisplayed().performClick()
        tap("Type on phone")
        runOnIdle {
            s.phoneInput = androidx.compose.foundation.text.input.TextFieldState("after Signal Fire")
            assertTrue(s.query.text.isEmpty())
            c.sendPhoneSearch()
        }
        tap("Book · Cold Iron")
        tap("Back")
        onNodeWithContentDescription("Book · Cold Iron").assertIsFocused()
        runOnIdle { assertTrue(s.recent.isEmpty()); assertEquals(PhoneLink.OFF, c.link) }
        tap("Type on phone")
        tap("Cancel")
        runOnIdle { assertFalse(s.phone); assertTrue(s.phoneInput.text.isEmpty()) }
    }

    @Test fun replayPreservesEachSearchAcrossAllDisplays() {
        for (frame in Viewport.entries) {
            val tour = ReviewTour()
            tour.start(TourMode.SEARCH, frame)
            fun jump(label: String): Journey {
                val step = tour.steps.indexOfFirst { it.caption == label }
                assertTrue(step >= 0)
                tour.seek(step)
                return checkNotNull(tour.current).journey
            }
            val returned = jump("Keep the filter and your place")
            assertEquals(FIND, returned.current)
            assertEquals(ResultKind.BOOK, returned.catalogSearch.scope)
            assertEquals("Book · Signal Fire", returned.catalogSearch.selected)
            assertEquals(HOME, jump("Return to Home").current)
            assertEquals(AUDIO, jump("Choose the audiobook").current)
            assertEquals(FIND, jump("Return without losing your spot").current)
            assertEquals(LIBRARY, jump("Return to Library").current)
            tour.seek(0, play = true)
            while (tour.playing) {
                assertEquals(frame, tour.step?.frame)
                tour.advance()
            }
            assertTrue(tour.finished)
        }
    }
}
