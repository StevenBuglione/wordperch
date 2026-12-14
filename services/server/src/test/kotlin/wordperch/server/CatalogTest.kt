package wordperch.server

import wordperch.plugins.kavita.*
import wordperch.plugin.api.library.AgeLimit

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.install.Store
import wordperch.server.library.BookQuery
import wordperch.server.library.Catalog
import wordperch.server.library.installSource
import java.net.InetSocketAddress
import java.net.URI
import java.time.Clock
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The catalog keeps Kavita's series as series and each of their books as a book, with what Kavita read from it. */
class CatalogTest {
    @get:Rule val folder = TemporaryFolder()

    private class FakeKavita {
        /** Series as Series/v2 lists them, and each series' detail, which a test changes between syncs. */
        val series = ConcurrentHashMap<Int, String>()
        val details = ConcurrentHashMap<Int, String>()
        val detailCalls = AtomicInteger()
        val listingStarted = java.util.concurrent.CountDownLatch(1)
        /** How long each listing waits, in turn, and how long every series detail waits: for racing syncs. */
        val listDelays = java.util.concurrent.ConcurrentLinkedQueue<Long>()
        @Volatile var detailDelay = 0L

        fun start(): Pair<HttpServer, URI> {
            val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
            server.createContext("/api/") { exchange ->
                exchange.requestBody.readBytes()
                val reply = when (exchange.requestURI.path) {
                    "/api/Series/v2" -> {
                        listingStarted.countDown()
                        listDelays.poll()?.let { Thread.sleep(it) }
                        exchange.responseHeaders.add("Pagination", """{"currentPage":1,"itemsPerPage":200,"totalItems":${series.size},"totalPages":1}""")
                        series.toSortedMap().values.joinToString(",", "[", "]")
                    }
                    "/api/Series/series-detail" -> {
                        detailCalls.incrementAndGet()
                        if (detailDelay > 0) Thread.sleep(detailDelay)
                        details[exchange.requestURI.query.substringAfter("seriesId=").toInt()]
                    }
                    else -> null
                }
                val bytes = reply?.encodeToByteArray() ?: ByteArray(0)
                exchange.responseHeaders.add("Content-Type", "application/json")
                exchange.sendResponseHeaders(if (reply == null) 404 else 200, if (bytes.isEmpty()) -1 else bytes.size.toLong())
                if (bytes.isNotEmpty()) exchange.responseBody.use { it.write(bytes) } else exchange.close()
            }
            // Requests are served side by side, as Kavita does, so two syncs can overlap.
            server.executor = java.util.concurrent.Executors.newCachedThreadPool()
            server.start()
            return server to URI("http://127.0.0.1:${server.address.port}/")
        }
    }

    private fun chapter(id: Int, title: String = "", pages: Int = 100, read: Int = 0, writer: Pair<Int, String>? = 1 to "Frank Herbert", age: Int = 0, year: Int = 1965) = """
        {"id":$id,"titleName":"$title","title":"$id","pages":$pages,"pagesRead":$read,"ageRating":$age,"releaseDate":"$year-06-01T00:00:00",
         "summary":"<p>Book $id &amp; more: the story of a desert planet and the family sent to rule it.</p>","genres":[{"title":"Science Fiction"}],"tags":[{"title":"Winter"},{"title":"#tbr"}],"language":"en","wordCount":${pages * 300},
         "writers":[${writer?.let { """{"id":${it.first},"name":"${it.second}"}""" } ?: ""}],"files":[{"extension":".epub"}]}
    """

    private fun listed(id: Int, name: String, library: Int = 1, changed: String = "2026-01-01T00:00:00", read: Int = 0) =
        """{"id":$id,"libraryId":$library,"name":"$name","sortName":"$name","created":"2026-0$id-01T00:00:00","lastChapterAdded":"$changed","lastFolderScanned":"$changed","pagesRead":$read}"""

