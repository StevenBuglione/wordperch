package wordperch.ui.screens

import wordperch.client.ImportReport
import wordperch.reader.BookHistory
import wordperch.reader.ReadingStreak
import wordperch.ui.screens.settings.*
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/** The words Your reading (#140) shows, from synthetic figures. */
class ReadingStatsTextTest {
    private val today = 20_801L // Monday, December 14, 2026

    @Test
    fun timeDatesAndCountsReadNaturally() {
        assertEquals(listOf("0 min", "45 min", "1 h", "3 h 20 min", "10 h", "1,234 h"),
            listOf(0, 45, 60, 200, 610, 74_040).map(::readingTimeText))
        assertEquals(listOf("Today", "Yesterday", "Dec 1", "Dec 31, 2025"), listOf(today, today - 1, today - 13, today - 348).map { statsDate(it, today) })
        assertEquals("2,336", grouped(2_336))
        assertEquals("1,000,000", grouped(1_000_000))
    }

    @Test
    fun aTypedDateIsReadOnlyWhenItIsReal() {
        assertEquals(today, parseStatsDate("2026-12-14"))
        assertEquals(today, parseStatsDate(" 2026/12/14 "))
        assertEquals("2026-12-14", isoDate(today))
        assertNull(parseStatsDate("2026-02-30"))
        assertNull(parseStatsDate("14 December"))
        assertNull(parseStatsDate("1899-12-31"))
    }

    @Test
    fun theStreakPaceAndHistorySayWhatTheyMean() {
        assertEquals("No streak yet", streakText(ReadingStreak()))
        assertEquals("12 days", streakText(ReadingStreak(12, 30, true)))
        assertEquals("One missed day doesn't break it. Your longest is 30 days.", streakNote(ReadingStreak(12, 30, true)))
        assertEquals("Read today to keep it going. One missed day doesn't break it.", streakNote(ReadingStreak(4, 4, false)))
        assertEquals("About the 250 words a minute you set.", speedText(240, 250))
        assertEquals("Not enough reading yet to tell. You set 250 words a minute.", speedText(null, 250))
        assertEquals(true, speedText(320, 250).startsWith("Faster"))
        val reread = BookHistory("b", "The River Gate", 1, listOf(2, 3), 980, "loved", 3, startedDay = today - 64, finishDays = listOf(today - 41, today - 9))
        assertEquals("Started Oct 11 · Finished 2 times, last Dec 5 · 16 h", bookLine(reread, today))
        assertEquals("Before statistics were kept", bookLine(BookHistory("o", "Old"), today))
        assertEquals(listOf(0, 1, 2, 3, 4, 1), listOf(0 to 0, 5 to 0, 15 to 0, 45 to 0, 90 to 0, 0 to 1).map { heatLevel(it.first, it.second) })
    }

    @Test
    fun anImportSaysWhenItPutBackReadingStatistics() {
        assertEquals("Put back 2 finish dates, your reading time, your goals.", importSummary(ImportReport(readingTime = 40, finishes = 2, goals = 1)))
    }
}
