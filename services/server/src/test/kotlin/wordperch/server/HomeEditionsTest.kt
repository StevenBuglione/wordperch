package wordperch.server

import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import wordperch.server.install.Store
import wordperch.server.library.CatalogBook
import wordperch.server.library.CatalogPerson
import wordperch.server.library.HomeCalendar
import wordperch.server.library.HomeEditions
import wordperch.server.library.HomeModel
import wordperch.server.library.HomeSettings
import wordperch.server.library.ReaderFailure
import java.nio.file.Files
import java.time.Clock
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneOffset
import kotlin.test.*

/** The household Home edition (#99, phases 2 and 3) over a synthetic catalog and a scripted model. */
class HomeEditionsTest {
    private val root = Files.createTempDirectory("home-editions")
    private val store = Store(root.resolve("state"), root.resolve("assets"))
    private var now = Instant.parse("2026-10-25T12:00:00Z")
    private val clock = object : Clock() {
        override fun getZone() = ZoneOffset.UTC
        override fun withZone(zone: java.time.ZoneId) = this
        override fun instant() = now
    }

    private fun book(id: String, genres: List<String> = emptyList(), tags: List<String> = emptyList(), title: String = "Book $id", summary: String? = null) =
        CatalogBook(id, title, "series-$id", "c", null, 0, summary, genres, null, "en", null, 50_000, 200, true, "2026-01-01", null, 1, "lib",
            listOf(CatalogPerson("w-$id", "Writer $id")), tags = tags)

    private var library = buildList {
        for (i in 1..20) add(book("h$i", listOf("Horror")))
        for (i in 1..2) add(book("a$i", listOf("Autumn tales")))
        for (i in 1..4) add(book("n$i", listOf("Fantasy"), listOf("Snow")))
        for (i in 1..5) add(book("m$i", listOf("Horror", "Mystery")))
        add(book("x1", listOf("Fallout survival")))
    }

    /** What the model is asked, and what it answers next. */
    private val asked = mutableListOf<String>()
    private var answer: (String) -> String = { error("no model") }
    private val model = HomeModel { _, user, _, _ -> asked += user; answer(user) }
    private var withModel: HomeModel? = null
    private val editions = HomeEditions(store, clock, { library }, { withModel }, ZoneOffset.UTC)

    private fun day(text: String) = LocalDate.parse(text)

    @AfterTest fun close() {
        editions.close()
        root.toFile().deleteRecursively()
    }

    @Test fun holidaysRampUpLeadFromTheirPeakAndEnd() {
        fun ids(d: String) = HomeCalendar.active(day(d), emptyList()).associate { it.id to it.lead }
        assertEquals(false, ids("2026-10-02")["halloween"], "early October: showing, not leading")
        assertEquals(true, ids("2026-10-24")["halloween"], "a week out it leads")
        assertNull(ids("2026-11-01")["halloween"], "gone the day after")
        // Thanksgiving 2026 is November 26; the holiday row starts the next day.
        assertNull(ids("2026-11-26")["holiday"])
        assertEquals(false, ids("2026-11-27")["holiday"])
        assertEquals(true, ids("2026-12-15")["holiday"])
        // New Year crosses the year; winter covers a leap day; back to school never leads.
        assertEquals(true, ids("2027-01-03")["new-year"])
        assertTrue("winter" in ids("2028-02-29"))
        assertEquals(false, ids("2026-09-01")["school"])
        // An owner's date leads its whole window, before the calendar's themes.
        val club = HomeCalendar.OwnerDate("date-0000abcd", "Book club", day("2026-10-20"), day("2026-10-30"), listOf("mystery"))
        val active = HomeCalendar.active(day("2026-10-25"), listOf(club))
        assertEquals("date-0000abcd", active.first().id)
        assertTrue(active.first().lead)
        // Turned off, a theme is gone.
        assertNull(HomeCalendar.active(day("2026-10-25"), emptyList(), setOf("halloween")).firstOrNull { it.id == "halloween" })
    }

    @Test fun themesMatchWholeWordsOfTheLibrarysGenresAndTags() {
        val winter = HomeCalendar.themes.single { it.id == "winter" }
        val halloween = HomeCalendar.themes.single { it.id == "halloween" }
        val autumn = HomeCalendar.themes.single { it.id == "autumn" }
        assertTrue(HomeCalendar.matches(winter.words, winter.tag, listOf("Snow Stories")))
        assertTrue(HomeCalendar.matches(halloween.words, halloween.tag, listOf("Ghosts")))
        assertFalse(HomeCalendar.matches(autumn.words, autumn.tag, listOf("Fallout survival")))
        assertFalse(HomeCalendar.matches(halloween.words, halloween.tag, listOf("Ghostwriter memoir")))
        // The model's tag counts only for its own theme.
        assertTrue(HomeCalendar.matches(halloween.words, halloween.tag, emptyList(), listOf("spooky")))
        assertFalse(HomeCalendar.matches(halloween.words, halloween.tag, emptyList(), listOf("cozy")))
    }