    @Test
    fun titlesLoseTheSeriesTagTheirFilesAdd() {
        assertEquals("Grave Peril", Catalog.seriesSuffixFree("Grave Peril (The Dresden Files, Book 3)", "Dresden Files"))
        assertEquals("Still Life", Catalog.seriesSuffixFree("Still Life: A Chief Inspector Gamache Novel", "Chief Inspector Armand Gamache"))
        assertEquals("Skin Game", Catalog.seriesSuffixFree("Skin Game: A Novel of the Dresden Files", "Dresden Files"))
        assertEquals("Witches Abroad", Catalog.seriesSuffixFree("Witches Abroad (Witches #3)", "Discworld"))
        assertEquals("Dune: House Corrino", Catalog.seriesSuffixFree("Dune: House Corrino", "Dune"))
        assertEquals("Jack & Jill (A Novel)", Catalog.seriesSuffixFree("Jack & Jill (A Novel)", "Alex Cross"))
    }

    @Test
    fun doubleDashesReadAsColons() {
        assertEquals("Dune: The Heir of Caladan", bookTitle("Dune--The Heir of Caladan"))
        assertEquals("Dune: The Heir of Caladan", bookTitle("(2023) Dune -- The Heir of Caladan"))
    }

    @Test
    fun summariesLoseLinkDebris() {
        assertEquals("Dobby's predictions seem to be coming true.",
            Catalog.plainText("<p>Dobby&#39;s predictions seem to be coming true. [Source][1]</p> [1]: https://www.example.com/book/chamber"))
    }

    @Test
    fun summaryLabelsAndHashtagGenresAreDropped() {
        assertEquals("Fat Charlie Nancy is not having a good week.", Catalog.plainText("SUMMARY: Fat Charlie Nancy is not having a good week."))
        assertEquals(null, Catalog.genreName("#genre"))
        assertEquals(null, Catalog.genreName("Genre"))
        assertEquals("Science fiction", Catalog.genreName(" science fiction "))
    }

