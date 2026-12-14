package wordperch.server.library

import wordperch.reader.SeriesVolumes
import java.time.LocalDate

/**
 * Home's curated rows for one reader (#99): plain rules over their own library and history, and the household
 * edition's themed rows narrowed to what they may open and haven't read.
 *
 * - Each row needs [MIN_BOOKS] books or it's left out, holds at most [MAX_BOOKS], and a book appears in one row only.
 * - At most [MAX_ROWS]: Next in your series, Unread from authors you finish, Short reads for tonight, Back on your
 *   shelf, Because you read, and the edition's themed rows. When there are more, a pinned or leading theme and the
 *   reader's own shelf come first.
 * - The choice and order hold for the whole day, from the reader and the date: Home doesn't shuffle on every open.
 * - A themed row puts the books nearest the reader's taste first: the genres of the books they finished.
 */
internal object HomeShelves {
    const val MIN_BOOKS = 3
    const val MAX_BOOKS = 12
    const val MAX_ROWS = 5
    /** A short read takes under this long at the reader's Reading speed. */
    const val SHORT_MINUTES = 120
    /** A started book untouched this long is back on the shelf. */
    const val STALE_SECONDS = 183L * 24 * 3600
    const val DEFAULT_WPM = 250

    /** A book the reader may open, as the rules see it. [genres] holds the library's genres and tags. */
    data class Book(
        val id: String, val series: String, val seriesBooks: Int, val position: Int, val words: Long,
        val writers: List<String>, val genres: List<String> = emptyList(), val title: String = id,
        /** Its number in the series, when the library gives one: the series' order, and its gaps (#136). */
        val number: Double? = null,
    )

    /**
     * What the reader has done: [finished] and [started] books, [touched] each started book's last reading in epoch
     * seconds, and [taken] books Home already shows elsewhere (the hero, Also reading, Up next) or that they hid.
     * [lastFinished] is the book they finished most recently, for Because you read.
     */
    data class History(
        val finished: Set<String>, val started: Set<String>, val touched: Map<String, Long>, val taken: Set<String>,
        val lastFinished: String? = null,
    )

    /** A themed row of the household edition: its theme and the books it offers, in the edition's order. */
    data class Theme(
        val theme: String, val title: String, val why: String, val accent: String, val books: List<String>,
        val lead: Boolean = false, val pinned: Boolean = false,
    )

    /** One row. Themed rows all have the id `season`, so Settings turns them off together; [theme] tells them apart. */
    data class Row(
        val id: String, val title: String, val books: List<String>, val why: String? = null,
        val theme: String? = null, val accent: String? = null, val lead: Boolean = false,
        /** A line under a book, by its ID: what reading on to it skips, "Book 4 isn't in your library" (#136). */
        val notes: Map<String, String> = emptyMap(),
    )

    /** A well-mixed sort key, so each day's order is unrelated to the last. */
    internal fun key(text: String): Long =
        java.nio.ByteBuffer.wrap(java.security.MessageDigest.getInstance("SHA-256").digest(text.toByteArray())).long

    /** The themed rows from the calendar alone over [books]: what Home shows when the server has no edition. */
    fun calendarThemes(day: LocalDate, books: List<Book>): List<Theme> = HomeCalendar.active(day, emptyList()).mapNotNull { a ->
        val ids = books.filter { HomeCalendar.matches(a.words, a.tag, it.genres) }.map { it.id }
        if (ids.size < MIN_BOOKS) null else Theme(a.id, a.title, a.why, a.accent, ids.map { it to key("$day|$it") }.sortedBy { it.second }.map { it.first }, a.lead)
    }

