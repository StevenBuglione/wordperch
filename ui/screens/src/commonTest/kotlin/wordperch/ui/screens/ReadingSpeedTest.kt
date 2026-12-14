package wordperch.ui.screens

import wordperch.client.DisplayBook
import wordperch.client.SectionInfo
import wordperch.ui.screens.reader.ReadingSpeed
import wordperch.ui.screens.reader.minutesAt
import wordperch.ui.screens.reader.minutesLeftAt
import wordperch.ui.screens.reader.readingTime
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** One Reading speed behind every time estimate (#181): the server counts words, the client times them. */
class ReadingSpeedTest {
    @Test
    fun wordsAreTimedAtTheReadersSpeed() {
        assertEquals(3f, readingTime(600, 99, 200))
        val chapter = SectionInfo("c7.xhtml", 7, 9_000, chapter = 7, minutes = 6, words = 1_500)
        assertEquals(6, chapter.minutesAt(250))
        assertEquals(10, chapter.minutesAt(150))
        assertEquals(3, chapter.minutesAt(500))
        val book = DisplayBook("b", "Harbor", "Fiction", coverPath = "c", minutesLeft = 400, wordsLeft = 100_000)
        assertEquals(400, book.minutesLeftAt(250))
        assertEquals(200, book.minutesLeftAt(500))
    }

    @Test
    fun anOlderServersMinutesAreScaledTheSameWay() {
        // Older servers send minutes at 250 words a minute and no word counts.
        val chapter = SectionInfo("c7.xhtml", 7, 9_000, chapter = 7, minutes = 6)
        assertEquals(3, chapter.minutesAt(500))
        assertEquals(0, SectionInfo("cover.xhtml", 0, 0).minutesAt(250))
        assertNull(DisplayBook("b", "Harbor", "Fiction", coverPath = "c").minutesLeftAt(250))
    }

    @Test
    fun aChangeOfSpeedReachesEveryEstimate() {
        val was = ReadingSpeed.wpm
        try {
            val chapter = SectionInfo("c7.xhtml", 7, 9_000, chapter = 7, words = 3_000)
            ReadingSpeed.wpm = 300
            assertEquals(10, chapter.minutesAt())
            ReadingSpeed.wpm = 200
            assertEquals(15, chapter.minutesAt())
        } finally {
            ReadingSpeed.wpm = was
        }
    }
}