    @Test
    fun shutdownDrainsAnActiveRefreshBeforeTheDatabaseCloses() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val kavita = FakeKavita().apply { listDelays.add(500L) }
        val (server, base) = kavita.start()
        try {
            val source = store.transaction { db ->
                val src = installSource(db, 1, base.toString(), null)
                db.createStatement().use {
                    it.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
                }
                src
            }
            KavitaLibraryProvider(base).use { client ->
                val catalog = Catalog(store, client, source.id, Clock.systemUTC())
                catalog.use {
                    it.refresh("alice", "kv-key", setOf("1"), false)
                    assertTrue(kavita.listingStarted.await(4, java.util.concurrent.TimeUnit.SECONDS))
                }
                // Even an enqueued reader request after shutdown must not restart the worker.
                catalog.refresh("alice", "kv-key", setOf("1"), false, 0)
                runBlocking { catalog.awaitSync("alice") }
                store.transaction { db ->
                    db.createStatement().use { sql ->
                        sql.executeQuery("SELECT failure,finished_at FROM catalog_sync WHERE principal_id='alice'").use {
                            assertTrue(it.next())
                            assertNull(it.getString(1))
                            assertNull(it.getObject(2))
                        }
                    }
                }
            }
        } finally {
            server.stop(0)
            (server.executor as java.util.concurrent.ExecutorService).shutdownNow()
        }
    }

    @Test
    fun twoSyncsAtOnceLeaveTheCatalogWhole() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val kavita = FakeKavita()
        for (id in 1..6) {
            kavita.series[id] = listed(id, "Book $id")
            kavita.details[id] = """{"specials":[${chapter(id * 10)}]}"""
        }
        val (server, base) = kavita.start()
        val source = store.transaction { db ->
            val src = installSource(db, 1, base.toString(), null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
            }
            src
        }
        try {
            KavitaLibraryProvider(base).use { client ->
                Catalog(store, client, source.id, Clock.systemUTC()).use { catalog ->
                    // Two requests asking at the same moment, as the reader and the home page did.
                    catalog.refresh("alice", "kv-key", setOf("1"), false)
                    catalog.refresh("alice", "kv-key", setOf("1"), false)
                    runBlocking { catalog.awaitSync("alice") }
                    assertEquals(6, kavita.detailCalls.get(), "one sync read the series, not two")
                    // Then the race that emptied a real catalog: the older sync's listing arrives after the newer one
                    // wrote its own, and before the newer one, still reading books, removes what it didn't see.
                    kavita.series[7] = listed(7, "Book 7", changed = "2026-02-01T00:00:00")
                    kavita.details[7] = """{"specials":[${chapter(70)}]}"""
                    kavita.listDelays.add(400); kavita.listDelays.add(0)
                    kavita.detailDelay = 900
                    runBlocking(kotlinx.coroutines.Dispatchers.IO) {
                        kotlinx.coroutines.coroutineScope {
                            launch { catalog.sync("alice", "kv-key", setOf("1")) }
                            kotlinx.coroutines.delay(100)
                            launch { catalog.sync("alice", "kv-key", setOf("1")) }
                        }
                    }
                    val (all, total) = catalog.books(listOf("1"), null, BookQuery(sort = "title", counted = true))
                    assertEquals(7, total, "no sync removed what the other had just written")
                    assertEquals(7, all.size)
                }
            }
        } finally {
            server.stop(0)
        }
    }

    @Test
    fun seriesWithSeveralBooksBecomeSeriesAndEachBookKeepsItsOwnFacts() {
        val root = folder.root.toPath()
        val store = Store(root.resolve("state"), root.resolve("assets"))
        val kavita = FakeKavita()
        kavita.series[1] = listed(1, "(1965) Dune")
        kavita.series[2] = listed(2, "Ragtime")
        kavita.series[3] = listed(3, "Other Library Book", library = 2)
        kavita.details[1] = """{"volumes":[
            {"name":"Dune Messiah","minNumber":2,"chapters":[${chapter(5, read = 40, year = 1969)}]},
            {"name":"","minNumber":1,"chapters":[${chapter(4, "Dune", read = 100)}]},
            {"name":"","minNumber":3,"chapters":[${chapter(6, year = 1976)}]}]}"""
        kavita.details[2] = """{"specials":[${chapter(20, writer = 7 to "E. L. Doctorow", age = 10, year = 1975)}]}"""
        kavita.details[3] = """{"specials":[${chapter(30, writer = 8 to "9780571300723")}]}"""
        val (server, base) = kavita.start()
        val source = store.transaction { db ->
            val src = installSource(db, 1, base.toString(), null)
            db.createStatement().use { sql ->
                sql.execute("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice','${src.id}',1,'Alice',X'00',1)")
                // Dune was opened before the catalog: its ID stood for the whole series and read its first book.
                sql.addBook("old-dune", "${src.id}", 1)
            }
            src
        }
        try {
            KavitaLibraryProvider(base).use { client ->
                Catalog(store, client, source.id, Clock.systemUTC()).use { catalog ->
                    runBlocking { catalog.sync("alice", "kv-key", setOf("1", "2")) }
                    val mine = listOf("1")

                    val series = catalog.series(mine, null)
                    assertEquals(listOf("Dune"), series.map { it.name })
                    assertEquals(3, series.single().books)
                    assertEquals("Frank Herbert", series.single().author)
                    assertEquals(1965 to 1976, series.single().firstYear to series.single().lastYear)

                    val (dune, _) = catalog.books(mine, null, BookQuery(series = "1", sort = "series"))
                    assertEquals(listOf("Dune", "Dune Messiah", "Dune 3"), dune.map { it.title })
                    assertEquals(listOf(1.0, 2.0, 3.0), dune.map { it.number })
                    // The ID from before the catalog stays with the book it always opened.
                    assertEquals("old-dune", dune.first().id)
                    assertEquals("Book 4 & more: the story of a desert planet and the family sent to rule it.", dune.first().summary)
                    assertEquals(listOf("Science Fiction"), dune.first().genres)
                    // The library's tags come through for Home's seasonal rows (#99); a hashtag stub doesn't.
                    assertEquals(listOf("Winter"), dune.first().tags)
                    assertEquals(1969, dune[1].year)

                    val (all, total) = catalog.books(mine, null, BookQuery(sort = "title", counted = true))
                    assertEquals(4, total)
                    val ragtime = all.single { it.title == "Ragtime" }
                    assertNull(ragtime.seriesName, "a series' only book is a book, not a series")
                    assertEquals("E. L. Doctorow", ragtime.author)

                    // The other library is not this reader's; a name with no letters is not a writer.
                    assertEquals(1, catalog.books(listOf("2"), null, BookQuery(counted = true)).total)
                    assertTrue(catalog.authors(listOf("2"), null).isEmpty())

                    val authors = catalog.authors(mine, null)
                    assertEquals(listOf("E. L. Doctorow", "Frank Herbert"), authors.map { it.name })
                    assertEquals(3 to 1, authors.last().books to authors.last().series)

                    // Kavita's age limit hides Ragtime (rated 10) from a reader limited to 5, and unrated books when asked.
                    assertEquals(0, catalog.books(mine, AgeLimit(5, includeUnrated = false), BookQuery(counted = true)).total)
                    assertEquals(3, catalog.books(mine, AgeLimit(5, includeUnrated = true), BookQuery(counted = true)).total)

                    // News names only books the reader may see: the other library's book and an over-age book are left out.
                    val other = catalog.books(listOf("2"), null, BookQuery()).rows.single().id
                    val everything = all.map { it.id } + other
                    assertEquals(all.map { it.id }.toSet(), catalog.visibleBooks(mine, null, everything))
                    assertEquals(setOf(other), catalog.visibleBooks(listOf("2"), null, everything))
                    assertEquals(all.filter { it.title != "Ragtime" }.map { it.id }.toSet(),
                        catalog.visibleBooks(mine, AgeLimit(5, includeUnrated = true), everything))
                    assertTrue(catalog.visibleBooks(emptyList(), null, everything).isEmpty())

                    assertEquals(listOf("Dune"), catalog.books(mine, null, BookQuery(text = "dune", sort = "title")).rows.take(1).map { it.title })
                    assertEquals(listOf("Ragtime"), catalog.books(mine, null, BookQuery(text = "doctorow")).rows.map { it.title })

                    val progress = catalog.kavitaProgress("alice")
                    assertEquals(100 to 100, progress.getValue("old-dune").let { it.pagesRead to it.pages })
                    assertEquals(40, progress.getValue(dune[1].id).pagesRead)

                    // Ragtime gains a second book, and the third series leaves Kavita.
                    val calls = kavita.detailCalls.get()
                    kavita.series[2] = listed(2, "Ragtime", changed = "2026-02-01T00:00:00")
                    kavita.details[2] = """{"volumes":[
                        {"name":"","minNumber":1,"chapters":[${chapter(20, "Ragtime", writer = 7 to "E. L. Doctorow")}]},
                        {"name":"","minNumber":2,"chapters":[${chapter(21, "Billy Bathgate", writer = 7 to "E. L. Doctorow")}]}]}"""
                    kavita.series.remove(3)
                    runBlocking { catalog.sync("alice", "kv-key", setOf("1", "2")) }
                    assertEquals(1, kavita.detailCalls.get() - calls, "only the series that changed is read again")

                    val (rag, _) = catalog.books(mine, null, BookQuery(series = "2", sort = "series"))
                    assertEquals(listOf("Ragtime", "Billy Bathgate"), rag.map { it.title })
                    assertEquals(ragtime.id, rag.first().id, "the book keeps its ID when its series gains another")
                    assertNotEquals(ragtime.id, rag.last().id)
                    assertEquals(listOf("Dune", "Ragtime"), catalog.series(mine, null).map { it.name })
                    assertEquals(0, catalog.books(listOf("2"), null, BookQuery(counted = true)).total)
                    assertEquals(null, catalog.syncState("alice")?.failure)
                    assertTrue(catalog.ready("alice"))
                }
            }
        } finally {
            server.stop(0)
        }
    }
}