    @Test fun theRulesEditionShowsThemesInSeasonWithEnoughBooks() {
        val edition = editions.forDay(day("2026-10-25"))
        assertEquals("rules", edition.source)
        val halloween = edition.rows.single { it.theme == "halloween" }
        assertTrue(halloween.lead)
        assertEquals("Halloween is on October 31", halloween.why)
        assertEquals("ember", halloween.accent)
        assertEquals(25, halloween.books.size, "every horror book, including the mysteries")
        assertNull(edition.rows.firstOrNull { it.theme == "autumn" }, "two autumn books aren't a row")
        // The same day gives the same edition, saved.
        assertEquals(edition, editions.forDay(day("2026-10-25")))
        assertEquals(edition, editions.stored(day("2026-10-25")))
    }

    @Test fun theOwnerTurnsThemesOffPinsOneAndAddsDates() {
        editions.saveSettings(HomeSettings(off = setOf("halloween"), pinned = "winter"))
        val edition = editions.rules(day("2026-10-25"))
        assertNull(edition.rows.firstOrNull { it.theme == "halloween" })
        // Winter is out of season in October, but pinned it shows first.
        val first = edition.rows.first()
        assertEquals("winter", first.theme)
        assertTrue(first.pinned)
        assertEquals(setOf("n1", "n2", "n3", "n4"), first.books.toSet())
        // A date of the owner's needs a title, a window up to two months and words.
        val club = editions.addDate("Mystery club", day("2026-10-24"), day("2026-10-26"), listOf("Mystery"))
        assertEquals(club.id, editions.rules(day("2026-10-25")).rows.first { !it.pinned }.theme)
        assertFailsWith<ReaderFailure> { editions.addDate("", day("2026-10-24"), day("2026-10-26"), listOf("x")) }
        assertFailsWith<ReaderFailure> { editions.addDate("Long", day("2026-10-24"), day("2027-01-26"), listOf("x")) }
        assertFailsWith<ReaderFailure> { editions.addDate("Backwards", day("2026-10-24"), day("2026-10-20"), listOf("x")) }
        assertFailsWith<ReaderFailure> { editions.addDate("No words", day("2026-10-24"), day("2026-10-26"), emptyList()) }
        editions.removeDate(club.id)
        assertTrue(editions.dates().isEmpty())
    }

    @Test fun aLongSeasonRotatesFeaturedBooks() {
        val first = editions.forDay(day("2026-10-25")).rows.single { it.theme == "halloween" }.books
        now = Instant.parse("2026-10-26T12:00:00Z")
        val second = editions.forDay(day("2026-10-26")).rows.single { it.theme == "halloween" }.books
        // Yesterday's first twelve go to the back; the rest come first.
        assertEquals(first.drop(12).toSet(), second.take(13).toSet())
        assertTrue(second.takeLast(12).toSet() == first.take(12).toSet())
    }

    private val good = { user: String ->
        assertTrue("halloween+mystery" in user, "a combined theme is offered")
        """{"rows":[{"id":"halloween+mystery","title":"Mysteries with a chill","why":"Whodunits for the week before Halloween"},
           {"id":"halloween","title":"Ghost stories after dark","why":"Halloween is a week away"}]}"""
    }

    @Test fun theModelWritesTitlesCombinesThemesAndOrdersRows() = runBlocking {
        withModel = model
        editions.saveSettings(HomeSettings(ai = true))
        answer = good
        val edition = assertNotNull(editions.withModel(day("2026-10-25")))
        assertEquals("model", edition.source)
        // A leading theme stays first whatever order the model chose.
        assertEquals(listOf("halloween", "halloween+mystery"), edition.rows.map { it.theme })
        assertEquals("Ghost stories after dark", edition.rows[0].title)
        assertEquals(setOf("m1", "m2", "m3", "m4", "m5"), edition.rows[1].books.toSet(), "horror books that are also mysteries")
        // Only themes, reasons and genres reach the model: no book's title, writer or description.
        assertTrue(asked.none { q -> library.any { it.title in q || it.writers.first().name in q } })
    }

