package wordperch.ui.screens.settings

import kotlinx.coroutines.test.runTest
import wordperch.reader.BookHistory
import wordperch.reader.ReadingStreak
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals

/** The words Your reading (#140) shows that are read in composition: dates, the streak and a book's history. */
class ReadingStatsWordsTest {
    private val today = 20_801L // Monday, December 14, 2026

    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun datesReadNaturally() {
        assertEquals(listOf("Today", "Yesterday", "Dec 1", "Dec 31, 2025"),
            composed { listOf(today, today - 1, today - 13, today - 348).map { statsDate(it, today) } })
    }

    @Test fun theStreakAndHistorySayWhatTheyMean() {
        assertEquals("No streak yet", composed { streakText(ReadingStreak()) })
        assertEquals("1 day", composed { streakText(ReadingStreak(1, 1, true)) })
        assertEquals("12 days", composed { streakText(ReadingStreak(12, 30, true)) })
        val reread = BookHistory("b", "The River Gate", 1, listOf(2, 3), 980, "loved", 3, startedDay = today - 64, finishDays = listOf(today - 41, today - 9))
        assertEquals("Started Oct 11 · Finished 2 times, last Dec 5 · 16 h", composed { bookLine(reread, today) })
        assertEquals("Before statistics were kept", composed { bookLine(BookHistory("o", "Old"), today) })
    }
}
