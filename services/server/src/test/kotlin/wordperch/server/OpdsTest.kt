package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import java.io.ByteArrayOutputStream
import java.net.InetSocketAddress
import java.net.URI
import java.net.URLDecoder
import java.nio.file.Path
import java.security.MessageDigest
import java.time.Instant
import java.util.Base64
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream
import javax.xml.parsers.DocumentBuilderFactory
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.w3c.dom.Element
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.auth.ReaderPermissions
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey

/**
 * A stand-in Kavita with synthetic books for two readers. Alice (key 1) sees two libraries with an age limit of 12;
 * Bob (key 2) sees only the archive. Every book, title and name here is made up. [chapters] gives each title's chapter
 * texts; by default a book is one short sentence.
 */
internal class OpdsKavita(
    private val chapters: (String) -> List<String> = { listOf("$it begins with a lantern lit by the river.") },
) : AutoCloseable {
    private val http = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
    val origin = "http://127.0.0.1:${http.address.port}"
    val downloads = java.util.concurrent.atomic.AtomicInteger()
    /** The bytes last served for each title, since a rebuilt zip carries new timestamps. */
    val served = java.util.concurrent.ConcurrentHashMap<String, ByteArray>()

    class Book(val chapter: Int, val title: String, val number: Int?, val writer: Pair<Int, String>, val age: Int = 0)
    class Series(val id: Int, val library: Int, val name: String, val books: List<Book>)

    val series = listOf(
        Series(1, 1, "The Lantern Road", listOf(
            Book(11, "The Lantern Road", 1, 1 to "Ada Marlow"), Book(12, "The River Gate", 2, 1 to "Ada Marlow"),
            Book(13, "The Last Ferry", 3, 1 to "Ada Marlow"))),
        Series(2, 1, "Mara's Key", listOf(Book(21, "Mara's Key", null, 1 to "Ada Marlow"))),
        Series(3, 1, "Night Garden", listOf(Book(31, "Night Garden", null, 2 to "Ivo Penn", age = 15))),
        Series(4, 2, "Archive Notes", listOf(Book(41, "Archive Notes", null, 2 to "Ivo Penn"))),
    )

    fun epub(title: String): ByteArray = ByteArrayOutputStream().also { bytes ->
        ZipOutputStream(bytes).use { zip ->
            fun entry(name: String, content: String) { zip.putNextEntry(ZipEntry(name)); zip.write(content.encodeToByteArray()); zip.closeEntry() }
            entry("mimetype", "application/epub+zip")
            entry("META-INF/container.xml", """<container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="book.opf"/></rootfiles></container>""")
            val texts = chapters(title)
            val names = texts.indices.map { if (it == 0) "a" else "a$it" }
            entry("book.opf", """<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>$title</dc:title></metadata>
                <manifest>${names.joinToString("") { """<item id="$it" href="$it.xhtml" media-type="application/xhtml+xml"/>""" }}</manifest>
                <spine>${names.joinToString("") { """<itemref idref="$it"/>""" }}</spine></package>""")
            texts.forEachIndexed { i, text -> entry("${names[i]}.xhtml", "<html><body><p>$text</p></body></html>") }
        }
    }.toByteArray()

    private fun chapterJson(book: Book, key: String) = """{"id":${book.chapter},"titleName":"${book.title}","title":"${book.chapter}","pages":100,
        "pagesRead":${if (key == "1" && book.chapter == 12) 40 else 0},"ageRating":${book.age},"releaseDate":"2001-06-01T00:00:00",
        "summary":"A synthetic book.","genres":[],"language":"en","wordCount":30000,
        "writers":[{"id":${book.writer.first},"name":"${book.writer.second}"}],"files":[{"extension":".epub"}],"minNumber":${book.number ?: 0}}"""

    init {
        http.createContext("/") { exchange ->
            exchange.requestBody.readBytes()
            val key = exchange.requestHeaders.getFirst("x-api-key").orEmpty()
            val query = exchange.requestURI.rawQuery.orEmpty().split('&').filter { '=' in it }
                .associate { URLDecoder.decode(it.substringBefore('='), Charsets.UTF_8) to URLDecoder.decode(it.substringAfter('='), Charsets.UTF_8) }
            val libraries = if (key == "1") setOf(1, 2) else setOf(2)
            val visible = series.filter { it.library in libraries }
            var type = "application/json"
            var status = 200
            val body: ByteArray = when (val path = exchange.requestURI.path) {
                "/api/Account" -> """{"id":$key,"username":"reader$key","kavitaVersion":"0.9.1.4","createdUtc":"2026-01-01T00:00:00Z","roles":["Download"]
                    ${if (key == "1") ""","ageRestriction":{"ageRating":12,"includeUnknowns":true}""" else ""}}"""
                "/api/Library/libraries" -> libraries.joinToString(",", "[", "]") { """{"id":$it,"name":"${if (it == 1) "Stories" else "Archive"}"}""" }
                "/api/Series/v2" -> {
                    exchange.responseHeaders.add("Pagination", """{"currentPage":1,"itemsPerPage":200,"totalItems":${visible.size},"totalPages":1}""")
                    visible.joinToString(",", "[", "]") { s ->
                        """{"id":${s.id},"libraryId":${s.library},"name":"${s.name}","sortName":"${s.name}","created":"2026-0${s.id}-01T00:00:00",
                        "lastChapterAdded":"2026-0${s.id}-01T00:00:00","lastFolderScanned":"2026-0${s.id}-01T00:00:00"}"""
                    }
                }
                "/api/Series/series-detail" -> series.single { it.id == query["seriesId"]?.toInt() }.let { s ->
                    if (s.books.size == 1) """{"specials":[${chapterJson(s.books.single(), key)}]}"""
                    else s.books.joinToString(",", """{"volumes":[""", "]}") { """{"name":"","minNumber":${it.number},"chapters":[${chapterJson(it, key)}]}""" }
                }
                "/api/Series/volumes" -> series.single { it.id == query["seriesId"]?.toInt() }.books
                    .joinToString(",", "[", "]") { """{"minNumber":${it.number ?: 0},"chapters":[{"id":${it.chapter},"titleName":"${it.title}"}]}""" }
                "/api/Search/search" -> visible.filter { it.name.contains(query["queryString"].orEmpty(), ignoreCase = true) }
                    .joinToString(",", """{"series":[""", "]}") { """{"seriesId":${it.id},"libraryId":${it.library},"name":"${it.name}"}""" }
                "/api/Download/chapter" -> {
                    val book = series.flatMap { it.books }.single { it.chapter == query["chapterId"]?.toInt() }
                    downloads.incrementAndGet()
                    type = "application/epub+zip"
                    return@createContext reply(exchange, 200, type, epub(book.title).also { served[book.title] = it })
                }
                "/api/Image/series-cover", "/api/Image/chapter-cover" -> {
                    type = "image/png"
                    return@createContext reply(exchange, 200, type, byteArrayOf(0x89.toByte(), 'P'.code.toByte(), 'N'.code.toByte(), 'G'.code.toByte(), 1, 2, 3))
                }
                else -> Regex("/api/Series/(\\d+)").matchEntire(path)?.let { m ->
                    series.single { it.id == m.groupValues[1].toInt() }.let { s -> """{"id":${s.id},"libraryId":${s.library},"name":"${s.name}"}""" }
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

class OpdsTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OpdsKavita)

    private fun world(root: Path, pageSize: Int = 30): World {
        val kavita = OpdsKavita()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            for ((index, user) in listOf("alice", "bob").withIndex()) {
                val number = index + 1
                val sealed = cipher.encrypt("$number".encodeToByteArray(), "${source.id}/$user/$number".encodeToByteArray())
                db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                    it.setString(1, user); it.setString(2, source.id); it.setString(3, "$number"); it.setString(4, user.replaceFirstChar(Char::uppercase))
                    it.setBytes(5, sealed); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) alice else bob)); it.setString(2, user); it.executeUpdate()
                }
            }
        }
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, pageSize, null).also { it.load() }
        return World(store, setup, kavita)
    }

    private fun scenario(pageSize: Int = 30, test: suspend ApplicationTestBuilder.(World) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val world = world(root, pageSize)
        application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
        try { test(world) } finally { world.setup.active?.close(); world.kavita.close() }
    }

    private suspend fun ApplicationTestBuilder.create(session: String, label: String = "Reading app"): HttpResponse = client.post("/app/api/v2/me/reading-apps") {
        header(HttpHeaders.Cookie, "$readerCookie=$session")
        header(HttpHeaders.Origin, origin)
        contentType(ContentType.Application.Json)
        setBody("""{"label":"$label"}""")
    }

    /** A new password's login and secret. */
    private suspend fun ApplicationTestBuilder.password(session: String): Pair<String, String> {
        val made = Json.parseToJsonElement(create(session).also { assertEquals(HttpStatusCode.Created, it.status) }.bodyAsText()).jsonObject
        return made["password"]!!.jsonObject["login"]!!.jsonPrimitive.content to made["secret"]!!.jsonPrimitive.content
    }

    private fun basic(login: String, secret: String) = "Basic " + Base64.getEncoder().encodeToString("$login:$secret".encodeToByteArray())

    private suspend fun ApplicationTestBuilder.opds(path: String, auth: String?): HttpResponse = client.get("/app/opds/$path") {
        if (auth != null) header(HttpHeaders.Authorization, auth)
    }

    private fun parse(xml: String): Element = DocumentBuilderFactory.newInstance().apply {
        isNamespaceAware = true
        setFeature("http://apache.org/xml/features/disallow-doctype-decl", true)
    }.newDocumentBuilder().parse(xml.byteInputStream()).documentElement

    private fun Element.children(name: String, ns: String = ATOM): List<Element> =
        (0 until childNodes.length).map { childNodes.item(it) }.filterIsInstance<Element>().filter { it.localName == name && it.namespaceURI == ns }
    private fun Element.child(name: String, ns: String = ATOM) = children(name, ns).single().textContent
    private fun Element.links() = children("link").map { Triple(it.getAttribute("rel"), it.getAttribute("href"), it.getAttribute("type")) }
    private fun Element.titles() = children("entry").map { it.child("title") }

    /** The feed at [path], checked against the Atom and OPDS 1.2 rules reading apps rely on. */
    private suspend fun ApplicationTestBuilder.feed(path: String, auth: String): Element {
        val response = opds(path, auth)
        assertEquals(HttpStatusCode.OK, response.status, path)
        assertEquals("no-store", response.headers[HttpHeaders.CacheControl])
        // Ktor writes parameters with a space after each semicolon; the media type is the same.
        val type = response.headers[HttpHeaders.ContentType].orEmpty().replace("; ", ";")
        assertTrue(type.startsWith("application/atom+xml;profile=opds-catalog;kind="), type)
        val feed = parse(response.bodyAsText())
        assertEquals("feed" to ATOM, feed.localName to feed.namespaceURI)
        assertTrue(feed.child("id").startsWith("urn:wordperch:"))
        assertTrue(feed.child("title").isNotBlank())
        Instant.parse(feed.child("updated"))
        assertEquals("WordPerch", feed.children("author").single().child("name"))
        val links = feed.links()
        assertTrue(links.any { it.first == "self" && it.third == type.substringBefore(";charset") }, "self link in $path")
        assertTrue(links.any { it.first == "start" && it.second == "/app/opds/" })
        assertTrue(links.any { it.first == "search" && it.third == "application/opensearchdescription+xml" })
        val acquisition = type.contains("kind=acquisition")
        val ids = mutableSetOf<String>()
        for (entry in feed.children("entry")) {
            assertTrue(ids.add(entry.child("id")), "entry IDs are unique")
            assertTrue(entry.child("title").isNotBlank())
            Instant.parse(entry.child("updated"))
            assertEquals("text", entry.children("content").single().getAttribute("type"), "an entry carries content, as Atom requires")
            val entryLinks = entry.links()
            assertTrue(entryLinks.all { it.second.startsWith("/app/opds/") }, "links stay below the base path")
            if (acquisition) {
                assertTrue(entry.child("id").startsWith("urn:wordperch:book:"))
                assertTrue(entryLinks.any { it.first == "http://opds-spec.org/acquisition" && it.third == "application/epub+zip" })
                assertTrue(entryLinks.any { it.first == "http://opds-spec.org/image/thumbnail" })
            } else {
                assertTrue(entryLinks.any { it.third.startsWith("application/atom+xml;profile=opds-catalog;kind=") })
            }
        }
        return feed
    }

    /** The catalog syncs in the background after the first request; wait until it lists [count] books and series. */
    private suspend fun ApplicationTestBuilder.synced(auth: String, count: Int, series: Boolean = true) {
        repeat(150) {
            val listed = parse(opds("recent", auth).bodyAsText()).children("entry").size
            val grouped = parse(opds("series", auth).bodyAsText()).children("entry").size
            if (listed >= count && (!series || grouped > 0)) return
            delay(100)
        }
        error("the catalog did not sync")
    }

    private fun bookId(feed: Element, title: String): String =
        URLDecoder.decode(feed.children("entry").single { it.child("title") == title }.child("id").removePrefix("urn:wordperch:book:"), Charsets.UTF_8)

    @Test fun anAppPasswordIsShownOnceStoredAsADigestAndOpensOnlyTheFeeds() = scenario { world ->
        val created = create(alice, "Ereader")
        assertEquals(HttpStatusCode.Created, created.status)
        assertEquals("no-store", created.headers[HttpHeaders.CacheControl])
        val made = Json.parseToJsonElement(created.bodyAsText()).jsonObject
        val secret = made["secret"]!!.jsonPrimitive.content
        val login = made["password"]!!.jsonObject["login"]!!.jsonPrimitive.content
        assertTrue(Regex("wp-[a-z2-9]{10}").matches(login))
        assertTrue(Regex("[a-z2-9]{5}(-[a-z2-9]{5}){4}").matches(secret))

        // The list never shows the secret again, and the database holds only its digest.
        val listed = client.get("/app/api/v2/me/reading-apps") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText()
        assertFalse(secret in listed)
        assertEquals("Ereader", Json.parseToJsonElement(listed).jsonObject["passwords"]!!.jsonArray.single().jsonObject["label"]!!.jsonPrimitive.content)
        world.store.transaction { db ->
            db.createStatement().use { s ->
                s.executeQuery("SELECT verifier, label, login FROM reading_app_password").use { rows ->
                    assertTrue(rows.next())
                    assertTrue(MessageDigest.isEqual(MessageDigest.getInstance("SHA-256").digest(secret.encodeToByteArray()), rows.getBytes(1)))
                    assertFalse(secret in "${rows.getString(2)} ${rows.getString(3)}")
                }
            }
        }

        assertEquals(HttpStatusCode.OK, opds("", basic(login, secret)).status)
        // Typed in capitals or with stray spaces it still works; anything else is refused with a Basic challenge.
        assertEquals(HttpStatusCode.OK, opds("", basic(login.uppercase(), " ${secret.uppercase()}")).status)
        val wrong = secret.dropLast(1) + (if (secret.last() == 'a') 'b' else 'a')
        for (auth in listOf(null, basic(login, wrong),
            basic("reader1", "1"), basic(login, alice), "Bearer $alice", "Basic ???")) {
            val refused = opds("", auth)
            assertEquals(HttpStatusCode.Unauthorized, refused.status, "$auth")
            assertEquals("Basic realm=\"WordPerch reading apps\", charset=\"UTF-8\"", refused.headers[HttpHeaders.WWWAuthenticate])
        }
        // The reader's own session opens no feed, and the app password opens nothing but the feeds.
        assertEquals(HttpStatusCode.Unauthorized, client.get("/app/opds/") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.status)
        assertEquals(HttpStatusCode.Unauthorized, client.get("/app/api/v2/books") { header(HttpHeaders.Authorization, basic(login, secret)) }.status)
        assertEquals(HttpStatusCode.Unauthorized, client.get("/app/api/v2/me/reading-apps") { header(HttpHeaders.Authorization, basic(login, secret)) }.status)
        // A password is made only from WordPerch itself, with the reader's session.
        assertEquals(HttpStatusCode.Forbidden, client.post("/app/api/v2/me/reading-apps") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, "https://elsewhere.test")
            contentType(ContentType.Application.Json); setBody("""{"label":"x"}""")
        }.status)
        assertEquals(HttpStatusCode.UnprocessableEntity, create(alice, "").status)
        assertEquals(HttpStatusCode.Unauthorized, create("c".repeat(43)).status)
        val plain = createClient { followRedirects = false }
        val moved = plain.get("/app/opds") { header(HttpHeaders.Authorization, basic(login, secret)) }
        assertEquals(HttpStatusCode.MovedPermanently, moved.status)
        assertEquals("/app/opds/", moved.headers[HttpHeaders.Location])
    }

    @Test fun revokingAPasswordStopsItsNextRequestAndOnlyItsReaderCanRevokeIt() = scenario { world ->
        val (login, secret) = password(alice)
        val id = Json.parseToJsonElement(client.get("/app/api/v2/me/reading-apps") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText())
            .jsonObject["passwords"]!!.jsonArray.single().jsonObject["id"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.OK, opds("", basic(login, secret)).status)
        suspend fun revoke(session: String) = client.delete("/app/api/v2/me/reading-apps/$id") {
            header(HttpHeaders.Cookie, "$readerCookie=$session"); header(HttpHeaders.Origin, origin)
        }
        assertEquals(HttpStatusCode.NotFound, revoke(bob).status)
        assertEquals(HttpStatusCode.OK, opds("", basic(login, secret)).status)
        assertEquals(HttpStatusCode.NoContent, revoke(alice).status)
        assertEquals(HttpStatusCode.Unauthorized, opds("", basic(login, secret)).status)
        assertEquals(HttpStatusCode.NoContent, revoke(alice).status, "revoking twice is harmless")
        val kept = Json.parseToJsonElement(client.get("/app/api/v2/me/reading-apps") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText())
            .jsonObject["passwords"]!!.jsonArray.single().jsonObject
        assertNotNull(kept["revokedAt"]?.jsonPrimitive?.content?.toLongOrNull(), "a revoked password stays listed")

        // A reader the owner deactivates loses every password at once.
        val (login2, secret2) = password(alice)
        assertEquals(HttpStatusCode.OK, opds("", basic(login2, secret2)).status)
        world.store.transaction { it.createStatement().use { s -> s.execute("UPDATE library_reader SET active=0 WHERE id='alice'") } }
        assertEquals(HttpStatusCode.Unauthorized, opds("", basic(login2, secret2)).status)
    }

    @Test fun aReaderHasAtMostTwentyActivePasswords() = scenario {
        repeat(20) { assertEquals(HttpStatusCode.Created, create(alice).status) }
        assertEquals(HttpStatusCode.TooManyRequests, create(alice).status)
        assertEquals(HttpStatusCode.Created, create(bob).status, "each reader has their own")
    }

    @Test fun feedsShowOnlyWhatTheReaderMaySee() = scenario { world ->
        val (aliceLogin, aliceSecret) = password(alice)
        val (bobLogin, bobSecret) = password(bob)
        val a = basic(aliceLogin, aliceSecret)
        val b = basic(bobLogin, bobSecret)
        synced(a, 5)
        synced(b, 1, series = false)

        val root = feed("", a)
        assertEquals(listOf("Continue reading", "Recently added", "Series", "Authors"), root.titles())
        assertTrue(root.children("entry").any { e -> e.links().any { it.first == "http://opds-spec.org/sort/new" && it.second == "/app/opds/recent" } })

        // Alice's age limit of 12 hides Night Garden; Bob sees only the archive.
        val recent = feed("recent", a)
        assertEquals(setOf("The Lantern Road", "The River Gate", "The Last Ferry", "Mara's Key", "Archive Notes"), recent.titles().toSet())
        assertEquals(listOf("Archive Notes"), feed("recent", b).titles())
        assertEquals(listOf("The River Gate"), feed("reading", a).titles())
        assertEquals(emptyList(), feed("reading", b).titles(), "Bob is reading nothing")

        val series = feed("series", a)
        assertEquals(listOf("The Lantern Road"), series.titles())
        val lantern = series.children("entry").single().links().single { it.first == "subsection" }.second
        assertEquals(listOf("The Lantern Road", "The River Gate", "The Last Ferry"), feed(lantern.removePrefix("/app/opds/"), a).titles())
        assertEquals(HttpStatusCode.NotFound, opds(lantern.removePrefix("/app/opds/"), b).status, "Bob can't open Alice's series")

        val authors = feed("authors", a)
        assertTrue("Ada Marlow" in authors.titles())
        val ada = authors.children("entry").single { it.child("title") == "Ada Marlow" }.links().single { it.first == "subsection" }.second
        assertEquals(setOf("The Lantern Road", "The River Gate", "The Last Ferry", "Mara's Key"), feed(ada.removePrefix("/app/opds/"), a).titles().toSet())

        assertTrue("Mara's Key" in feed("search?q=mara", a).titles())
        assertEquals(emptyList(), feed("search?q=mara", b).titles())
        assertEquals(emptyList(), feed("search?q=", a).titles())
        assertEquals(HttpStatusCode.UnprocessableEntity, opds("search?q=" + "x".repeat(101), a).status)
        val search = parse(opds("search.xml", a).also { assertEquals("application/opensearchdescription+xml; charset=utf-8", it.headers[HttpHeaders.ContentType]?.replace(";charset", "; charset")?.replace(";  ", "; ")) }.bodyAsText())
        val url = search.children("Url", SEARCH).single()
        assertEquals("/app/opds/search?q={searchTerms}", url.getAttribute("template"))
        assertEquals("application/atom+xml;profile=opds-catalog;kind=acquisition", url.getAttribute("type"))

        // A book, cover or file Bob may not see is not found for him.
        val mara = bookId(recent, "Mara's Key")
        assertEquals(HttpStatusCode.OK, opds("books/${encode(mara)}/cover", a).status)
        assertEquals(HttpStatusCode.NotFound, opds("books/${encode(mara)}/cover", b).status)
        assertEquals(HttpStatusCode.NotFound, opds("books/${encode(mara)}/file", b).status)

        // The owner narrows Alice to the stories library: the archive leaves her feeds.
        world.store.transaction { ReaderPermissionStore.write(it, "alice", ReaderPermissions(libraries = listOf("1")), 1) }
        assertFalse("Archive Notes" in feed("recent", a).titles())
        val archive = bookId(feed("recent", b), "Archive Notes")
        assertEquals(HttpStatusCode.NotFound, opds("books/${encode(archive)}/file", a).status)
    }

    @Test fun aDownloadIsTheOriginalEpubCheckedLikePreparingAndLogged() = scenario { world ->
        val (login, secret) = password(alice)
        val a = basic(login, secret)
        synced(a, 5)
        val entry = feed("recent", a).children("entry").single { it.child("title") == "Mara's Key" }
        val file = entry.links().single { it.first == "http://opds-spec.org/acquisition" }.second
        val response = client.get(file) { header(HttpHeaders.Authorization, a) }
        assertEquals(HttpStatusCode.OK, response.status)
        assertEquals("application/epub+zip", response.headers[HttpHeaders.ContentType])
        assertEquals("attachment; filename=\"Mara's Key.epub\"", response.headers[HttpHeaders.ContentDisposition])
        assertTrue(world.kavita.served.getValue("Mara's Key").contentEquals(response.bodyAsBytes()))
        assertEquals("no-store", response.headers[HttpHeaders.CacheControl])

        val listed = Json.parseToJsonElement(client.get("/app/api/v2/me/reading-apps") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText())
            .jsonObject["passwords"]!!.jsonArray.single().jsonObject
        assertEquals(1, listed["downloads"]!!.jsonPrimitive.int)
        assertEquals("Mara's Key", listed["recent"]!!.jsonArray.single().jsonObject["title"]!!.jsonPrimitive.content)
        assertNotNull(listed["lastUsedAt"]?.jsonPrimitive?.content?.toLongOrNull())

        // With downloads off for her, the file is refused and nothing more is logged; browsing still works.
        world.store.transaction { ReaderPermissionStore.write(it, "alice", ReaderPermissions(download = false), 1) }
        val refused = client.get(file) { header(HttpHeaders.Authorization, a) }
        assertEquals(HttpStatusCode.Forbidden, refused.status)
        assertEquals(HttpStatusCode.OK, opds("recent", a).status)
        world.store.transaction { db ->
            db.createStatement().use { it.executeQuery("SELECT COUNT(*) FROM reading_app_download").use { rows -> rows.next(); assertEquals(1, rows.getInt(1)) } }
        }
        // Downloading changes nothing WordPerch shows about reading: Mara's Key is not "reading" for Alice.
        assertFalse("Mara's Key" in feed("reading", a).titles())

        // Removing her profile removes her passwords and their log.
        world.store.transaction { wordperch.server.library.ReaderAccountStore.deleteProfile(it, "alice") }
        world.store.transaction { db ->
            for (table in listOf("reading_app_password", "reading_app_download"))
                db.createStatement().use { it.executeQuery("SELECT COUNT(*) FROM $table").use { rows -> rows.next(); assertEquals(0, rows.getInt(1), table) } }
        }
        assertEquals(HttpStatusCode.Unauthorized, opds("", a).status)
    }

    @Test fun longShelvesPageWithNextLinks() = scenario(pageSize = 2) {
        val (login, secret) = password(alice)
        val a = basic(login, secret)
        synced(a, 2)
        val seen = mutableListOf<String>()
        var path: String? = "recent"
        var pages = 0
        while (path != null && pages < 10) {
            val page = feed(path, a)
            seen += page.titles()
            path = page.links().singleOrNull { it.first == "next" }?.second?.removePrefix("/app/opds/")
            pages++
        }
        assertTrue(pages >= 3, "five books at two a page")
        assertEquals(5, seen.toSet().size)
        assertEquals(seen.size, seen.toSet().size, "no book on two pages")
    }

    private fun encode(id: String) = java.net.URLEncoder.encode(id, Charsets.UTF_8).replace("+", "%20")

    private companion object {
        const val ATOM = "http://www.w3.org/2005/Atom"
        const val SEARCH = "http://a9.com/-/spec/opensearch/1.1/"
    }
}
