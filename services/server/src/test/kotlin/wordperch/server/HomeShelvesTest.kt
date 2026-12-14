package wordperch.server

import wordperch.server.library.HomeShelves
import wordperch.server.library.HomeShelves.Book
import wordperch.server.library.HomeShelves.History
import java.time.LocalDate
import kotlin.test.*

/** Home's curated rows (#99) over a synthetic library: each rule, the limits, and same-day stability. */
class HomeShelvesTest {
    private val day = LocalDate.of(2026, 12, 14)
    private val now = 1_800_000_000L
    private val month = 30L * 24 * 3600

    /** Four series of four by writers A, B, C and A; standalones by D; short books by E; winter and holiday titles by F. */
    private val library: List<Book> = buildList {
        for ((s, w) in listOf("s1" to "A", "s2" to "B", "s3" to "C", "s4" to "A")) for (i in 1..4) add(Book("$s-$i", s, 4, i, 120_000, listOf(w)))
        for (i in 1..7) add(Book("d$i", "d$i", 1, 1, 90_000, listOf("D")))
        for (i in 1..4) add(Book("e$i", "e$i", 1, 1, 20_000, listOf("E")))
        add(Book("w1", "w1", 1, 1, 80_000, listOf("F"), listOf("Winter")))
        add(Book("w2", "w2", 1, 1, 80_000, listOf("F"), listOf("Fantasy", "Snow")))
        add(Book("w3", "w3", 1, 1, 80_000, listOf("F"), listOf("Arctic adventure")))
        add(Book("h1", "h1", 1, 1, 80_000, listOf("F"), listOf("Christmas")))
    }
    private val history = History(
        finished = setOf("s1-1", "s1-2", "s2-1", "s3-1", "s4-1", "d1"),
        started = setOf("s1-3x", "d2", "d3", "d4", "s2-2"),
        touched = mapOf("d2" to now - 7 * month, "d3" to now - 8 * month, "d4" to now - 9 * month, "s2-2" to now - month),
        taken = emptySet(),
    )
    private fun curate(day: LocalDate = this.day, wpm: Int = 250, books: List<Book> = library, h: History = history) =
        HomeShelves.curate("reader-1", day, now, wpm, books, h)

    @Test fun nextInYourSeriesOffersTheBookAfterTheLastFinished() {
        val rows = curate()
        val next = rows.single { it.id == "series" }
        // s1: finished 1 and 2, so 3. s2: 2 is started, so it's in Continue reading instead. s3 and s4: 2.
        assertEquals(setOf("s1-3", "s3-2", "s4-2"), next.books.toSet())
        assertFalse("s2-2" in next.books, "a book in progress stays in Continue reading")
    }

    @Test fun rowsWithFewerThanThreeBooksAreLeftOut() {
        val sparse = History(setOf("s1-1"), emptySet(), emptyMap(), emptySet())
        assertNull(curate(h = sparse).firstOrNull { it.id == "series" }, "one next book isn't a row")
    }

    @Test fun authorsYouFinishOfferOnlyTheFirstUnreadOfASeries() {
        val authors = curate().single { it.id == "authors" }.books
        // Writers A, B, C and D have finished books. Their series are begun, so only D's unread standalones are left.
        assertEquals(setOf("d5", "d6", "d7"), authors.toSet())
        assertFalse("d1" in authors, "finished")
        assertFalse(authors.any { it in setOf("d2", "d3", "d4") }, "started books aren't unread")
    }

    @Test fun shortReadsFitTheReadersSpeed() {
        val short = curate().single { it.id == "short" }.books
        assertEquals(setOf("e1", "e2", "e3", "e4"), short.toSet())
        // At 150 words a minute, 20,000 words take over two hours.
        assertNull(curate(wpm = 150).firstOrNull { it.id == "short" })
        // Out-of-range speeds use 250.
        assertNotNull(curate(wpm = 5).firstOrNull { it.id == "short" })
    }

    @Test fun backOnYourShelfHoldsBooksUntouchedForSixMonths() {
        val shelf = curate().single { it.id == "shelf" }.books
        assertEquals(listOf("d2", "d3", "d4"), shelf, "most recently touched first")
        assertFalse("s2-2" in shelf, "read a month ago")
    }

    @Test fun theSeasonalRowNeedsTheLibrarysOwnGenres() {
        // December: three winter matches and one holiday match, so winter wins and nothing is invented.
        val december = curate().single { it.id == "season" }
        assertEquals("For winter evenings", december.title)
        assertEquals(setOf("w1", "w2", "w3"), december.books.toSet())
        // No season in April.
        assertNull(curate(day = LocalDate.of(2026, 4, 2)).firstOrNull { it.id == "season" })
        // In December without matching genres, no row.
        assertNull(curate(books = library.map { it.copy(genres = emptyList()) }).firstOrNull { it.id == "season" })
        // Enough holiday books take the holiday row.
        val festive = library + listOf(Book("h2", "h2", 1, 1, 80_000, listOf("F"), listOf("Holiday")), Book("h3", "h3", 1, 1, 80_000, listOf("F"), listOf("Christmas romance")))
        assertEquals("Holiday reads", curate(books = festive).single { it.id == "season" }.title)
    }

    @Test fun atMostFiveRowsAndEachBookOnce() {
        val rows = curate()
        assertTrue(rows.size <= 5)
        val all = rows.flatMap { it.books }
        assertEquals(all.size, all.toSet().size, "a book appears in one row only")
        assertTrue(rows.all { it.books.size in HomeShelves.MIN_BOOKS..HomeShelves.MAX_BOOKS })
        assertEquals(listOf("series", "authors", "short", "shelf", "season"), rows.map { it.id }, "display order")
    }

    @Test fun theSameDayGivesTheSameRowsAndTheNextMayDiffer() {
        assertEquals(curate(), curate())
        val many = (1..40).map { Book("x$it", "x$it", 1, 1, 10_000, listOf("E")) }
        val today = curate(books = many).single { it.id == "short" }.books
        assertEquals(today, curate(books = many).single { it.id == "short" }.books)
        assertNotEquals(today, curate(day = day.plusDays(1), books = many).single { it.id == "short" }.books)
    }

    @Test fun booksHomeAlreadyShowsOrTheReaderHidStayOff() {
        val hidden = history.copy(taken = setOf("e1", "e2"))
        assertNull(curate(h = hidden).firstOrNull { it.id == "short" }, "two books left isn't a row")
    }
}