    @Test fun aWrongAnswerFallsBackToTheRules() = runBlocking {
        withModel = model
        editions.saveSettings(HomeSettings(ai = true))
        val wrong = listOf(
            """{"rows":[{"id":"made-up","title":"Something new","why":"Because the model said so"}]}""",
            """{"rows":[{"id":"halloween","title":"One","why":"Halloween is a week away"},{"id":"halloween","title":"Two","why":"Halloween is a week away"}]}""",
            """{"rows":[{"id":"halloween","title":"Visit www.example.com","why":"Halloween is a week away"}]}""",
            """{"rows":[{"id":"halloween","title":"Starting with Book h1","why":"Halloween is a week away"}]}""",
            """{"rows":[{"id":"halloween","title":"Spooky 🎃 reads","why":"Halloween is a week away"}]}""",
            """{"rows":[{"id":"halloween","title":"${"x".repeat(41)}","why":"Halloween is a week away"}]}""",
            "not json",
        )
        for (reply in wrong) {
            answer = { reply }
            assertNull(editions.withModel(day("2026-10-25")), reply)
        }
        answer = { throw IllegalStateException("model offline") }
        assertNull(editions.withModel(day("2026-10-25")))
        // The nightly run then saves the rules' edition, so Home never waits.
        editions.run()
        assertEquals("rules", editions.stored(day("2026-10-25"))?.source)
    }

    @Test fun theModelIsAskedNothingWhileTheOwnerLeavesItOff() = runBlocking {
        withModel = model
        answer = good
        editions.run()
        assertTrue(asked.isEmpty())
        assertEquals("rules", editions.stored(day("2026-10-25"))?.source)
        assertEquals("rules", editions.stored(day("2026-10-26"))?.source)
        // On, the next run tags books and writes tomorrow's edition; today's holds all day.
        editions.saveSettings(editions.settings().copy(ai = true))
        answer = { q -> if ("\"books\":[{\"i\"" in q) """{"books":[]}""" else good(q) }
        editions.run()
        assertEquals("rules", editions.stored(day("2026-10-25"))?.source)
        assertEquals("model", editions.stored(day("2026-10-26"))?.source)
    }

    @Test fun theModelTagsNewBooksFromTheListAndOnlyOnce() = runBlocking {
        withModel = model
        editions.saveSettings(HomeSettings(ai = true))
        library = listOf(
            book("q1", title = "The Lantern House", summary = "A family spends a winter in a lighthouse with a ghost."),
            book("q2", title = "Quiet Field"), book("q3", title = "Harbor Lights"), book("q4", title = "The Long Night"),
        )
        answer = { """{"books":[{"i":0,"tags":["spooky","winter","made-up"]},{"i":1,"tags":["spooky"]},{"i":2,"tags":["spooky"]},{"i":3,"tags":[]}]}""" }
        assertEquals(4, editions.tagBooks())
        // Only metadata is sent, with the description cut short.
        assertTrue("A family spends a winter" in asked.single())
        // Tagged spooky, three books make an October row without any genre.
        assertEquals(setOf("q1", "q2", "q3"), editions.rules(day("2026-10-25")).rows.single { it.theme == "halloween" }.books.toSet())
        // Untouched books aren't asked about again; a changed one is.
        assertEquals(0, editions.tagBooks())
        library = library.map { if (it.id == "q4") it.copy(genres = listOf("Thriller")) else it }
        answer = { """{"books":[{"i":0,"tags":["cozy"]}]}""" }
        assertEquals(1, editions.tagBooks())
        assertTrue("Thriller" in asked.last() && "Lantern" !in asked.last())
    }

    @Test fun aFrozenEditionStaysUntilTheOwnerLetsItGo() {
        val today = editions.forDay(day("2026-10-25"))
        editions.saveSettings(HomeSettings(frozen = today.day))
        editions.forget()
        now = Instant.parse("2026-11-03T12:00:00Z")
        assertEquals(today, editions.forDay(day("2026-11-03")), "Halloween's edition stays while frozen")
        editions.saveSettings(HomeSettings())
        assertNull(editions.forDay(day("2026-11-03")).rows.firstOrNull { it.theme == "halloween" })
    }

    @Test fun theModelsRowsAreCheckedOneByOne() {
        val ids = setOf("halloween", "winter")
        assertNotNull(editions.parseRows("""{"rows":[{"id":"winter","title":"For snowy nights","why":"It's winter outside"}]}""", ids, emptySet()))
        assertNull(editions.parseRows("""{"rows":[{"id":"winter","title":"Read <b>this</b>","why":"It's winter outside"}]}""", ids, emptySet()))
        assertNull(editions.parseRows("""{"rows":[{"id":"winter","title":"For snowy nights","why":"short"}]}""", ids, emptySet()))
        assertNull(editions.parseRows("""{"rows":[{"id":"winter","title":"Like Dune, in snow","why":"It's winter outside"}]}""", ids, setOf("dune")))
        assertNull(editions.parseRows("""{"rows":[]}""", ids, emptySet()))
    }
}
