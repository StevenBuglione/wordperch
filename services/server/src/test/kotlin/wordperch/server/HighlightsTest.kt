package wordperch.server

import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.library.HighlightExportRequest
import wordperch.server.library.HighlightFilter
import wordperch.server.library.HighlightStore
import wordperch.server.library.ReaderFailure
import java.sql.Connection
import java.sql.DriverManager
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The Highlights view's server side (#143): the reader's own highlights, searched, filtered, paged and exported. */
class HighlightsTest {
    @get:Rule val directory = TemporaryFolder()

    private fun db(): Connection = DriverManager.getConnection("jdbc:sqlite:" + directory.root.resolve("h.sqlite3")).also { db ->
        db.createStatement().use {
            it.executeUpdate("""CREATE TABLE reader_note (id TEXT PRIMARY KEY, principal_id TEXT NOT NULL, book_id TEXT NOT NULL,
                edition_id TEXT NOT NULL, href TEXT NOT NULL, start_offset INTEGER NOT NULL, end_offset INTEGER NOT NULL, quote TEXT NOT NULL,
                body TEXT NOT NULL DEFAULT '', chapter INTEGER, created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL, placement TEXT,
                revision INTEGER NOT NULL DEFAULT 1)""")
            it.executeUpdate("CREATE TABLE catalog_book (book_id TEXT NOT NULL UNIQUE, title TEXT NOT NULL)")
            it.executeUpdate("INSERT INTO catalog_book VALUES ('b1', 'The Lighthouse Keeper'), ('b2', 'Orchard Year')")
        }
    }

