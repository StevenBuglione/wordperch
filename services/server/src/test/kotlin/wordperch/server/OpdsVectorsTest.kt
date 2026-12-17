package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentDisposition
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import java.nio.file.Files
import java.nio.file.Path
import java.time.Instant
import java.util.Base64
import kotlin.test.Test
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.ReadingApps
import wordperch.server.library.ShelfBook
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.opds.Opds

/**
 * The OPDS golden vectors (#267), `tests/fixtures/opds/vectors.json`: the feeds, the OpenSearch document and the
 * headers the Kotlin server writes for reading apps. The Rust server's `wordperch-opds` writes the same bytes and its
 * routes the same headers, so a feed with an awkward title (markup characters, control characters, Unicode) reads
 * alike from either.
 *
 * Two kinds of vector:
 * - **rendered:** [Opds.render] and [Opds.openSearch] on synthetic feeds, with their inputs, plus the rules beside
 *   them (`segment`, `fileName`, the download's `Content-Disposition`, a book's number, Basic sign-in parsing);
 * - **served:** what the routes answer for the synthetic library of [OpdsKavita], with each feed's `updated` time,
 *   page cursors and the catalogue's random book IDs masked, so the file is the same on every JDK 17 and every run.
 *
 * This test fails when the committed file is not what Kotlin answers now. To write it again, run it with
 * `-Pwordperch.test.writeOpdsVectors=true`.
 */
class OpdsVectorsTest {
    @get:Rule val directory = TemporaryFolder()

    private val file = Path.of(System.getProperty("wordperch.projectRoot")).resolve("tests/fixtures/opds/vectors.json")
    private val write = System.getProperty("wordperch.test.writeOpdsVectors") == "true"
    private val now = Instant.parse("2026-03-04T05:06:07.891Z")

    @Test fun vectors() {
        val vectors = buildJsonObject {
            put("feeds", JsonArray(feeds()))
            put("openSearch", JsonArray(listOf("", "/app", "/a&b \"c\"").map { base ->
                buildJsonObject { put("base", base); put("xml", Opds.openSearch(base)) }
            }))
            put("segments", JsonArray(SEGMENTS.map { buildJsonObject { put("input", it); put("output", Opds.segment(it)) } }))
            put("fileNames", JsonArray(TITLES.map { title ->
                val name = Opds.fileName(title)
                buildJsonObject {
                    put("title", title); put("fileName", name)
                    put("contentDisposition", ContentDisposition.Attachment.withParameter(ContentDisposition.Parameters.FileName, name).toString())
                }
            }))
            put("numbers", JsonArray(NUMBERS.map { n ->
                val feed = Opds.Feed("", "x", "urn:x", "x", Opds.ACQUISITION, now)
                with(Opds) { feed.book(ShelfBook("b", "t", "", series = "S", number = n)) }
                val content = Regex("<content type=\"text\">S, book (.*?)</content>").find(Opds.render(feed))!!.groupValues[1]
                buildJsonObject { put("value", n); put("text", content) }
            }))
            put("basic", JsonArray(BASIC.map { header ->
                val parsed = ReadingApps.basic(header)
                buildJsonObject {
                    put("header", header)
                    put("login", parsed?.first?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("secret", parsed?.second?.let { JsonPrimitive(it) } ?: JsonNull)
                }
            }))
            put("served", JsonArray(served()))
        }
        val bytes = (render(vectors, "") + "\n").encodeToByteArray()
        if (write) {
            Files.createDirectories(file.parent)
            Files.write(file, bytes)
        }
        assertTrue(Files.exists(file) && Files.readAllBytes(file).contentEquals(bytes),
            "tests/fixtures/opds/vectors.json is not what Kotlin answers now: run this test with -Pwordperch.test.writeOpdsVectors=true")
    }

    // ---- Rendered ----

    private class Nav(val id: String, val title: String, val about: String, val target: String, val kind: String, val rel: String, val cover: String?)

    private class Case(val name: String, val base: String, val path: String, val id: String, val title: String, val kind: String,
                       val links: List<Triple<String, String, String?>> = emptyList(), val navigation: List<Nav> = emptyList(),
                       val books: List<ShelfBook> = emptyList())

    private fun feeds(): List<JsonObject> = CASES.map { case ->
        val feed = Opds.Feed(case.base, case.path, case.id, case.title, case.kind, now)
        feed.links += case.links
        with(Opds) {
            for (n in case.navigation) feed.navigation(n.id, n.title, n.about, n.target, n.kind, n.rel, n.cover)
            for (b in case.books) feed.book(b)
        }
        buildJsonObject {
            put("name", case.name); put("base", case.base); put("path", case.path); put("id", case.id)
            put("title", case.title); put("kind", case.kind); put("now", now.toEpochMilli())
            putJsonArray("links") { for ((rel, href, type) in case.links) add(buildJsonArray { add(JsonPrimitive(rel)); add(JsonPrimitive(href)); add(type?.let { JsonPrimitive(it) } ?: JsonNull) }) }
            putJsonArray("navigation") {
                for (n in case.navigation) add(buildJsonObject {
                    put("id", n.id); put("title", n.title); put("about", n.about); put("target", n.target); put("kind", n.kind)
                    put("rel", n.rel); put("cover", n.cover?.let { JsonPrimitive(it) } ?: JsonNull)
                })
            }
            putJsonArray("books") {
                for (b in case.books) add(buildJsonObject {
                    put("id", b.id); put("title", b.title); put("library", b.library)
                    put("author", b.author?.let { JsonPrimitive(it) } ?: JsonNull); put("series", b.series?.let { JsonPrimitive(it) } ?: JsonNull)
                    put("number", b.number?.let { JsonPrimitive(it) } ?: JsonNull); put("year", b.year?.let { JsonPrimitive(it) } ?: JsonNull)
                })
            }
            put("xml", Opds.render(feed))
        }
    }

    // ---- Served ----

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OpdsKavita)

