package wordperch.server.library

import java.time.LocalDate
import java.time.MonthDay

/**
 * Home's curated rows (#99, phase 1): plain rules over one reader's own library and history, with no AI.
 *
 * - Each row needs [MIN_BOOKS] books or it's left out, holds at most [MAX_BOOKS], and a book appears in one row only.
 * - There are at most five: Next in your series, Unread from authors you finish, Short reads for tonight, Back on
 *   your shelf, and a seasonal row when the library's own genres match the season. Nothing is invented.
 * - The choice and order hold for the whole day, from the reader and the date: Home doesn't shuffle on every open.
 */
internal object HomeShelves {
    const val MIN_BOOKS = 3
    const val MAX_BOOKS = 12
    /** A short read takes under this long at the reader's Reading speed. */
    const val SHORT_MINUTES = 120
    /** A started book untouched this long is back on the shelf. */
    const val STALE_SECONDS = 183L * 24 * 3600
    const val DEFAULT_WPM = 250

    /** A book the reader may open, as the rules see it. */
    data class Book(
        val id: String, val series: String, val seriesBooks: Int, val position: Int, val words: Long,
        val writers: List<String>, val genres: List<String> = emptyList(),
    )

    /**
     * What the reader has done: [finished] and [started] books, [touched] each started book's last reading in epoch
     * seconds, and [taken] books Home already shows elsewhere (the hero, Also reading, Up next) or that they hid.
     */
    data class History(
        val finished: Set<String>, val started: Set<String>, val touched: Map<String, Long>, val taken: Set<String>,
    )

    data class Row(val id: String, val title: String, val books: List<String>)

    /** A season: its window in the year, the genre words that match it, and its row's title. */
    data class Season(val from: MonthDay, val to: MonthDay, val words: List<String>, val title: String) {
        fun covers(day: LocalDate): Boolean {
            val d = MonthDay.from(day)
            return if (from <= to) d in from..to else d >= from || d <= to
        }
    }

    /** In order of preference: a holiday row wins over the winter one in December. US holidays and seasons. */
    val seasons = listOf(
        Season(MonthDay.of(10, 1), MonthDay.of(10, 31), listOf("halloween", "horror", "ghost", "gothic", "spooky", "supernatural", "paranormal"), "For October nights"),
        Season(MonthDay.of(11, 20), MonthDay.of(12, 31), listOf("christmas", "holiday", "hanukkah", "festive"), "Holiday reads"),
        Season(MonthDay.of(12, 1), MonthDay.of(2, 29), listOf("winter", "snow", "arctic", "polar"), "For winter evenings"),
        Season(MonthDay.of(6, 1), MonthDay.of(8, 31), listOf("summer", "beach", "seaside"), "Summer reads"),
    )

    /** A well-mixed sort key, so each day's order is unrelated to the last. */
    private fun key(text: String): Long =
        java.nio.ByteBuffer.wrap(java.security.MessageDigest.getInstance("SHA-256").digest(text.toByteArray())).long

    fun curate(reader: String, day: LocalDate, now: Long, wpm: Int, books: List<Book>, history: History): List<Row> {
        val speed = wpm.takeIf { it in 60..2400 } ?: DEFAULT_WPM
        val byId = books.associateBy { it.id }
        val bySeries = books.filter { it.seriesBooks > 1 }.groupBy { it.series }.mapValues { (_, b) -> b.sortedBy { it.position } }
        // The same reader on the same day gets the same picks in the same order.
        fun daily(ids: Collection<String>) = ids.sortedBy { key("$reader|$day|$it") }
        val used = HashSet<String>(history.taken)
        fun untouched(b: Book) = b.id !in history.finished && b.id !in history.started && b.id !in used
        // A book that opens what the reader hasn't begun: a single book, or the first of a series they haven't started.
        fun opening(b: Book): Boolean {
            val series = bySeries[b.series] ?: return true
            return series.none { it.id in history.finished || it.id in history.started } && series.first().id == b.id
        }
        fun row(id: String, title: String, picks: List<String>): Row? {
            val chosen = picks.filter { it !in used }.take(MAX_BOOKS)
            if (chosen.size < MIN_BOOKS) return null
            used += chosen
            return Row(id, title, chosen)
        }

        // Back on your shelf goes first: the books are the reader's own, and they leave Continue reading for it.
        val stale = history.started.filter { it !in history.finished && it in byId && now - (history.touched[it] ?: now) >= STALE_SECONDS }
            .sortedByDescending { history.touched[it] ?: 0L }
        val shelf = row("shelf", "Back on your shelf", stale)

        val next = daily(bySeries.values.mapNotNull { series ->
            val last = series.indexOfLast { it.id in history.finished }.takeIf { it >= 0 } ?: return@mapNotNull null
            series.drop(last + 1).firstOrNull { it.id !in history.finished }?.takeIf(::untouched)?.id
        })
        val nextRow = row("series", "Next in your series", next)

        val favourites = books.filter { it.id in history.finished }.flatMap { it.writers }.toSet()
        val authorsRow = row("authors", "Unread from authors you finish",
            daily(books.filter { b -> untouched(b) && opening(b) && b.writers.any { it in favourites } }.map { it.id }))

        val shortRow = row("short", "Short reads for tonight",
            daily(books.filter { b -> untouched(b) && opening(b) && b.words > 0 && b.words / speed < SHORT_MINUTES }.map { it.id }))

        val season = seasons.filter { it.covers(day) }.firstNotNullOfOrNull { s ->
            val matches = books.filter { b -> untouched(b) && opening(b) && b.genres.any { g -> s.words.any { w -> w in g.lowercase() } } }
            if (matches.size - matches.count { it.id in used } < MIN_BOOKS) null else row("season", s.title, daily(matches.map { it.id }))
        }
        return listOfNotNull(nextRow, authorsRow, shortRow, shelf, season)
    }
}