    fun curate(
        reader: String, day: LocalDate, now: Long, wpm: Int, books: List<Book>, history: History,
        themes: List<Theme> = calendarThemes(day, books),
        /** Whether Next in your series says which volumes it skips; off when the reader hides missing volumes (#136). */
        missingNotes: Boolean = true,
    ): List<Row> {
        val speed = wpm.takeIf { it in 60..2400 } ?: DEFAULT_WPM
        val byId = books.associateBy { it.id }
        val bySeries = books.filter { it.seriesBooks > 1 }.groupBy { it.series }
            .mapValues { (_, b) -> b.sortedWith(compareBy({ it.number == null }, { it.number }, { it.position })) }
        // The same reader on the same day gets the same picks in the same order.
        // Each book's key is worked out once: a sort compares each book many times, and a large library has thousands (#77).
        fun daily(ids: Collection<String>) = ids.map { it to key("$reader|$day|$it") }.sortedBy { it.second }.map { it.first }
        val used = HashSet<String>(history.taken)
        fun untouched(b: Book) = b.id !in history.finished && b.id !in history.started && b.id !in used
        // A book that opens what the reader hasn't begun: a single book, or the first of a series they haven't started.
        fun opening(b: Book): Boolean {
            val series = bySeries[b.series] ?: return true
            return series.none { it.id in history.finished || it.id in history.started } && series.first().id == b.id
        }
        fun take(picks: List<String>): List<String>? =
            picks.filter { it !in used }.take(MAX_BOOKS).takeIf { it.size >= MIN_BOOKS }?.also { used += it }

        // The reader's taste: how many of the books they finished carry each genre.
        val taste = books.filter { it.id in history.finished }.flatMap { b -> b.genres.map { it.lowercase() }.distinct() }
            .groupingBy { it }.eachCount()
        fun affinity(b: Book) = b.genres.sumOf { taste[it.lowercase()] ?: 0 }

        val stale = history.started.filter { it !in history.finished && it in byId && now - (history.touched[it] ?: now) >= STALE_SECONDS }
            .sortedByDescending { history.touched[it] ?: 0L }
        val shelf = { take(stale)?.let { Row("shelf", "Back on your shelf", it, "Started, then left for six months or more") } }
        fun themed(t: Theme): () -> Row? = {
            val picks = t.books.mapNotNull(byId::get).filter { untouched(it) && opening(it) }
            val ranked = picks.withIndex().sortedWith(compareByDescending<IndexedValue<Book>> { affinity(it.value) }.thenBy { it.index })
                .map { it.value.id }
            take(ranked)?.let { Row("season", t.title, it, t.why, t.theme, t.accent, t.lead || t.pinned) }
        }
        val series = {
            val notes = HashMap<String, String>()
            val next = daily(bySeries.values.mapNotNull { s ->
                val last = s.indexOfLast { it.id in history.finished }.takeIf { it >= 0 } ?: return@mapNotNull null
                val book = s.drop(last + 1).firstOrNull { it.id !in history.finished }?.takeIf(::untouched) ?: return@mapNotNull null
                // The series' next owned book, past any the reader's library lacks; the row says which it skips.
                if (missingNotes) SeriesVolumes.skippedText(SeriesVolumes.skipped(s[last].number, book.number, SeriesVolumes.missing(s.map { it.number })))
                    ?.let { notes[book.id] = it }
                book.id
            })
            take(next)?.let { picked -> Row("series", "Next in your series", picked, "What comes next in series you're reading",
                notes = notes.filterKeys { it in picked }) }
        }
        val authors = {
            val favourites = books.filter { it.id in history.finished }.flatMap { it.writers }.toSet()
            take(daily(books.filter { b -> untouched(b) && opening(b) && b.writers.any { it in favourites } }.map { it.id }))
                ?.let { Row("authors", "Unread from authors you finish", it, "By writers whose books you've finished") }
        }
        val because = {
            history.lastFinished?.let(byId::get)?.takeIf { it.genres.isNotEmpty() }?.let { seed ->
                val labels = seed.genres.map { it.lowercase() }.toSet()
                val near = books.filter { b -> b.series != seed.series && b.writers.none { it in seed.writers } && untouched(b) && opening(b) }
                    .map { it to it.genres.count { g -> g.lowercase() in labels } }.filter { it.second > 0 }
                    .map { Triple(it.first, it.second, key("$reader|$day|${it.first.id}")) }.sortedWith(compareByDescending<Triple<Book, Int, Long>> { it.second }.thenBy { it.third })
                    .map { it.first to it.second }
                    .map { it.first.id }
                take(near)?.let { Row("because", "Because you read ${seed.title}", it, "${seed.genres.first()}, like the last book you finished") }
            }
        }
        val short = {
            take(daily(books.filter { b -> untouched(b) && opening(b) && b.words > 0 && b.words / speed < SHORT_MINUTES }.map { it.id }))
                ?.let { Row("short", "Short reads for tonight", it, "Under two hours at your reading speed") }
        }
        // In order of claim: when there are more rows than room, or two rows want one book, the earlier one wins.
        val first = themes.filter { it.pinned || it.lead }
        val claims: List<Pair<String, () -> Row?>> = first.map { "theme:${it.theme}" to themed(it) } +
            listOf("shelf" to shelf, "series" to series, "authors" to authors, "because" to because) +
            themes.filter { it !in first }.map { "theme:${it.theme}" to themed(it) } + listOf("short" to short)
        val rows = HashMap<String, Row>()
        for ((name, claim) in claims) {
            if (rows.size >= MAX_ROWS) break
            claim()?.let { rows[name] = it }
        }
        // Shown in a fixed order: the reader's own rows, then the themes as the edition ordered them.
        return listOf("series", "authors", "short", "shelf", "because").mapNotNull { rows[it] } + themes.mapNotNull { rows["theme:${it.theme}"] }
    }
}
