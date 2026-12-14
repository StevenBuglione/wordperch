package wordperch.server.reading

import wordperch.reader.BookHistory
import wordperch.reader.FinishChange
import wordperch.reader.GoalsChange
import wordperch.reader.ReadingDay
import wordperch.reader.ReadingGoals
import wordperch.reader.ReadingStats
import wordperch.reader.StatsPeriod
import wordperch.reader.readingStreak
import wordperch.server.library.ReaderFailure
import java.sql.Connection
import java.time.DateTimeException
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset

/**
 * Reading statistics and goals (#140), from what the reader's devices already send while they read.
 *
 * Each confirmed-reading batch the server accepts adds the time since the one before and the words it covered to
 * the reader's total for that book and hour ([record]). The time is capped twice, so a reader who left the page open
 * isn't counted as reading: never more than [MAX_BATCH_MILLIS], and never slower than [SLOWEST_MILLIS_PER_WORD].
 * Statistics are each reader's own: no route shows them to anyone else, the owner included.
 */
internal object ReadingStatsStore {
    const val MAX_BATCH_MILLIS = 180_000L
    /** 50 words a minute: slower than that, the rest was a pause. */
    const val SLOWEST_MILLIS_PER_WORD = 1_200L
    /** The earliest finish a reader may record: books read long before WordPerch count too. */
    const val EARLIEST_FINISH = -2_208_988_800L // 1900-01-01
    private const val HOUR = 3_600_000L
    private val words = Regex("\\S+")