    private fun Connection.note(id: String, principal: String, book: String, quote: String, body: String, chapter: Int?, at: Long, placement: String? = null) =
        prepareStatement("INSERT INTO reader_note VALUES (?,?,?,'e',?,?,?,?,?,?,?,?,?,1)").use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, book); it.setString(4, "text/ch$chapter.xhtml")
            it.setInt(5, 10); it.setInt(6, 20); it.setString(7, quote); it.setString(8, body)
            if (chapter == null) it.setNull(9, java.sql.Types.INTEGER) else it.setInt(9, chapter)
            it.setLong(10, at); it.setLong(11, at + 5); it.setString(12, placement); it.executeUpdate()
        }

    private fun Connection.seed() = apply {
        note("h1", "ada", "b1", "The lamp turned every night.", "", 1, 1_000)
        note("h2", "ada", "b1", "Storms came in winter.", "Like the storm in chapter one. #weather #sea", 2, 2_000)
        note("h3", "ada", "b2", "The orchard woke in spring.", "#Weather is a theme here", 1, 3_000)
        note("h4", "ada", "b2", "Apples, \"twelve\" baskets", "=SUM(A1) counted, twice", null, 4_000, placement = "review")
        // Another reader's highlight is never theirs to see.
        note("x1", "bob", "b1", "The lamp was Bob's.", "#weather", 1, 5_000)
    }

    @Test fun onlyTheReadersOwnHighlightsAreListedNewestFirstWithFacets() = db().use { db ->
        db.seed()
        val page = HighlightStore.page(db, "ada", HighlightFilter(), null)
        assertEquals(listOf("h4", "h3", "h2", "h1"), page.highlights.map { it.id })
        assertEquals(4, page.total)
        assertNull(page.next)
        assertEquals(listOf("Orchard Year" to 2, "The Lighthouse Keeper" to 2), page.books.map { it.title to it.count })
        assertEquals(listOf("weather", "sea"), page.tags)
        // The passage is where the reader left it; a note waiting for its passage has none.
        assertEquals("text/ch1.xhtml#10", page.highlights.last().href)
        assertNull(page.highlights.first().href)
    }

    @Test fun searchMatchesPassageNoteTitleAndChapterAndTagsExactly() = db().use { db ->
        db.seed()
        fun ids(filter: HighlightFilter) = HighlightStore.page(db, "ada", filter.checked(), null).highlights.map { it.id }
        assertEquals(listOf("h2"), ids(HighlightFilter(q = "STORM")))
        assertEquals(listOf("h3"), ids(HighlightFilter(q = "orchard spring")))
        assertEquals(listOf("h2", "h1"), ids(HighlightFilter(q = "lighthouse")))
        assertEquals(listOf("h3", "h2"), ids(HighlightFilter(q = "#weather")))
        assertEquals(listOf("h3", "h2"), ids(HighlightFilter(tag = "#Weather")))
        assertEquals(listOf("h2"), ids(HighlightFilter(q = "#weather chapter 2")))
        // A tag is the whole tag: #sea doesn't match #seashore, and a word in a note isn't a tag.
        assertEquals(emptyList(), ids(HighlightFilter(tag = "storm")))
        assertEquals(listOf("h4", "h3"), ids(HighlightFilter(book = "b2")))
        assertEquals(listOf("h3", "h2"), ids(HighlightFilter(from = 2_000, to = 4_000)))
        // The facets still offer every book and tag the reader has.
        assertEquals(2, HighlightStore.page(db, "ada", HighlightFilter(q = "storm"), null).books.size)
    }

    @Test fun pagesFollowEachOtherWithoutGapsOrRepeats() = db().use { db ->
        for (i in 1..7) db.note("n$i", "ada", "b1", "Line $i", "", 1, 100L * (i % 3))
        val seen = ArrayList<String>()
        var cursor: String? = null
        do {
            val page = HighlightStore.page(db, "ada", HighlightFilter(), cursor, limit = 3)
            assertEquals(7, page.total)
            assertTrue(page.highlights.size <= 3)
            seen += page.highlights.map { it.id }
            cursor = page.next
        } while (cursor != null)
        assertEquals(7, seen.size)
        assertEquals(seen.distinct(), seen)
        assertEquals("invalid_highlight_query", assertFailsWith<ReaderFailure> { HighlightStore.page(db, "ada", HighlightFilter(), "not-a-cursor") }.message)
    }

    @Test fun badFiltersAreRefused() {
        for (bad in listOf(HighlightFilter(q = "x".repeat(201)), HighlightFilter(book = ""), HighlightFilter(tag = "#"),
            HighlightFilter(from = 10, to = 10), HighlightFilter(from = -1)))
            assertEquals("invalid_highlight_query", assertFailsWith<ReaderFailure> { bad.checked() }.message)
        assertEquals("invalid_export", assertFailsWith<ReaderFailure> { HighlightExportRequest("pdf").checked() }.message)
    }

    @Test fun markdownGroupsByBookAndCsvIsSafeForSpreadsheets() = db().use { db ->
        db.seed()
        val rows = HighlightStore.matching(db, "ada", HighlightFilter())
        val md = HighlightStore.markdown(rows, HighlightFilter(), 86_400)
        assertTrue(md.startsWith("# Highlights\n\n4 highlights. Exported from WordPerch on 1970-01-02.\n"), md)
        assertTrue("## Orchard Year" in md && "## The Lighthouse Keeper" in md, md)
        assertTrue("> Storms came in winter.\n\nLike the storm in chapter one. #weather #sea\n\n— Chapter 2 · 1970-01-01\n" in md, md)
        assertTrue("Bob" !in md)
        val filtered = HighlightStore.markdown(HighlightStore.matching(db, "ada", HighlightFilter(tag = "sea")), HighlightFilter(tag = "sea"), 0)
        assertTrue(filtered.contains("1 highlight, tagged #sea."), filtered)

        val csv = HighlightStore.csv(rows).split("\r\n")
        assertEquals("Book,Chapter,Highlight,Note,Tags,Created,Updated", csv[0])
        assertEquals("Orchard Year,,\"Apples, \"\"twelve\"\" baskets\",\"'=SUM(A1) counted, twice\",,1970-01-01T01:06:40Z,1970-01-01T01:06:45Z", csv[1])
        assertEquals("The Lighthouse Keeper,2,Storms came in winter.,Like the storm in chapter one. #weather #sea,#weather #sea,1970-01-01T00:33:20Z,1970-01-01T00:33:25Z", csv[3])
        assertEquals(6, csv.size)
    }
}
