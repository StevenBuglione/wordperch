package wordperch.reader

import kotlinx.serialization.Serializable

/*
 * Reading statistics and goals (#140). Everything here comes from what the reader already sends while reading: the
 * time and words of each confirmed-reading batch, completed chapters and finished books. Days are the reader's own,
 * in their time zone, as epoch-day numbers (days since 1970-01-01 there).
 */

/** About 300 words make a printed page. */
const val WORDS_PER_PAGE = 300

/** The reader's statistics, as their server worked them out for their time zone. */
@Serializable
data class ReadingStats(
    /** The time zone the days follow, such as `Europe/Paris`. */
    val zone: String,
    /** Today, as an epoch day in [zone]. */
    val today: Long,
    /** When reading time was first counted, in epoch seconds; null when none has been yet. */
    val countingSince: Long? = null,
    /** [countingSince] as an epoch day in [zone]. */
    val countingSinceDay: Long? = null,
    val week: StatsPeriod = StatsPeriod(),
    val month: StatsPeriod = StatsPeriod(),
    val year: StatsPeriod = StatsPeriod(),
    val streak: ReadingStreak = ReadingStreak(),
    /** Words per minute over the last 30 days, once there are at least [SPEED_MINUTES] minutes to go on. */
    val wordsPerMinute: Int? = null,
    /** Every day in the last year with any reading, oldest first. */
    val days: List<ReadingDay> = emptyList(),
    /** Every book with reading time, a completed chapter or a finish, most recently read first. */
    val books: List<BookHistory> = emptyList(),
    val goals: ReadingGoals = ReadingGoals(),
    val minutesToday: Int = 0,
) {
    companion object {
        const val SPEED_MINUTES = 10
    }
}

/** One stretch of time: this week (from Monday), month or year. */
@Serializable
data class StatsPeriod(val minutes: Int = 0, val words: Long = 0, val booksFinished: Int = 0, val activeDays: Int = 0) {
    /** About how many printed pages the words make. */
    val pages: Long get() = words / WORDS_PER_PAGE
}

/**
 * Days in a row with some reading, forgiving one missed day at a time. [days] counts only days read. The streak is
 * still alive while the last day read is today, yesterday or the day before; [readToday] says whether today counts yet.
 */
@Serializable
data class ReadingStreak(val days: Int = 0, val longest: Int = 0, val readToday: Boolean = false)

/** One day the reader read on. */
@Serializable
data class ReadingDay(val day: Long, val minutes: Int, val chapters: Int = 0, val finished: Int = 0)

/** One book's history: when the reader started it, each time they finished it, and the time they spent in it. */
@Serializable
data class BookHistory(
    val bookId: String,
    val title: String,
    /** The first sign of reading, in epoch seconds; null when it came before statistics were kept. */
    val started: Long? = null,
    /** Each finish in epoch seconds, oldest first. More than one is a reread. */
    val finishes: List<Long> = emptyList(),
    val minutes: Int = 0,
    /** loved, liked or not, as the reader rated it. */
    val rating: String? = null,
    val lastRead: Long? = null,
    /** [started] and [finishes] as epoch days in the reader's zone, for showing them. */
    val startedDay: Long? = null,
    val finishDays: List<Long> = emptyList(),
)

/** The reader's optional goals. Nothing reminds them of these. */
@Serializable
data class ReadingGoals(val booksPerYear: Int? = null, val minutesPerDay: Int? = null, val revision: Long = 0) {
    val valid get() = (booksPerYear == null || booksPerYear in 1..1000) && (minutesPerDay == null || minutesPerDay in 1..1440)
}

/** Sets or clears the goals. [revision] is the one the reader saw: 0 when they had none. */
@Serializable
data class GoalsChange(val booksPerYear: Int? = null, val minutesPerDay: Int? = null, val revision: Long = 0) {
    val goals get() = ReadingGoals(booksPerYear, minutesPerDay)
}

/**
 * A finish the reader entered as a date: noon UTC that day, which is the same date in every time zone from UTC−12
 * to UTC+11. A date that is today may land a little ahead of now; the server takes it as now.
 */
fun finishAtNoon(epochDay: Long): Long = epochDay * 86_400 + 43_200

/**
 * Corrects the finish history of one book. With [at] and [to], moves that finish; with only [at], removes it; with only
 * [to], adds one, such as a reread or a read from before WordPerch. Times are epoch seconds.
 */
@Serializable
data class FinishChange(val bookId: String, val at: Long? = null, val to: Long? = null) {
    val valid get() = bookId.length in 1..200 && (at != null || to != null)
}

/** A book's finishes after a correction, oldest first, in epoch seconds. */
@Serializable
data class FinishDates(val finishes: List<Long>)

/**
 * The streak for [active] days (epoch days with any reading) as of [today]. One missed day between two days read is
 * forgiven; two in a row end the streak.
 */
fun readingStreak(active: Collection<Long>, today: Long): ReadingStreak {
    val days = active.filter { it <= today }.distinct().sorted()
    if (days.isEmpty()) return ReadingStreak()
    // The longest run anywhere, with single-day gaps allowed.
    var longest = 0
    var run = 0
    var previous: Long? = null
    for (day in days) {
        run = if (previous != null && day - previous <= 2) run + 1 else 1
        longest = maxOf(longest, run)
        previous = day
    }
    val last = days.last()
    // Today isn't missed until it ends, so the one forgiven day may be yesterday.
    val current = if (today - last <= 2) run else 0
    return ReadingStreak(current, longest, days.contains(today))
}

/** The calendar date of an epoch day: year, month (1–12) and day of the month. */
fun civilDate(epochDay: Long): Triple<Int, Int, Int> {
    // Days from 0000-03-01, in 400-year eras of 146,097 days.
    val z = epochDay + 719_468
    val era = (if (z >= 0) z else z - 146_096) / 146_097
    val doe = z - era * 146_097
    val yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365
    val doy = doe - (365 * yoe + yoe / 4 - yoe / 100)
    val mp = (5 * doy + 2) / 153
    val day = (doy - (153 * mp + 2) / 5 + 1).toInt()
    val month = (if (mp < 10) mp + 3 else mp - 9).toInt()
    val year = (yoe + era * 400 + if (month <= 2) 1 else 0).toInt()
    return Triple(year, month, day)
}

/** Monday is 0 and Sunday 6. 1970-01-01 was a Thursday. */
fun weekday(epochDay: Long): Int = (((epochDay + 3) % 7 + 7) % 7).toInt()
