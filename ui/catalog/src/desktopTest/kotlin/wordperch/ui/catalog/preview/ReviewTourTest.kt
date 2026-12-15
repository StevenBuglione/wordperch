package wordperch.ui.catalog.preview

import kotlin.test.*

class ReviewTourTest {
    @Test fun playRunsEveryDisplayAndReplaysFromTheBeginning() {
        val player = ReviewTour()
        player.toggle(Viewport.PHONE)
        val displays = mutableSetOf<Viewport>()
        var switched = false
        var controller = false
        while (player.playing) {
            val step = checkNotNull(player.step)
            val c = checkNotNull(player.current)
            displays += step.frame
            if (step.phone) {
                controller = true
                assertEquals(PhoneLink.CONNECTED, c.link)
                assertEquals(Viewport.TV, step.frame)
            }
            if (step.carry) {
                switched = true
                assertEquals(400, c.journey.wordsPerMinute)
                assertEquals(Place.FOCUS, c.journey.current)
                assertFalse(c.journey.playing)
            }
            player.advance()
        }
        assertTrue(controller && switched && player.finished)
        assertEquals(Viewport.entries.toSet(), displays)
        player.toggle(Viewport.TV)
        assertTrue(player.playing)
        assertEquals(0, player.index)
        player.stop()
        assertFalse(player.active)
    }

    @Test fun pauseAndSeekRestoreTheSameInteractiveState() {
        val player = ReviewTour()
        player.start(TourMode.SHOWCASE, Viewport.PHONE)
        while (player.current?.journey?.playing == false && player.playing) player.advance()
        val c = checkNotNull(player.current)
        assertTrue(c.journey.playing)
        player.pause()
        val at = player.index
        player.advance()
        assertEquals(at, player.index)
        assertFalse(c.journey.playing)
        player.toggle(Viewport.PHONE)
        assertTrue(c.journey.playing)
        player.pause(interacting = true)
        c.visit(Place.HOME)
        player.toggle(Viewport.PHONE)
        assertEquals(Place.FOCUS, player.current?.journey?.current)
        player.seek(at - 1)
        assertTrue(checkNotNull(player.current).journey.adjustingSpeed)
        assertFalse(player.playing)
        player.seek(player.chapterStart(1))
        assertEquals(Viewport.LANDSCAPE, player.step?.frame)
    }

    @Test fun castTourCanBeOpenedAtAnyPointWithoutLosingTheReadingBoundary() {
        val player = ReviewTour()
        player.start(TourMode.SHOWCASE, Viewport.PHONE)
        val first = player.steps.indexOfFirst { it.chapter == "Meet the cast" }
        assertTrue(first > 0)
        fun at(offset: Int): Conversation {
            player.seek(first + offset)
            return checkNotNull(player.current)
        }
        val later = at(4)
        assertEquals(StudyPage.BIO, later.study.current?.page)
        assertTrue(later.journey.titleContent(false).canRecap)
        val earlier = at(2)
        assertEquals(StudyPage.BIO, earlier.study.current?.page)
        assertFalse(earlier.journey.titleContent(false).canRecap)
        assertEquals(listOf(0, 2), earlier.journey.titleContent(false).knownCharacters)
        assertTrue(at(0).journey.titleContent(false).knownCharacters.isEmpty())
        assertEquals(people.indices.toList(), at(3).journey.titleContent(false).knownCharacters)
    }

    @Test fun eachDisplayCanRunItsOwnTourAndTheFullCatalog() {
        for (frame in Viewport.entries) {
            val player = ReviewTour()
            player.start(TourMode.SINGLE, frame)
            while (player.playing) {
                assertEquals(frame, player.step?.frame)
                if (player.step?.phone == true) assertEquals(Viewport.TV, frame)
                player.advance()
            }
            assertTrue(player.finished)
            player.start(TourMode.CATALOG, frame)
            assertEquals(Place.entries.size + Scene.entries.size, player.steps.size)
            for (i in player.steps.indices) {
                assertEquals(i, player.index)
                assertNotNull(player.current)
                player.advance()
            }
            assertTrue(player.finished)
        }
    }
}