    private fun world(root: Path): World {
        val kavita = OpdsKavita()
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            val sealed = cipher.encrypt("1".encodeToByteArray(), "${source.id}/alice/1".encodeToByteArray())
            db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES('alice',?,'1','Alice',?,1)").use {
                it.setString(1, source.id); it.setBytes(2, sealed); it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,'alice',4000000000)").use { it.setBytes(1, verifier(SESSION)); it.executeUpdate() }
        }
        // Two books a page, so the shelves have a next page.
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 2, null).also { it.load() }
        return World(store, setup, kavita)
    }

    private fun served(): List<JsonObject> {
        val records = mutableListOf<JsonObject>()
        testApplication {
            val root = directory.root.toPath()
            val world = world(root)
            application { wordperch(world.store, WebConfig(setOf(ORIGIN), "/app", root), world.setup) }
            try {
                val made = Json.parseToJsonElement(client.post("/app/api/v2/me/reading-apps") {
                    header(HttpHeaders.Cookie, "$readerCookie=$SESSION"); header(HttpHeaders.Origin, ORIGIN)
                    contentType(ContentType.Application.Json); setBody("""{"label":"Vectors"}""")
                }.bodyAsText()).jsonObject
                val login = made["password"]!!.jsonObject["login"]!!.jsonPrimitive.content
                val auth = basic(login, made["secret"]!!.jsonPrimitive.content)
                synced(auth)
                val ids = Ids()
                suspend fun record(path: String, who: String? = auth, follow: Boolean = false) {
                    val response = (if (follow) client else createClient { followRedirects = false }).get("/app/opds/$path") {
                        if (who != null) header(HttpHeaders.Authorization, who)
                    }
                    records += served(ids.mask(path), who?.let { if (it == auth) "app password" else it } ?: "none", response, ids)
                }
                for (path in listOf("", "reading", "recent", "series", "series/1", "authors", "authors/1", "search?q=lantern",
                    "search?q=", "search?q=%20%20", "search.xml")) record(path)
                record("recent?cursor=" + nextCursor(auth))
                val book = Regex("href=\"/app/opds/books/([^/\"]+)/file\"").find(
                    client.get("/app/opds/recent") { header(HttpHeaders.Authorization, auth) }.bodyAsText())!!.groupValues[1]
                record("books/$book/cover")
                record("books/$book/file")
                for (path in listOf("recent?cursor=" + "x".repeat(201), "recent?cursor=nonsense", "series/999", "authors/999",
                    "search?q=" + "x".repeat(101), "books/unknown/cover", "books/unknown/file")) record(path)
                record("", who = null)
                record("", who = basic("wp-aaaaaaaaaa", "aaaaa-aaaaa-aaaaa-aaaaa-aaaaa"))
                records += served("", "the right login with a wrong password", client.get("/app/opds/") {
                    header(HttpHeaders.Authorization, basic(login, "aaaaa-aaaaa-aaaaa-aaaaa-aaaaa"))
                }, ids)
                record("", who = "Basic ???")
                record("", who = "Bearer " + "c".repeat(43))
                // `/opds` without its slash moves to the feed, signed in or not.
                for (who in listOf(auth, null)) {
                    val response = createClient { followRedirects = false }.get("/app/opds") { if (who != null) header(HttpHeaders.Authorization, who) }
                    records += served("(no slash)", if (who == null) "none" else "app password", response, ids)
                }
            } finally {
                world.setup.active?.close(); world.kavita.close()
            }
        }
        return records
    }

    private fun basic(login: String, secret: String) = "Basic " + Base64.getEncoder().encodeToString("$login:$secret".encodeToByteArray())

    /** The catalog syncs in the background after the first request; wait until it lists all five of Alice's books. */
    private suspend fun ApplicationTestBuilder.synced(auth: String) {
        repeat(150) {
            val recent = client.get("/app/opds/recent") { header(HttpHeaders.Authorization, auth) }.bodyAsText()
            val series = client.get("/app/opds/series") { header(HttpHeaders.Authorization, auth) }.bodyAsText()
            val books = Regex("<entry>").findAll(recent).count()
            if (books >= 2 && "next" in recent && "<entry>" in series) return
            delay(100)
        }
        error("the catalog did not sync")
    }

    private suspend fun ApplicationTestBuilder.nextCursor(auth: String): String {
        val recent = client.get("/app/opds/recent") { header(HttpHeaders.Authorization, auth) }.bodyAsText()
        return Regex("rel=\"next\" href=\"/app/opds/recent\\?cursor=([^\"]+)\"").find(recent)!!.groupValues[1]
    }

    /** The catalogue's book IDs are random: each is numbered in the order it first appears. */
    private class Ids {
        private val seen = mutableMapOf<String, Int>()
        fun mask(text: String): String = UUID.replace(text) { "<id" + seen.getOrPut(it.value) { seen.size + 1 } + ">" }
    }

    private suspend fun served(path: String, who: String, response: HttpResponse, ids: Ids): JsonObject {
        // A writer's cover is their book with the least ID, so which book it is varies from run to run.
        val text = response.bodyAsText().let { if (path == "authors") it.replace(Regex("books/[0-9a-f-]{36}/cover"), "books/*/cover") else it }
        val body = cursors(ids.mask(text)).replace(Regex("<updated>[^<]*</updated>"), "<updated>*</updated>")
        return buildJsonObject {
            put("path", cursors(path))
            put("authorization", who)
            put("status", response.status.value)
            putJsonArray("headers") {
                for (name in HEADERS) for (value in response.headers.getAll(name).orEmpty())
                    add(buildJsonArray { add(JsonPrimitive(name.lowercase())); add(JsonPrimitive(if (name == HttpHeaders.ETag) "*" else value)) })
            }
            // A cover's bytes are the stand-in's, and a download's EPUB is rebuilt with new times on each request.
            val type = response.headers[HttpHeaders.ContentType].orEmpty()
            put("body", if (type.startsWith("image/") || type.startsWith(Opds.EPUB)) "*" else body)
        }
    }

    /** A sealed page cursor is new on every request. */
    private fun cursors(text: String) = text.replace(Regex("cursor=[A-Za-z0-9_%-]{24,}"), "cursor=*")

    /** Objects indented, arrays one compact element per line: readable diffs. */
    private fun render(element: JsonElement, indent: String): String = when (element) {
        is JsonObject -> if (element.isEmpty()) "{}" else element.entries.joinToString(",\n", "{\n", "\n$indent}") { (key, value) ->
            "$indent  ${JsonPrimitive(key)}: ${render(value, "$indent  ")}"
        }
        is JsonArray -> if (element.isEmpty()) "[]" else element.joinToString(",\n", "[\n", "\n$indent]") { "$indent  " + Json.encodeToString(JsonElement.serializer(), it) }
        else -> Json.encodeToString(JsonElement.serializer(), element)
    }

    private companion object {
        const val ORIGIN = "https://books.test"
        val SESSION = "a".repeat(43)
        val UUID = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
        val HEADERS = listOf(HttpHeaders.ContentType, HttpHeaders.CacheControl, "X-Content-Type-Options", HttpHeaders.WWWAuthenticate,
            HttpHeaders.Location, HttpHeaders.ContentDisposition, HttpHeaders.ETag, "X-RateLimit-Limit")

        const val MARKUP = "Tom & Jerry <b>\"quoted\"</b> 'single' > done ]]> &amp; &#x41;"
        const val CONTROL = "a\u0000b\u0001c\u0008d\te\nf\u000Bg\u000Ch\ri\u001Fj\u007Fk\u0085l￾m￿n�o"
        const val UNICODE = "Les Misérables · 吾輩は猫である · ספר · 📚🧭 · é · a b‍c"

        val CASES = listOf(
            Case("empty acquisition feed", "", "recent", "urn:wordperch:opds:recent", "Recently added", Opds.ACQUISITION,
                links = listOf(Triple("up", "/opds/", Opds.NAVIGATION))),
            Case("root navigation", "/app", "", "urn:wordperch:opds:root", "WordPerch", Opds.NAVIGATION, navigation = listOf(
                Nav("urn:wordperch:opds:reading", "Continue reading", "Books you're reading", "reading", Opds.ACQUISITION, "subsection", null),
                Nav("urn:wordperch:opds:recent", "Recently added", "The newest books in your libraries", "recent", Opds.ACQUISITION, "http://opds-spec.org/sort/new", null),
                Nav("urn:wordperch:opds:series", "Series", "Every series you can read", "series", Opds.NAVIGATION, "subsection", null))),
            Case("a page with a next link", "/app", "recent", "urn:wordperch:opds:recent", "Recently added", Opds.ACQUISITION,
                links = listOf(Triple("up", "/app/opds/", Opds.NAVIGATION), Triple("next", "/app/opds/recent?cursor=" + Opds.segment("AbC-_x+y/z="), Opds.ACQUISITION)),
                books = listOf(
                    ShelfBook("0f8fad5b-d9cb-469f-a165-70867728950e", "The River Gate", "Stories", "Ada Marlow", series = "The Lantern Road", number = 2.0, year = 2001),
                    ShelfBook("book 2/3", "Mara's Key", "", null, series = null, number = 4.5, year = null))),
            Case("markup in every field", "", "search?q=" + Opds.segment("a&b<c>"), "urn:wordperch:opds:search:" + Opds.segment("a&b<c>"), "Search: $MARKUP", Opds.ACQUISITION,
                links = listOf(Triple("x\"&<>'", "/opds/a&b<c>\"d'e", "type \"&<>'")),
                navigation = listOf(Nav("urn:x:" + MARKUP, MARKUP, MARKUP, "series/" + Opds.segment(MARKUP), Opds.ACQUISITION, "subsection", MARKUP)),
                books = listOf(ShelfBook(MARKUP, MARKUP, MARKUP, MARKUP, series = MARKUP, number = 1.0, year = -44))),
            Case("control characters", "", "series", "urn:wordperch:opds:series", CONTROL, Opds.NAVIGATION,
                links = listOf(Triple("tab\there", "line\nbreak\rreturn", null)),
                navigation = listOf(Nav(CONTROL, CONTROL, CONTROL, "authors", Opds.ACQUISITION, "subsection", CONTROL)),
                books = listOf(ShelfBook(CONTROL, CONTROL, CONTROL, CONTROL, series = CONTROL, year = 0))),
            Case("unicode", "/bücher", "authors/" + Opds.segment(UNICODE), "urn:wordperch:opds:author:" + Opds.segment(UNICODE), UNICODE, Opds.ACQUISITION,
                navigation = listOf(Nav("urn:wordperch:author:" + Opds.segment(UNICODE), UNICODE, "3 books · 1 series", "authors/" + Opds.segment(UNICODE), Opds.ACQUISITION, "subsection", UNICODE)),
                books = listOf(ShelfBook(UNICODE, UNICODE, UNICODE, UNICODE, series = UNICODE, number = 0.5, year = 1862))),
            Case("empty strings", "", "", "", "", Opds.NAVIGATION,
                navigation = listOf(Nav("", "", "", "", "", "", "")),
                books = listOf(ShelfBook("", "", "", "", series = "", number = 0.0, year = 2000))),
        )

        val SEGMENTS = listOf("", "abc", "AZaz09", "a b", "a+b", "~", "*", ".", "-", "_", "!'()", "a/b", "%", "?&=#", ":;@,$",
            "[]{}|\\^`\"<>", "é", "日本", "📚", "é", "\u0000\u001F\u007F", "550e8400-e29b-41d4-a716-446655440000", "42")

        val TITLES = listOf("Mara's Key", "The River Gate", "plain", "", "...", " . ", "a/b\\c:d*e?f\"g<h>i|j", "Hello, World (2nd ed.)",
            "tab\tand\nnewline", "Les Misérables", "吾輩は猫である", "📚 Books", "x".repeat(130), "  spaced  ", "a;b=c@d",
            "under_score-dash", "Ünïcödé", "é")

        val NUMBERS = listOf(0.0, 1.0, 2.5, 3.0, -1.0, 0.1, 1e7, 1.0e-5, 123456789.0, 1.5e300, 9.007199254740993E15)

        val BASIC = listOf(null, "", "Basic", "Basic ", "basic d3AtYWJjZGVmZ2hqazphYmNkZS1mZ2hqay1tbnBxci1zdHV2dy14eXoyMw==",
            "Basic d3AtYWJjZGVmZ2hqazphYmNkZS1mZ2hqay1tbnBxci1zdHV2dy14eXoyMw==",
            "BASIC   d3AtYWJjZGVmZ2hqazphYmNkZS1mZ2hqay1tbnBxci1zdHV2dy14eXoyMw  ",
            "Basic " + Base64.getEncoder().encodeToString(" WP-ABCDEFGHJK : ABCDE-FGHJK-MNPQR-STUVW-XYZ23 ".encodeToByteArray()),
            "Basic " + Base64.getEncoder().encodeToString("wp-abcdefghjk".encodeToByteArray()),
            "Basic " + Base64.getEncoder().encodeToString("wp-abcdefghjk:abcde-fghjk-mnpqr-stuvw-xyz2".encodeToByteArray()),
            "Basic " + Base64.getEncoder().encodeToString("wp-abcdefghio:abcde-fghjk-mnpqr-stuvw-xyz23".encodeToByteArray()),
            "Basic " + Base64.getEncoder().encodeToString("wp-abcdefghjk:abcde-fghjk-mnpqr-stuvw-xyz23:extra".encodeToByteArray()),
            "Basic " + Base64.getEncoder().encodeToString("wp-Kabcdefghj:abcde-fghjk-mnpqr-stuvw-xyz23".encodeToByteArray()),
            "Basic " + Base64.getEncoder().encodeToString(byteArrayOf(0x77, 0x70, 0x2d, 0xff.toByte(), 0x3a)),
            "Basic ???", "Basic d3A=x", "Basic d3A", "Basic d3", "Basic d", "Bearer abc", "Basic " + "A".repeat(294),
            "Basic " + "A".repeat(295))
    }
}