    /** Adds one accepted batch of [start]..[end] in [text], read over [elapsedMillis], at [nowMillis]. */
    fun record(db: Connection, principal: String, edition: String, text: String, start: Int, end: Int, elapsedMillis: Long, nowMillis: Long) {
        if (end <= start || start < 0 || end > text.length) return
        val count = words.findAll(text.substring(start, end)).count()
        if (count == 0) return
        val millis = elapsedMillis.coerceIn(0, minOf(MAX_BATCH_MILLIS, count * SLOWEST_MILLIS_PER_WORD))
        val book = db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
            it.setString(1, edition); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        } ?: return
        db.prepareStatement("""
            INSERT INTO reader_reading_time(principal_id, book_id, hour, millis, words) VALUES(?,?,?,?,?)
            ON CONFLICT(principal_id, book_id, hour) DO UPDATE SET
                millis=MIN(3600000, reader_reading_time.millis + excluded.millis), words=reader_reading_time.words + excluded.words
        """).use {
            it.setString(1, principal); it.setString(2, book); it.setLong(3, nowMillis / HOUR)
            it.setLong(4, millis); it.setLong(5, count.toLong()); it.executeUpdate()
        }
    }

    /** The zone a reader's days follow: theirs when it names a real one, otherwise UTC. */
    fun zone(name: String?): ZoneId = try {
        if (name.isNullOrBlank() || name.length > 64) ZoneOffset.UTC else ZoneId.of(name)
    } catch (_: DateTimeException) {
        ZoneOffset.UTC
    }

    fun stats(db: Connection, principal: String, zone: ZoneId, nowMillis: Long, title: (String) -> String): ReadingStats {
        val date = Instant.ofEpochMilli(nowMillis).atZone(zone).toLocalDate()
        val today = date.toEpochDay()
        fun dayOf(seconds: Long) = Instant.ofEpochSecond(seconds).atZone(zone).toLocalDate().toEpochDay()

        // Reading time by day, across all books.
        val millisByDay = HashMap<Long, Long>()
        val wordsByDay = HashMap<Long, Long>()
        var since: Long? = null
        db.prepareStatement("SELECT hour, SUM(millis), SUM(words) FROM reader_reading_time WHERE principal_id=? GROUP BY hour ORDER BY hour").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) {
                    val hour = r.getLong(1)
                    if (since == null) since = hour * 3600
                    val day = dayOf(hour * 3600)
                    millisByDay.merge(day, r.getLong(2), Long::plus)
                    wordsByDay.merge(day, r.getLong(3), Long::plus)
                }
            }
        }
        // Completed chapters count as reading on their day; ones backfilled from coverage have no real date.
        val chaptersByDay = HashMap<Long, Int>()
        db.prepareStatement("SELECT completed_at FROM reader_chapter_completion WHERE principal_id=? AND mode<>'coverage'").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> while (r.next()) chaptersByDay.merge(dayOf(r.getLong(1)), 1, Int::plus) }
        }
        val finishes = ArrayList<Pair<String, Long>>()
        db.prepareStatement("SELECT book_id, at FROM reader_finish_event WHERE principal_id=? ORDER BY at").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> while (r.next()) finishes += r.getString(1) to r.getLong(2) }
        }
        val finishedByDay = finishes.groupingBy { dayOf(it.second) }.eachCount()

        fun minutes(millis: Long) = ((millis + 30_000) / 60_000).toInt()
        val active = (millisByDay.filterValues { it >= 30_000 }.keys + chaptersByDay.keys).toSet()
        fun period(from: Long): StatsPeriod {
            val range = from..today
            return StatsPeriod(
                minutes = minutes(millisByDay.filterKeys { it in range }.values.sum()),
                words = wordsByDay.filterKeys { it in range }.values.sum(),
                booksFinished = finishedByDay.filterKeys { it in range }.values.sum(),
                activeDays = active.count { it in range },
            )
        }
        val weekStart = today - (date.dayOfWeek.value - 1)
        val recent = (today - 29)..today
        val recentMillis = millisByDay.filterKeys { it in recent }.values.sum()
        val recentWords = wordsByDay.filterKeys { it in recent }.values.sum()
        val speed = if (recentMillis >= ReadingStats.SPEED_MINUTES * 60_000L) (recentWords * 60_000 / recentMillis).toInt() else null
        val stripStart = today - 364
        val days = (millisByDay.keys + chaptersByDay.keys + finishedByDay.keys).filter { it in stripStart..today }.sorted().map {
            ReadingDay(it, minutes(millisByDay[it] ?: 0), chaptersByDay[it] ?: 0, finishedByDay[it] ?: 0)
        }
        return ReadingStats(
            zone = zone.id, today = today, countingSince = since, countingSinceDay = since?.let(::dayOf),
            week = period(weekStart), month = period(date.withDayOfMonth(1).toEpochDay()), year = period(LocalDate.of(date.year, 1, 1).toEpochDay()),
            streak = readingStreak(active, today), wordsPerMinute = speed, days = days,
            books = books(db, principal, finishes, title).map { b ->
                b.copy(startedDay = b.started?.let(::dayOf), finishDays = b.finishes.map(::dayOf))
            }, goals = goals(db, principal), minutesToday = minutes(millisByDay[today] ?: 0),
        )
    }

    private class Book(var started: Long? = null, var last: Long? = null, var millis: Long = 0) {
        fun saw(at: Long) {
            started = started?.let { minOf(it, at) } ?: at
            last = last?.let { maxOf(it, at) } ?: at
        }
    }

    private fun books(db: Connection, principal: String, finishes: List<Pair<String, Long>>, title: (String) -> String): List<BookHistory> {
        val books = LinkedHashMap<String, Book>()
        db.prepareStatement("SELECT book_id, MIN(hour), MAX(hour), SUM(millis) FROM reader_reading_time WHERE principal_id=? GROUP BY book_id").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                while (r.next()) books.getOrPut(r.getString(1)) { Book() }.apply {
                    saw(r.getLong(2) * 3600); saw(r.getLong(3) * 3600 + 3599); millis += r.getLong(4)
                }
            }
        }
        db.prepareStatement("""
            SELECT e.series_id, MIN(c.completed_at), MAX(c.completed_at) FROM reader_chapter_completion c
            JOIN reading_edition e ON e.id=c.edition_id WHERE c.principal_id=? AND c.mode<>'coverage' GROUP BY e.series_id
        """).use {
            it.setString(1, principal)
            it.executeQuery().use { r -> while (r.next()) books.getOrPut(r.getString(1)) { Book() }.apply { saw(r.getLong(2)); saw(r.getLong(3)) } }
        }
        val finished = finishes.groupBy({ it.first }, { it.second })
        for (book in finished.keys) books.getOrPut(book) { Book() }
        val ratings = HashMap<String, String>()
        db.prepareStatement("SELECT book_id, rating FROM reader_book_rating WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> while (r.next()) ratings[r.getString(1)] = r.getString(2) }
        }
        return books.map { (id, b) ->
            val ends = finished[id].orEmpty()
            BookHistory(id, title(id), b.started, ends, ((b.millis + 30_000) / 60_000).toInt(), ratings[id],
                listOfNotNull(b.last, ends.maxOrNull()).maxOrNull())
        }.sortedByDescending { it.lastRead ?: Long.MIN_VALUE }.take(1_000)
    }

    fun goals(db: Connection, principal: String): ReadingGoals =
        db.prepareStatement("SELECT books_per_year, minutes_per_day, revision FROM reader_reading_goal WHERE principal_id=?").use {
            it.setString(1, principal)
            it.executeQuery().use { r ->
                if (r.next()) ReadingGoals(r.getInt(1).takeIf { !r.wasNull() }, r.getInt(2).takeIf { !r.wasNull() }, r.getLong(3))
                else ReadingGoals()
            }
        }

    /** Sets or clears the reader's goals, if they are still the ones the reader saw. */
    fun setGoals(db: Connection, principal: String, change: GoalsChange, now: Long): ReadingGoals {
        if (!change.goals.valid) throw ReaderFailure("invalid_goals")
        val current = goals(db, principal)
        if (change.revision != current.revision) throw ReaderFailure("reading_goals_changed")
        db.prepareStatement("""
            INSERT INTO reader_reading_goal(principal_id, books_per_year, minutes_per_day, revision, updated_at) VALUES(?,?,?,?,?)
            ON CONFLICT(principal_id) DO UPDATE SET books_per_year=excluded.books_per_year, minutes_per_day=excluded.minutes_per_day,
                revision=excluded.revision, updated_at=excluded.updated_at
        """).use {
            it.setString(1, principal)
            change.booksPerYear.let { v -> if (v != null) it.setInt(2, v) else it.setNull(2, java.sql.Types.INTEGER) }
            change.minutesPerDay.let { v -> if (v != null) it.setInt(3, v) else it.setNull(3, java.sql.Types.INTEGER) }
            it.setLong(4, current.revision + 1); it.setLong(5, now); it.executeUpdate()
        }
        return goals(db, principal)
    }

    /**
     * Corrects one book's finish history: moves a finish, removes one, or adds one. It leaves the book's current
     * finished mark alone, so Home and the library don't change because a date was corrected.
     */
    fun changeFinish(db: Connection, principal: String, change: FinishChange, now: Long): List<Long> {
        val at = change.at
        // A date entered for today may be a little ahead of now (see finishAtNoon): it counts as now.
        val to = change.to?.let { if (it in now..now + 86_400) now else it }
        if (!change.valid || (to != null && to !in EARLIEST_FINISH..now)) throw ReaderFailure("invalid_finish")
        fun has(at: Long) = db.prepareStatement("SELECT 1 FROM reader_finish_event WHERE principal_id=? AND book_id=? AND at=?").use {
            it.setString(1, principal); it.setString(2, change.bookId); it.setLong(3, at); it.executeQuery().use { r -> r.next() }
        }
        if (at != null && !has(at)) throw ReaderFailure("invalid_finish")
        if (to != null && to != at && has(to)) throw ReaderFailure("finish_exists")
        if (at != null) db.prepareStatement("DELETE FROM reader_finish_event WHERE principal_id=? AND book_id=? AND at=?").use {
            it.setString(1, principal); it.setString(2, change.bookId); it.setLong(3, at); it.executeUpdate()
        }
        if (to != null) db.prepareStatement("INSERT INTO reader_finish_event(principal_id, book_id, at, source) VALUES(?,?,?,'reader')").use {
            it.setString(1, principal); it.setString(2, change.bookId); it.setLong(3, to); it.executeUpdate()
        }
        return db.prepareStatement("SELECT at FROM reader_finish_event WHERE principal_id=? AND book_id=? ORDER BY at").use {
            it.setString(1, principal); it.setString(2, change.bookId)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.getLong(1)) } }
        }
    }
}
