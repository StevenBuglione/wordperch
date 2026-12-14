package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.client.statement.readRawBytes
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import java.io.ByteArrayOutputStream
import java.net.InetSocketAddress
import java.net.URLDecoder
import java.nio.file.Files
import java.nio.file.Path
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import kotlin.io.path.isDirectory
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.admin.ServerSettings
import wordperch.server.admin.ServerSettingsChange
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.auth.ReaderPermissions
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.ops.backupDatabase
import wordperch.server.ops.verifyDatabaseBackup

/**
 * A stand-in Kavita with synthetic books that can be taken down and brought back (#93). Alice (key 1) sees the
 * Stories library and is partway through The River Gate in Kavita's own reader; Bob (key 2) sees only the Archive.
 * Every book, title and name here is made up.
 */
internal class OfflineKavita(
    /** More series, after the ones below (#136). */
    extra: List<Series> = emptyList(),
    /** Each series' expected book count, as Kavita's series metadata gives it from ComicInfo's Count (#136). */
    val totals: MutableMap<Int, Int> = java.util.concurrent.ConcurrentHashMap(),
) : AutoCloseable {
    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val origin = "http://127.0.0.1:${http.address.port}"
    /** Every request fails as an unreachable library would. */
    @Volatile var down = false
    /** Series Kavita no longer shows anyone. */
    val hidden: MutableSet<Int> = java.util.concurrent.ConcurrentHashMap.newKeySet()
    val downloads = java.util.concurrent.atomic.AtomicInteger()
    /** An age limit on a key's account, which leaves out unrated books too (#100). */
    val ageLimits = java.util.concurrent.ConcurrentHashMap<String, Int>()
    /** Real-looking keys standing for the short ones above, for routes that check a key's format (#76). */
    val aliases = java.util.concurrent.ConcurrentHashMap<String, String>()
    /** Keys Kavita refuses, as it does a wrong Auth Key. */
    val rejected: MutableSet<String> = java.util.concurrent.ConcurrentHashMap.newKeySet()
    /** Accounts that are Kavita administrators; key "3" sees no library at all. */
    val admins: MutableSet<String> = java.util.concurrent.ConcurrentHashMap.newKeySet()

    /** A book; [exact] is a number such as 2.5 that [number] can't hold. */
    class Book(val chapter: Int, val title: String, val number: Int?, val exact: Double? = null) {
        val printed: String get() = exact?.toString() ?: number?.toString() ?: "0"
    }
    class Series(val id: Int, val library: Int, val name: String, val books: List<Book>, val genre: String? = null)

    val series = listOf(
        Series(1, 1, "The Lantern Road", listOf(Book(11, "The Lantern Road", 1), Book(12, "The River Gate", 2), Book(13, "The Last Ferry", 3)), "Mystery"),
        Series(2, 1, "Mara's Key", listOf(Book(21, "Mara's Key", null)), "Fantasy"),
        Series(4, 2, "Archive Notes", listOf(Book(41, "Archive Notes", null))),
    ) + extra
    /** Series metadata fails, as from a Kavita that's struggling, while everything else answers. */
    @Volatile var metadataFails = false
    /** How many times a series' metadata was asked for. */
    val metadataReads = java.util.concurrent.atomic.AtomicInteger()

    private fun epub(title: String): ByteArray = ByteArrayOutputStream().also { bytes ->
        ZipOutputStream(bytes).use { zip ->
            // A fixed time, so the same book is the same bytes every time it's served.
            fun entry(name: String, content: String) { zip.putNextEntry(ZipEntry(name).apply { time = 0L }); zip.write(content.encodeToByteArray()); zip.closeEntry() }
            entry("mimetype", "application/epub+zip")
            entry("META-INF/container.xml", """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>""")
            entry("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>$title</dc:title></metadata>
                <manifest><item id="a" href="a.xhtml" media-type="application/xhtml+xml"/><item id="p" href="lantern.png" media-type="image/png"/></manifest>
                <spine><itemref idref="a"/></spine></package>""")
            entry("a.xhtml", "<html><body><h1>$title</h1><p>$title begins with a lantern lit by the river, and a ferry that waits.</p><img src=\"lantern.png\" alt=\"A lantern\"/></body></html>")
            // Stand-in bytes: the server serves a listed picture as it is.
            entry("lantern.png", "synthetic picture of a lantern")
        }
    }.toByteArray()

    private fun chapterJson(book: Book, key: String, genre: String? = series.first { book in it.books }.genre) = """{"id":${book.chapter},"titleName":"${book.title}","title":"${book.chapter}","pages":100,
        "pagesRead":${if (key == "1" && book.chapter == 12) 40 else 0},"ageRating":0,"releaseDate":"2001-06-01T00:00:00",
        "summary":"A synthetic book.","genres":[${genre?.let { "{\"title\":\"$it\"}" } ?: ""}],"language":"en","wordCount":30000,
        "writers":[{"id":1,"name":"Ada Marlow"}],"files":[{"extension":".epub"}],"minNumber":${book.printed}}"""

    init {
        http.createContext("/") { exchange ->
            exchange.requestBody.readBytes()
            if (down) return@createContext reply(exchange, 503, "text/plain", "down".encodeToByteArray())
            val raw = exchange.requestHeaders.getFirst("x-api-key").orEmpty()
            if (raw in rejected) return@createContext reply(exchange, 401, "application/json", "{}".encodeToByteArray())
            val key = aliases[raw] ?: raw
            val query = exchange.requestURI.rawQuery.orEmpty().split('&').filter { '=' in it }
                .associate { URLDecoder.decode(it.substringBefore('='), Charsets.UTF_8) to URLDecoder.decode(it.substringAfter('='), Charsets.UTF_8) }
            val libraries = when (key) { "1" -> setOf(1); "3" -> emptySet(); else -> setOf(2) }
            val visible = series.filter { it.library in libraries && it.id !in hidden }
            var type = "application/json"
            var status = 200
            val body: ByteArray = when (val path = exchange.requestURI.path) {
                "/api/Account" -> """{"id":$key,"username":"reader$key","kavitaVersion":"0.9.1.4","createdUtc":"2026-01-01T00:00:00Z","roles":["Download"${if (key in admins) ",\"Admin\"" else ""}]""" +
                    (ageLimits[key]?.let { ""","ageRestriction":{"ageRating":$it,"includeUnknowns":false}""" } ?: "") + "}"
                "/api/Server/server-info-slim" -> """{"installId":"synthetic-install-0001"}"""
                "/api/Library/libraries" -> libraries.joinToString(",", "[", "]") { """{"id":$it,"name":"${if (it == 1) "Stories" else "Archive"}"}""" }
                "/api/Series/v2" -> {
                    exchange.responseHeaders.add("Pagination", """{"currentPage":1,"itemsPerPage":200,"totalItems":${visible.size},"totalPages":1}""")
                    visible.joinToString(",", "[", "]") { s ->
                        """{"id":${s.id},"libraryId":${s.library},"name":"${s.name}","sortName":"${s.name}","created":"2026-0${s.id}-01T00:00:00",
                        "lastChapterAdded":"2026-0${s.id}-01T00:00:00","lastFolderScanned":"2026-0${s.id}-01T00:00:00"}"""
                    }
                }
                "/api/Series/series-detail" -> visible.singleOrNull { it.id == query["seriesId"]?.toInt() }?.let { s ->
                    if (s.books.size == 1) """{"specials":[${chapterJson(s.books.single(), key)}]}"""
                    else s.books.joinToString(",", """{"volumes":[""", "]}") { """{"name":"","minNumber":${it.printed},"chapters":[${chapterJson(it, key)}]}""" }
                } ?: run { status = 404; "{}" }
                "/api/Series/volumes" -> series.single { it.id == query["seriesId"]?.toInt() }.books
                    .joinToString(",", "[", "]") { """{"minNumber":${it.printed},"chapters":[{"id":${it.chapter},"titleName":"${it.title}"}]}""" }
                "/api/Series/metadata" -> if (metadataFails) { status = 500; "{}" } else visible.singleOrNull { it.id == query["seriesId"]?.toInt() }?.let { s ->
                    metadataReads.incrementAndGet()
                    """{"summary":"A synthetic series.","releaseYear":2001,"writers":[{"name":"Ada Marlow"}],"totalCount":${totals[s.id] ?: 0}}"""
                } ?: run { status = 404; "{}" }
                "/api/Search/search" -> """{"series":[]}"""
                "/api/Download/chapter" -> {
                    val book = series.flatMap { it.books }.single { it.chapter == query["chapterId"]?.toInt() }
                    downloads.incrementAndGet()
                    return@createContext reply(exchange, 200, "application/epub+zip", epub(book.title))
                }
                "/api/Image/series-cover", "/api/Image/chapter-cover" -> {
                    type = "image/png"
                    return@createContext reply(exchange, 200, type, byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 1, 2, 3))
                }
                else -> Regex("/api/Series/(\\d+)").matchEntire(path)?.let { m ->
                    visible.singleOrNull { it.id == m.groupValues[1].toInt() }?.let { s -> """{"id":${s.id},"libraryId":${s.library},"name":"${s.name}"}""" }
                        ?: run { status = 404; "{}" }
                } ?: if (path.startsWith("/api/Reader/")) { status = 404; "{}" } else "[]"
            }.let { if (it is String) it.encodeToByteArray() else it as ByteArray }
            reply(exchange, status, type, body)
        }
        http.executor = java.util.concurrent.Executors.newCachedThreadPool()
        http.start()
    }

    private fun reply(exchange: com.sun.net.httpserver.HttpExchange, status: Int, type: String, body: ByteArray) {
        exchange.responseHeaders.add("Content-Type", type)
        exchange.sendResponseHeaders(status, body.size.toLong())
        exchange.responseBody.use { it.write(body) }
    }

    override fun close() = http.stop(0)
}

class OfflineCopiesTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)
    private val aliceId = "aaaaaaaa-0000-4000-8000-000000000001"
    private val bobId = "bbbbbbbb-0000-4000-8000-000000000002"

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OfflineKavita, val root: Path) {
        val library get() = checkNotNull(setup.active)
    }

    private fun world(root: Path): World {
        val kavita = OfflineKavita()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            for ((index, user) in listOf("aaaaaaaa-0000-4000-8000-000000000001", "bbbbbbbb-0000-4000-8000-000000000002").withIndex()) {
                val number = index + 1
                val sealed = cipher.encrypt("$number".encodeToByteArray(), "${source.id}/$user/$number".encodeToByteArray())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                    it.setString(1, user); it.setString(2, source.id); it.setString(3, "$number"); it.setString(4, if (index == 0) "Alice" else "Bob")
                    it.setBytes(5, sealed); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) alice else bob)); it.setString(2, user); it.executeUpdate()
                }
            }
        }
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        return World(store, setup, kavita, root)
    }

    private fun scenario(test: suspend ApplicationTestBuilder.(World) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val world = world(root)
        application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
        try { test(world) } finally { world.setup.active?.close(); world.kavita.close() }
    }

    private suspend fun ApplicationTestBuilder.get(session: String, path: String, vararg query: Pair<String, String>): HttpResponse =
        client.get("/app/api/v2/$path") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            for ((k, v) in query) parameter(k, v)
        }

    private suspend fun ApplicationTestBuilder.prepare(session: String, book: String): HttpResponse = client.post("/app/api/v2/books/$book/prepare") {
        header(HttpHeaders.Cookie, "$readerCookie=$session")
        header(HttpHeaders.Origin, origin)
    }

    private suspend fun ApplicationTestBuilder.edition(session: String, book: String): String {
        val response = prepare(session, book)
        assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
        return json(response)["editionId"]!!.jsonPrimitive.content
    }

    private suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject

    private suspend fun ApplicationTestBuilder.saveProgress(session: String, reader: String, edition: String, offset: Int): HttpResponse =
        client.put("/app/api/v2/editions/$edition/progress") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
            header("Idempotency-Key", UUID.randomUUID().toString())
            header("WordPerch-Reader", reader)
            header(HttpHeaders.IfNoneMatch, "*")
            contentType(ContentType.Application.Json)
            setBody("""{"href":"a.xhtml","offset":$offset}""")
        }

    /** The reader's books by title, once the catalog has read each book of each series. */
    private suspend fun ApplicationTestBuilder.books(session: String, count: Int): Map<String, String> {
        repeat(100) {
            val response = get(session, "books")
            if (response.status == HttpStatusCode.OK) {
                val books = json(response)["books"]!!.jsonArray.map { it.jsonObject }
                if (books.size == count) return books.associate { it["title"]!!.jsonPrimitive.content to it["id"]!!.jsonPrimitive.content }
            }
            delay(100)
        }
        error("The catalog never listed $count books")
    }

    /** Reads a prepared book the way the reader does: its manifest, a block, a chapter's markup, a picture and the place. */
    private suspend fun ApplicationTestBuilder.read(session: String, edition: String): HttpStatusCode {
        val manifest = get(session, "editions/$edition/manifest")
        if (manifest.status != HttpStatusCode.OK) return manifest.status
        val block = json(manifest)["blocks"]!!.jsonArray.first().jsonObject["id"]!!.jsonPrimitive.content
        for (response in listOf(get(session, "editions/$edition/blocks/$block"), get(session, "editions/$edition/markup", "href" to "a.xhtml"),
            get(session, "editions/$edition/image", "path" to "lantern.png"), get(session, "editions/$edition/progress"))) {
            if (!response.status.isSuccessCode()) return response.status
        }
        return HttpStatusCode.OK
    }

    private fun HttpStatusCode.isSuccessCode() = value in 200..299

    private fun <T> query(world: World, sql: String, vararg args: Any, read: (java.sql.ResultSet) -> T): T = world.store.dataSource.connection.use { db ->
        db.prepareStatement(sql).use { st ->
            args.forEachIndexed { i, a -> if (a is Long) st.setLong(i + 1, a) else st.setString(i + 1, a.toString()) }
            st.executeQuery().use(read)
        }
    }

    private fun digestOf(world: World, book: String): String =
        query(world, "SELECT source_sha256 FROM reading_edition WHERE series_id=? ORDER BY rowid DESC LIMIT 1", book) { assertTrue(it.next()); it.getString(1) }

    private fun originals(world: World): Path = Files.walk(world.root).use { paths ->
        paths.filter { it.fileName.toString() == "originals" && it.isDirectory() && !it.toString().contains("backup") }.findFirst().get()
    }

    @Test
    fun aKeptOriginalThatChangedOnDiskIsFetchedAgainOnTheNextOpen() = scenario { world ->
        val mara = books(alice, 4).getValue("Mara's Key")
        val edition = edition(alice, mara)
        val digest = digestOf(world, mara)
        val file = originals(world).resolve("$digest.epub")
        val bytes = Files.readAllBytes(file)
        // A changed byte on disk: the file no longer matches its digest, so it isn't served.
        Files.write(file, bytes.copyOf().also { it[0] = (it[0].toInt() xor 1).toByte() })
        assertEquals(HttpStatusCode.Conflict, get(alice, "editions/$edition/content").status)
        // Opening the book again within the hour fetches it from the library rather than trusting the copy (#77).
        assertEquals(edition, edition(alice, mara))
        val served = get(alice, "editions/$edition/content")
        assertEquals(HttpStatusCode.OK, served.status)
        assertTrue(bytes.contentEquals(served.readRawBytes()))
    }

    @Test
    fun whileTheLibraryIsDownABookTheReaderOpenedStillReadsAndOthersDoNot() = scenario { world ->
        val books = books(alice, 4)
        val opened = edition(alice, books.getValue("Mara's Key"))
        assertEquals(HttpStatusCode.OK, saveProgress(alice, aliceId, opened, 12).status)
        world.library.awaitBackground()

        world.kavita.down = true
        // The same copy opens again, and every part of reading works from it.
        assertEquals(opened, edition(alice, books.getValue("Mara's Key")))
        assertEquals(HttpStatusCode.OK, read(alice, opened))
        val place = json(get(alice, "editions/$opened/progress"))
        assertEquals(12, place["offset"]!!.jsonPrimitive.content.toInt())
        // A place read while the library is down is kept, and stays when it comes back.
        val moved = client.put("/app/api/v2/editions/$opened/progress") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice")
            header(HttpHeaders.Origin, origin)
            header("Idempotency-Key", UUID.randomUUID().toString())
            header("WordPerch-Reader", aliceId)
            header(HttpHeaders.IfMatch, "\"${place["revision"]!!.jsonPrimitive.content}\"")
            contentType(ContentType.Application.Json)
            setBody("""{"href":"a.xhtml","offset":40}""")
        }
        assertEquals(HttpStatusCode.OK, moved.status, moved.bodyAsText())

        // A book never opened is refused as before.
        val unopened = prepare(alice, books.getValue("The Last Ferry"))
        assertEquals(HttpStatusCode.ServiceUnavailable, unopened.status)
        assertTrue(unopened.bodyAsText().contains("upstream_unavailable"))

        // Home lists only what still reads, and says the library is offline.
        val home = json(get(alice, "home"))
        assertTrue(home["libraryOffline"]!!.jsonPrimitive.boolean)
        val listed = (listOfNotNull(home["featured"]) + home["books"]!!.jsonArray).map { it.jsonObject["id"]!!.jsonPrimitive.content }.toSet()
        assertEquals(setOf(books.getValue("Mara's Key")), listed)
        // Another reader gets nothing of Alice's.
        assertTrue(json(get(bob, "home"))["books"]!!.jsonArray.isEmpty())
        assertEquals(HttpStatusCode.ServiceUnavailable, prepare(bob, books.getValue("Mara's Key")).status)
        assertEquals(HttpStatusCode.ServiceUnavailable, get(bob, "editions/$opened/manifest").status)

        // Back online: the place read offline is where the book opens, and the library is asked again.
        world.kavita.down = false
        assertEquals(opened, edition(alice, books.getValue("Mara's Key")))
        assertEquals(40, json(get(alice, "editions/$opened/progress"))["offset"]!!.jsonPrimitive.content.toInt())
        assertFalse(json(get(alice, "home"))["libraryOffline"]?.jsonPrimitive?.boolean ?: false)
    }

    @Test
    fun aRefusalSeenOnlineEndsOfflineAccessAndSoDoTheGracePeriodAndDeactivation() = scenario { world ->
        val books = books(alice, 4)
        val mara = books.getValue("Mara's Key")
        val ferry = books.getValue("The Last Ferry")
        val maraEdition = edition(alice, mara)
        val ferryEdition = edition(alice, ferry)
        world.library.awaitBackground()

        // The library stops showing Mara's Key to Alice: the next check removes her offline access to it.
        world.kavita.hidden += 2
        assertEquals(HttpStatusCode.NotFound, get(alice, "editions/$maraEdition/manifest").status)
        assertNull(query(world, "SELECT 1 FROM offline_access WHERE principal_id='aaaaaaaa-0000-4000-8000-000000000001' AND work_id=?", mara) { if (it.next()) 1 else null })
        // The owner turns downloads off: the same.
        world.store.transaction { ReaderPermissionStore.write(it, aliceId, ReaderPermissions(download = false), 1) }
        assertEquals(HttpStatusCode.Forbidden, get(alice, "editions/$ferryEdition/manifest").status)
        assertNull(query(world, "SELECT 1 FROM offline_access WHERE principal_id='aaaaaaaa-0000-4000-8000-000000000001' AND work_id=?", ferry) { if (it.next()) 1 else null })
        world.kavita.down = true
        assertEquals(HttpStatusCode.ServiceUnavailable, prepare(alice, mara).status)
        assertEquals(HttpStatusCode.ServiceUnavailable, get(alice, "editions/$ferryEdition/manifest").status)

        // A book confirmed longer ago than the grace period no longer reads offline.
        world.kavita.down = false
        world.kavita.hidden.clear()
        world.store.transaction { ReaderPermissionStore.write(it, aliceId, ReaderPermissions(), 2) }
        val gate = books.getValue("The River Gate")
        val gateEdition = edition(alice, gate)
        world.library.awaitBackground()
        world.kavita.down = true
        assertEquals(HttpStatusCode.OK, read(alice, gateEdition))
        world.store.transaction { db ->
            db.prepareStatement("UPDATE offline_access SET confirmed_at=confirmed_at-? WHERE principal_id='aaaaaaaa-0000-4000-8000-000000000001'").use {
                it.setLong(1, 31L * 24 * 3600); it.executeUpdate()
            }
        }
        assertEquals(HttpStatusCode.ServiceUnavailable, prepare(alice, gate).status)
        assertEquals(HttpStatusCode.ServiceUnavailable, get(alice, "editions/$gateEdition/manifest").status)

        // A deactivated reader reads nothing, offline or not.
        world.store.transaction { db -> db.prepareStatement("UPDATE offline_access SET confirmed_at=strftime('%s','now') WHERE principal_id='aaaaaaaa-0000-4000-8000-000000000001'").use { it.executeUpdate() } }
        assertEquals(HttpStatusCode.OK, read(alice, gateEdition))
        world.store.transaction { db -> db.prepareStatement("UPDATE library_reader SET active=0 WHERE id='aaaaaaaa-0000-4000-8000-000000000001'").use { it.executeUpdate() } }
        assertEquals(HttpStatusCode.Unauthorized, prepare(alice, gate).status)
        assertEquals(HttpStatusCode.Unauthorized, get(alice, "editions/$gateEdition/manifest").status)
    }

    @Test
    fun openingABookPreparesTheNextInItsSeriesForReadingOffline() = scenario { world ->
        val books = books(alice, 4)
        edition(alice, books.getValue("The Lantern Road"))
        world.library.awaitBackground()
        val next = books.getValue("The River Gate")
        assertNotNull(query(world, "SELECT id FROM reading_edition WHERE series_id=?", next) { if (it.next()) it.getString(1) else null })
        // Only the next one: preparing it doesn't run on through the series.
        assertNull(query(world, "SELECT id FROM reading_edition WHERE series_id=?", books.getValue("The Last Ferry")) { if (it.next()) 1 else null })
        assertEquals(2, world.kavita.downloads.get())

        world.kavita.down = true
        val gate = edition(alice, next)
        assertEquals(HttpStatusCode.OK, read(alice, gate))
    }

    @Test
    fun theCapEvictsTheLeastRecentlyReadButNeverABookInProgressAndBackupsSkipWhatWent() = scenario { world ->
        val books = books(alice, 4)
        val lantern = books.getValue("The Lantern Road")
        val gate = books.getValue("The River Gate")
        val mara = books.getValue("Mara's Key")
        for (book in listOf(gate, lantern, mara)) edition(alice, book)
        world.library.awaitBackground()

        // Pretend each original is 400 MB, so three or four of them pass a 1 GB cap. The River Gate is the oldest,
        // but Alice is partway through it in Kavita's reader.
        ServerSettings.write(world.store, ServerSettingsChange(offlineCacheGb = 1))
        val order = mapOf(digestOf(world, gate) to 1L, digestOf(world, lantern) to 2L, digestOf(world, mara) to 100L)
        world.store.transaction { db ->
            db.prepareStatement("UPDATE offline_original SET bytes=400000000, last_read_at=3").use { it.executeUpdate() }
            for ((sha, at) in order) db.prepareStatement("UPDATE offline_original SET last_read_at=? WHERE sha256=?").use {
                it.setLong(1, at); it.setString(2, sha); it.executeUpdate()
            }
        }
        world.library.evictOriginals()

        val folder = originals(world)
        val evicted = query(world, "SELECT sha256 FROM offline_original WHERE evicted_at IS NOT NULL") { buildSet { while (it.next()) add(it.getString(1)) } }
        assertTrue(digestOf(world, lantern) in evicted, "the least recently read original goes")
        assertFalse(digestOf(world, gate) in evicted, "a book in Continue reading stays")
        assertFalse(digestOf(world, mara) in evicted, "the most recently read stays")
        for (sha in evicted) assertFalse(Files.exists(folder.resolve("$sha.epub")))
        assertTrue(ServerSettings.read(world.store).offlineCacheUsed <= 1_000_000_000L)

        // A backup with originals skips the evicted ones and still verifies.
        val backup = directory.root.toPath().resolve("snapshot")
        val manifest = backupDatabase(world.store, backup, folder.parent)
        assertTrue(manifest.originals.none { it.sha256 in evicted })
        assertTrue(manifest.originals.any { it.sha256 == digestOf(world, mara) })
        verifyDatabaseBackup(backup)
        // Restoring it brings back what was kept, and the evicted original is fetched again when it's next opened.
        val restoredTo = directory.root.toPath().resolve("restored")
        val restored = wordperch.server.ops.restoreDatabaseBackup(backup, restoredTo)
        assertEquals(manifest.originals, restored.originals)
        val restoredFiles = Files.walk(restoredTo).use { files -> files.map { it.fileName.toString() }.toList() }
        assertTrue(evicted.none { "$it.epub" in restoredFiles })
        assertTrue("${digestOf(world, mara)}.epub" in restoredFiles)

        // While the library is down an evicted book can't be read; once it's back, opening fetches it again.
        world.kavita.down = true
        assertEquals(HttpStatusCode.ServiceUnavailable, prepare(alice, lantern).status)
        world.kavita.down = false
        edition(alice, lantern)
        assertTrue(Files.exists(folder.resolve("${digestOf(world, lantern)}.epub")))
        assertNull(query(world, "SELECT evicted_at FROM offline_original WHERE sha256=?", digestOf(world, lantern)) { it.next(); it.getObject(1) })
    }

    @Test
    fun theOwnerChoosesTheCapFromAFewSizes() = scenario { world ->
        assertEquals(5, ServerSettings.read(world.store).offlineCacheGb)
        assertFalse(ServerSettings.write(world.store, ServerSettingsChange(offlineCacheGb = 3)))
        assertTrue(ServerSettings.write(world.store, ServerSettingsChange(offlineCacheGb = 20)))
        assertEquals(20, ServerSettings.read(world.store).offlineCacheGb)
        assertEquals(20_000_000_000L, ServerSettings.offlineCacheBytes(world.store))
    }
}
