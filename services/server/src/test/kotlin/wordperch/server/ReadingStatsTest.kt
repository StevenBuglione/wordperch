package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.reader.FinishChange
import wordperch.reader.GoalsChange
import wordperch.reader.ReadingStats
import wordperch.reader.finishAtNoon
import wordperch.server.http.displayCookie
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.library.*
import wordperch.server.reading.*
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * Reading statistics, goals and history (#140), from synthetic reading only: time comes from confirmed-reading batches
 * the server accepted, days follow the reader's zone, and nobody but the reader (and their TV, read-only) sees them.
 */
class ReadingStatsTest {
    @get:Rule val folder = TemporaryFolder()

    private val json = Json { ignoreUnknownKeys = true }
    private val section = List(600) { "lantern" }.joinToString(" ")
    private fun day(text: String) = LocalDate.parse(text).toEpochDay()
    /** Epoch milliseconds at [hour]:[minute] UTC on [date]. */
    private fun at(date: String, hour: Int, minute: Int = 0) =
        LocalDate.parse(date).atTime(hour, minute).toInstant(ZoneOffset.UTC).toEpochMilli()

    private fun store(): Store {
        val root = folder.newFolder().toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        store.transaction { db ->
            val source = installSource(db, 1, "https://fixture.test", null)
            db.createStatement().use {
                for ((n, who) in listOf("ada", "bea").withIndex())
                    it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('$who','${source.id}',${n + 1},'$who',X'00',1)")
                for (book in listOf("book", "other")) it.addBook(book, "${source.id}", if (book == "book") 1 else 2)
                it.execute("INSERT INTO reading_edition VALUES('edition','book','hash','text-v1')")
                it.execute("INSERT INTO reading_edition VALUES('edition2','other','hash2','text-v1')")
            }
            for (edition in listOf("edition", "edition2")) db.prepareStatement("INSERT INTO reading_resource VALUES(?,'c1.xhtml',?,'h')").use {
                it.setString(1, edition); it.setString(2, section); it.executeUpdate()
            }
        }
        return store
    }

    private fun Store.rows(principal: String) = dataSource.connection.use { db ->
        db.prepareStatement("SELECT book_id, hour, millis, words FROM reader_reading_time WHERE principal_id=? ORDER BY book_id, hour").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(listOf(r.getString(1), r.getLong(2), r.getLong(3), r.getLong(4))) } }
        }
    }

    @Test
    fun readingTimeComesFromAcceptedBatchesAndAPauseIsNotCounted() {
        val store = store()
        val session = "phone".encodeToByteArray()
        store.transaction { db -> db.prepareStatement("INSERT INTO reader_session VALUES(?,'ada',4000000000)").use { it.setBytes(1, session); it.executeUpdate() } }
        val writer = EvidenceWriter("boot")
        var clock = at("2026-12-14", 20)
        store.transaction { db ->
            val lease = writer.start(db, "ada", session, "edition", ReadingWriterInput("c1.xhtml", 0, 0), clock)
            // Two batches of 100 words, 25 seconds each: about 240 words a minute.
            for ((n, end) in listOf(800, 1600).withIndex()) {
                clock += 25_000
                writer.acknowledge(db, "ada", session, "edition", ReadingBatch(lease.epoch, n + 1, end, "op-$n"), clock)
            }
            // A batch the server refuses as too early adds nothing.
            assertFailsWith<ReaderFailure> { writer.acknowledge(db, "ada", session, "edition", ReadingBatch(lease.epoch, 3, 4_000, "op-x"), clock + 10) }
        }
        val hour = at("2026-12-14", 20) / 3_600_000
        assertEquals(listOf(listOf<Any>("book", hour, 50_000L, 200L)), store.rows("ada"))

        // A batch after a long pause counts at most the slowest reading pace for its words, never the whole pause.
        store.transaction { db -> ReadingStatsStore.record(db, "ada", "edition", section, 1600, 2400, 20 * 60_000L, clock + 20 * 60_000L) }
        val after = store.rows("ada").single()
        assertEquals(50_000L + 100 * ReadingStatsStore.SLOWEST_MILLIS_PER_WORD, after[2])
        // And never more than three minutes, however long the batch.
        store.transaction { db -> ReadingStatsStore.record(db, "ada", "edition", section, 0, section.length, 60 * 60_000L, at("2026-12-14", 22)) }
        assertEquals(ReadingStatsStore.MAX_BATCH_MILLIS, store.rows("ada").last()[2])
        assertEquals(emptyList(), store.rows("bea"), "another reader's time is their own")
    }

    @Test
    fun statsFollowTheReadersDaysWithPeriodsStreakSpeedAndHistory() {
        val store = store()
        val now = at("2026-12-14", 21) // a Monday
        store.transaction { db ->
            fun read(book: String, date: String, hour: Int, minutes: Int, words: Int) = db.prepareStatement(
                "INSERT INTO reader_reading_time VALUES('ada',?,?,?,?)").use {
                it.setString(1, book); it.setLong(2, at(date, hour) / 3_600_000); it.setLong(3, minutes * 60_000L); it.setLong(4, words.toLong()); it.executeUpdate()
            }
            // Thursday to Sunday, skipping Saturday (forgiven), then today; and a long run back in October.
            read("book", "2026-12-10", 20, 30, 7_500)
            read("book", "2026-12-11", 20, 20, 5_000)
            read("book", "2026-12-13", 9, 15, 3_750)
            read("other", "2026-12-14", 20, 40, 10_000)
            for (d in 1..12) read("other", "2026-10-%02d".format(d), 20, 10, 2_500)
            // 23:30 UTC on December 7 is already December 8 in Paris.
            read("book", "2026-12-07", 23, 10, 2_500)
            db.createStatement().use {
                it.execute("INSERT INTO reader_finish_event VALUES('ada','other',${at("2026-10-12", 21) / 1000},'mark')")
                it.execute("INSERT INTO reader_finish_event VALUES('ada','other',${at("2026-12-14", 20) / 1000},'mark')")
                it.execute("INSERT INTO reader_finish_event VALUES('ada','book',${at("2025-06-01", 12) / 1000},'reader')")
                it.execute("INSERT INTO reader_book_rating VALUES('ada','other','loved',1)")
                // A completed chapter counts as reading on its day; one backfilled from coverage doesn't.
                it.execute("INSERT INTO reader_chapter_completion VALUES('ada','edition','c1.xhtml',${at("2026-12-12", 10) / 1000},'page')")
                it.execute("INSERT INTO reader_chapter_completion VALUES('ada','edition2','c1.xhtml',${at("2026-11-20", 10) / 1000},'coverage')")
            }
        }
        val stats = store.dataSource.connection.use { db -> ReadingStatsStore.stats(db, "ada", ZoneOffset.UTC, now) { it.uppercase() } }
        assertEquals(day("2026-12-14"), stats.today)
        assertEquals(40, stats.week.minutes, "the week starts on Monday")
        assertEquals(10_000L / 300, stats.week.pages)
        assertEquals(1, stats.week.booksFinished)
        assertEquals(30 + 20 + 15 + 40 + 10, stats.month.minutes)
        assertEquals(6, stats.month.activeDays, "Dec 7, 10, 11, 12 (a chapter), 13 and 14")
        assertEquals(2, stats.year.booksFinished, "the 2025 finish is last year's")
        // Dec 10 to 14 with nothing missing (the chapter fills Saturday); Dec 7 is two days short of joining.
        assertEquals(5, stats.streak.days)
        assertEquals(12, stats.streak.longest)
        assertTrue(stats.streak.readToday)
        assertEquals(40, stats.minutesToday)
        // 30 days: Dec 7 to 14, 115 minutes and 28,750 words.
        assertEquals(28_750 * 60_000L / (115 * 60_000L), stats.wordsPerMinute!!.toLong())
        assertEquals(day("2026-10-01"), stats.days.first().day)
        assertEquals(at("2026-10-01", 20) / 1000, stats.countingSince)

        val other = stats.books.first()
        assertEquals("other" to "OTHER", other.bookId to other.title, "most recently read first")
        assertEquals(2, other.finishes.size, "a reread is a second finish")
        assertEquals(listOf(day("2026-10-12"), day("2026-12-14")), other.finishDays)
        assertEquals(day("2026-10-01"), other.startedDay)
        assertEquals(40 + 120, other.minutes)
        assertEquals("loved", other.rating)
        val book = stats.books.single { it.bookId == "book" }
        assertEquals(day("2026-12-07"), book.startedDay)
        assertEquals(listOf(day("2025-06-01")), book.finishDays)

        // In Paris the late reading on December 7 falls on the 8th.
        val paris = store.dataSource.connection.use { db -> ReadingStatsStore.stats(db, "ada", ZoneId.of("Europe/Paris"), now) { it } }
        assertTrue(paris.days.any { it.day == day("2026-12-08") } && paris.days.none { it.day == day("2026-12-07") })
        assertEquals("UTC", ReadingStatsStore.zone("Not/AZone").id.let { if (it == "Z") "UTC" else it })
        // Bea has read nothing: everything is empty, and nothing of Ada's shows.
        val bea = store.dataSource.connection.use { db -> ReadingStatsStore.stats(db, "bea", ZoneOffset.UTC, now) { it } }
        assertEquals(0, bea.year.minutes)
        assertNull(bea.countingSince)
        assertEquals(emptyList(), bea.books)
        assertNull(bea.wordsPerMinute)
    }

    @Test
    fun goalsChangeOnlyFromTheRevisionSeenAndFinishesCanBeMovedRemovedAndAdded() {
        val store = store()
        val now = at("2026-12-14", 12) / 1000
        store.transaction { db ->
            val set = ReadingStatsStore.setGoals(db, "ada", GoalsChange(24, 30, 0), now)
            assertEquals(Triple(24, 30, 1L), Triple(set.booksPerYear, set.minutesPerDay, set.revision))
            assertEquals("reading_goals_changed", assertFailsWith<ReaderFailure> { ReadingStatsStore.setGoals(db, "ada", GoalsChange(12, null, 0), now) }.reason)
            assertEquals("invalid_goals", assertFailsWith<ReaderFailure> { ReadingStatsStore.setGoals(db, "ada", GoalsChange(0, null, 1), now) }.reason)
            val cleared = ReadingStatsStore.setGoals(db, "ada", GoalsChange(null, null, 1), now)
            assertEquals(Triple(null, null, 2L), Triple(cleared.booksPerYear, cleared.minutesPerDay, cleared.revision))

            val first = finishAtNoon(day("2026-03-01"))
            assertEquals(listOf(first), ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", to = first), now))
            // A reread, a date moved, the same date twice refused, a finish in the future refused.
            val reread = finishAtNoon(day("2026-11-02"))
            assertEquals(listOf(first, reread), ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", to = reread), now))
            val moved = finishAtNoon(day("2026-02-20"))
            assertEquals(listOf(moved, reread), ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", first, moved), now))
            assertEquals("finish_exists", assertFailsWith<ReaderFailure> { ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", to = reread), now) }.reason)
            assertEquals("invalid_finish", assertFailsWith<ReaderFailure> { ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", to = now + 3 * 86_400), now) }.reason)
            assertEquals("invalid_finish", assertFailsWith<ReaderFailure> { ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", at = 1), now) }.reason)
            // Today, entered as noon, is taken as now when noon hasn't come yet.
            val today = ReadingStatsStore.changeFinish(db, "ada", FinishChange("other", to = finishAtNoon(day("2026-12-14"))), now - 3_600)
            assertEquals(listOf(now - 3_600), today)
            assertEquals(listOf(moved), ReadingStatsStore.changeFinish(db, "ada", FinishChange("book", reread, null), now))
            // Bea's history is hers: Ada's finishes aren't there to move.
            assertEquals("invalid_finish", assertFailsWith<ReaderFailure> { ReadingStatsStore.changeFinish(db, "bea", FinishChange("book", moved, null), now) }.reason)
            // Correcting history leaves the book's current marks alone.
            assertEquals(0, db.createStatement().use { it.executeQuery("SELECT COUNT(*) FROM reader_book_mark").use { r -> r.next(); r.getInt(1) } })
        }
    }

    @Test
    fun statsGoOutInTheExportComeBackOnceAndLeaveWithTheBookOrProfile() {
        val store = store()
        store.transaction { db ->
            db.createStatement().use {
                it.execute("INSERT INTO reader_reading_time VALUES('ada','book',490000,1200000,4800)")
                it.execute("INSERT INTO reader_reading_time VALUES('ada','other',490001,600000,2400)")
                it.execute("INSERT INTO reader_finish_event VALUES('ada','book',1760000000,'reader')")
            }
            ReadingStatsStore.setGoals(db, "ada", GoalsChange(12, 20, 0), 1_765_000_000)
        }
        val archive = store.dataSource.connection.use { db -> ReaderArchiveStore.archive(db, "ada", 1_766_000_000) }
        assertEquals(listOf(490000L, 490001L), archive.readingTime.map { it.hour })
        assertEquals(listOf(1760000000L), archive.finishes.map { it.at })
        assertEquals(ArchiveGoals(12, 20), archive.goals)
        val text = ReaderArchiveStore.json.encodeToString(ReaderArchive.serializer(), archive)
        // Archives from before statistics still read, with none.
        val old = ReaderArchiveStore.parse("""{"format":"wordperch-reader-archive","version":1}""")
        assertEquals(Triple(emptyList<ArchiveReadingTime>(), emptyList<ArchiveFinish>(), null), Triple(old.readingTime, old.finishes, old.goals))

        store.transaction { db ->
            // Bea can open only "book" here: its time and finish come back, "other" is named as missing.
            val report = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), emptyMap(), 1_766_000_000)
            assertEquals(Triple(1, 1, 1), Triple(report.readingTime, report.finishes, report.goals))
            assertTrue(report.missingBooks.isNotEmpty())
            val again = ReaderArchiveStore.restore(db, "bea", ReaderArchiveStore.parse(text), setOf("book"), emptyMap(), 1_766_000_000)
            assertEquals(Triple(0, 0, 0), Triple(again.readingTime, again.finishes, again.goals))
            assertTrue(again.alreadyHere >= 3)
            assertEquals(12, ReadingStatsStore.goals(db, "bea").booksPerYear)
        }
        // A one-book export has that book's time and finishes, and no goals.
        val one = store.dataSource.connection.use { db ->
            ReaderAccountStore.export(db, "ada", "Ada", 1_766_000_000, ExportOptions(format = "json", book = "book")).bytes.decodeToString()
        }
        val single = ReaderArchiveStore.parse(one)
        assertEquals(listOf("book"), single.readingTime.map { it.bookId })
        assertNull(single.goals)

        store.transaction { db -> ReaderAccountStore.forgetBook(db, "ada", "book") }
        assertEquals(listOf("other"), store.rows("ada").map { it[0] }, "forgetting a book forgets its time")
        store.transaction { db -> ReaderAccountStore.deleteProfile(db, "ada") }
        assertEquals(emptyList(), store.rows("ada"))
        store.dataSource.connection.use { db -> assertEquals(0L, ReadingStatsStore.goals(db, "ada").revision) }
    }

    @Test
    fun onlyTheReaderAndTheirTvSeeTheirStatsAndOnlyTheReaderChangesThem() = testApplication {
        val root = folder.newFolder().toPath()
        val origin = "http://127.0.0.1:12121"
        IntelligenceFixture(root).use { f ->
            val setup = LibrarySetup(f.store, root.resolve("fixture.tink"), root.resolve("assets"), true, false, 100, null).also { it.load() }
            application { wordperch(f.store, WebConfig(setOf(origin), "", root), setup) }
            f.store.transaction { db -> db.createStatement().use { it.execute("INSERT INTO reader_reading_time VALUES('one','book',${System.currentTimeMillis() / 3_600_000},1800000,7200)") } }
            suspend fun stats(cookie: String, display: Boolean = false) =
                client.get("/api/v2/${if (display) "display/" else ""}me/stats?zone=Europe/Paris") { header(HttpHeaders.Cookie, cookie) }
            val mine = stats("$readerCookie=${f.reader}")
            assertEquals(HttpStatusCode.OK, mine.status)
            assertEquals("no-store", mine.headers[HttpHeaders.CacheControl])
            val body = json.decodeFromString<ReadingStats>(mine.bodyAsText())
            assertEquals("Europe/Paris", body.zone)
            assertEquals(30, body.minutesToday)
            // Their TV reads the same; the other reader sees only their own.
            assertEquals(30, json.decodeFromString<ReadingStats>(stats("$displayCookie=${f.tv}", display = true).bodyAsText()).minutesToday)
            assertEquals(0, json.decodeFromString<ReadingStats>(stats("$readerCookie=${f.other}").bodyAsText()).year.minutes)
            assertEquals(HttpStatusCode.Unauthorized, stats("").status)

            suspend fun goals(path: String, cookie: String, from: String = origin) = client.put(path) {
                header(HttpHeaders.Cookie, cookie); header(HttpHeaders.Origin, from)
                contentType(ContentType.Application.Json); setBody("""{"booksPerYear":12,"minutesPerDay":20,"revision":0}""")
            }
            assertEquals(HttpStatusCode.Forbidden, goals("/api/v2/me/stats/goals", "$readerCookie=${f.reader}", "https://elsewhere.test").status)
            // A TV has no way to change goals or dates.
            assertTrue(goals("/api/v2/display/me/stats/goals", "$displayCookie=${f.tv}").status.value in setOf(404, 405))
            assertEquals(HttpStatusCode.OK, goals("/api/v2/me/stats/goals", "$readerCookie=${f.reader}").status)
            assertEquals(HttpStatusCode.Conflict, goals("/api/v2/me/stats/goals", "$readerCookie=${f.reader}").status, "the revision moved on")
            val added = client.post("/api/v2/me/stats/finishes") {
                header(HttpHeaders.Cookie, "$readerCookie=${f.reader}"); header(HttpHeaders.Origin, origin)
                contentType(ContentType.Application.Json); setBody("""{"bookId":"book","to":${finishAtNoon(day("2026-01-05"))}}""")
            }
            assertEquals(HttpStatusCode.OK, added.status, added.bodyAsText())
            assertTrue("finishes" in added.bodyAsText())
            assertEquals(0, json.decodeFromString<ReadingStats>(stats("$readerCookie=${f.other}").bodyAsText()).books.size)
        }
    }
}
