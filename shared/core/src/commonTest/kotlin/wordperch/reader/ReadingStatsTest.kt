package wordperch.reader

import kotlin.test.Test
import kotlin.test.assertEquals

class ReadingStatsTest {
    @Test
    fun aStreakForgivesOneMissedDayButNotTwo() {
        val today = 20_436L // any day: only the differences matter
        assertEquals(ReadingStreak(), readingStreak(emptyList(), today))
        // Read every other day: each gap is one day, so it holds.
        assertEquals(ReadingStreak(4, 4, true), readingStreak(listOf(today - 6, today - 4, today - 2, today), today))
        // Yesterday wasn't read yet today isn't over: the streak is alive, not counting today.
        assertEquals(ReadingStreak(2, 2, false), readingStreak(listOf(today - 3, today - 2), today))
        // Two missed days in a row end it; the longest stays.
        assertEquals(ReadingStreak(0, 3, false), readingStreak(listOf(today - 7, today - 6, today - 5), today))
        assertEquals(ReadingStreak(1, 3, true), readingStreak(listOf(today - 7, today - 6, today - 5, today), today))
        // Days after today (a clock behind the server's) don't count.
        assertEquals(ReadingStreak(1, 1, true), readingStreak(listOf(today, today + 1), today))
    }

    @Test
    fun epochDaysBecomeCalendarDatesAndWeekdays() {
        assertEquals(Triple(1970, 1, 1), civilDate(0))
        assertEquals(Triple(2026, 12, 14), civilDate(20_801))
        assertEquals(Triple(2024, 2, 29), civilDate(19_782))
        assertEquals(Triple(1969, 12, 31), civilDate(-1))
        assertEquals(3, weekday(0), "1970-01-01 was a Thursday")
        assertEquals(0, weekday(20_801), "2026-12-14 is a Monday")
        assertEquals(6, weekday(-4), "1969-12-28 was a Sunday")
    }

    @Test
    fun aDateEnteredIsNoonUtcAndGoalsAreChecked() {
        assertEquals(20_801L * 86_400 + 43_200, finishAtNoon(20_801))
        assertEquals(true, ReadingGoals(24, 30).valid)
        assertEquals(true, ReadingGoals().valid)
        assertEquals(false, ReadingGoals(0, null).valid)
        assertEquals(false, ReadingGoals(null, 1_441).valid)
        assertEquals(10L, StatsPeriod(words = 3_299).pages)
        assertEquals(false, FinishChange("book").valid)
    }
}
