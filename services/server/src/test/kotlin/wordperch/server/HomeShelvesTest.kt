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

    @Test fun nextInYourSeriesSkipsMissingVolumesAndSaysWhich() {
        // s1 numbered 1, 2, 2.5, 5: past 2 comes 2.5, then 5 with 3 and 4 missing. s3 numbered 1, 2, 4, 6: past 1 comes 2.
        val numbered = library.map { b ->
            when (b.series) {
                "s1" -> b.copy(number = listOf(1.0, 2.0, 2.5, 5.0)[b.position - 1])
                "s3" -> b.copy(number = listOf(1.0, 2.0, 4.0, 6.0)[b.position - 1])
                else -> b
            }
        }
        val past = history.copy(finished = history.finished + "s1-3")
        val row = HomeShelves.curate("reader-1", day, now, 250, numbered, past).single { it.id == "series" }
        assertEquals(setOf("s1-4", "s3-2", "s4-2"), row.books.toSet())
        assertEquals(mapOf("s1-4" to "Books 3 and 4 aren't in your library"), row.notes)
        // A reader who hides missing volumes isn't told.
        assertEquals(emptyMap(), HomeShelves.curate("reader-1", day, now, 250, numbered, past, missingNotes = false).single { it.id == "series" }.notes)
        // Out-of-order positions still read by number: 2.5 comes after 2 even when the library lists it last.
        val shuffled = numbered.map { if (it.id == "s1-3") it.copy(position = 9) else it }
        assertEquals(setOf("s1-3", "s3-2", "s4-2"), HomeShelves.curate("reader-1", day, now, 250, shuffled, history).single { it.id == "series" }.books.toSet())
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
        // Enough holiday books add the holiday row, which leads from December 15.
        val festive = library + listOf(Book("h2", "h2", 1, 1, 80_000, listOf("F"), listOf("Holiday")), Book("h3", "h3", 1, 1, 80_000, listOf("F"), listOf("Christmas romance")))
        val holiday = curate(books = festive).single { it.theme == "holiday" }
        assertEquals("Holiday reads", holiday.title)
        assertEquals("Christmas is on December 25", holiday.why)
        assertFalse(holiday.lead)
        assertTrue(curate(day = LocalDate.of(2026, 12, 15), books = festive).single { it.theme == "holiday" }.lead)
    }

    private fun theme(id: String, books: List<String>, lead: Boolean = false, pinned: Boolean = false) =
        HomeShelves.Theme(id, "Row $id", "Because of $id", "ink", books, lead, pinned)

    @Test fun anEditionsThemesKeepOnlyBooksTheReaderMayOpenAndHasntRead() {
        // The edition offers books from every library; this reader's library lacks z1 and z2, and finished d1.
        val rows = curate(day = LocalDate.of(2026, 4, 2)).let {
            HomeShelves.curate("reader-1", LocalDate.of(2026, 4, 2), now, 250, library, history,
                listOf(theme("club", listOf("z1", "z2", "d1", "w1", "w2"))))
        }
        assertNull(rows.firstOrNull { it.theme == "club" }, "two books left isn't a row")
        val club = HomeShelves.curate("reader-1", LocalDate.of(2026, 4, 2), now, 250, library, history,
            listOf(theme("club", listOf("z1", "d1", "w1", "w2", "w3")))).single { it.theme == "club" }
        assertEquals(listOf("w1", "w2", "w3"), club.books)
        assertEquals("season", club.id)
        assertEquals("Because of club", club.why)
    }

    @Test fun themedRowsPutTheReadersTasteFirst() {
        val books = library + listOf(
            Book("g1", "g1", 1, 1, 80_000, listOf("R"), listOf("Mystery")), Book("g2", "g2", 1, 1, 80_000, listOf("G"), listOf("Mystery")),
            Book("k1", "k1", 1, 1, 80_000, listOf("Q"), listOf("Romance")), Book("k2", "k2", 1, 1, 80_000, listOf("K"), listOf("Romance")),
            Book("k3", "k3", 1, 1, 80_000, listOf("K"), listOf("Romance")), Book("k4", "k4", 1, 1, 80_000, listOf("K"), listOf("Romance")),
        )
        val themes = listOf(theme("t", listOf("k2", "k3", "k4", "k1")))
        // A reader who finished a romance (by another writer, so Unread from authors doesn't take these) sees the
        // romances in the edition's order.
        val romantic = history.copy(finished = history.finished + "k1")
        assertEquals(listOf("k2", "k3"), HomeShelves.curate("r", day, now, 250, books, romantic, themes).firstOrNull { it.theme == "t" }?.books?.take(2))
        // One who finished mysteries sees mysteries first.
        val mysteries = history.copy(finished = history.finished + "g1")
        val mixed = listOf(theme("t", listOf("k1", "k2", "g2")))
        assertEquals("g2", HomeShelves.curate("r", day, now, 250, books, mysteries, mixed).single { it.theme == "t" }.books.first())
    }

    @Test fun becauseYouReadFollowsTheLastFinishedBook() {
        val books = library + listOf(Book("seed", "seed", 1, 1, 80_000, listOf("S"), listOf("Mystery", "Thriller"), "The Glass Key"),
            Book("t1", "t1", 1, 1, 80_000, listOf("T"), listOf("Mystery", "Thriller")), Book("t2", "t2", 1, 1, 80_000, listOf("T2"), listOf("Mystery")),
            Book("t3", "t3", 1, 1, 80_000, listOf("T3"), listOf("Thriller")), Book("t4", "t4", 1, 1, 80_000, listOf("S"), listOf("Mystery")))
        val h = history.copy(finished = history.finished + "seed", lastFinished = "seed")
        val because = HomeShelves.curate("r", LocalDate.of(2026, 4, 2), now, 250, books, h).single { it.id == "because" }
        assertEquals("Because you read The Glass Key", because.title)
        assertEquals("t1", because.books.first(), "the closest match first")
        assertEquals(setOf("t1", "t2", "t3"), because.books.toSet(), "not the same writer's book")
    }

    @Test fun aPinnedOrLeadingThemeHasRoomBeforeTheReadersOwnRows() {
        val many = library + (1..6).map { Book("p$it", "p$it", 1, 1, 80_000, listOf("P"), listOf("Poetry")) }
        val themes = listOf(theme("late", listOf("p1", "p2", "p3")), theme("pinned", listOf("p4", "p5", "p6"), pinned = true))
        val rows = HomeShelves.curate("reader-1", day, now, 250, many, history, themes)
        assertEquals(HomeShelves.MAX_ROWS, rows.size)
        assertTrue(rows.any { it.theme == "pinned" && it.lead }, "the pinned theme has room")
        // Then the reader's shelf, series and authors, an ordinary theme, and short reads only if room is left.
        assertEquals(listOf("series", "authors", "shelf", "season", "season"), rows.map { it.id })
        assertEquals(listOf("late", "pinned"), rows.mapNotNull { it.theme }, "themes in the edition's order")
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
