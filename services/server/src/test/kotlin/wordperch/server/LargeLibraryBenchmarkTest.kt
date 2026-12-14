package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.request.put
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.runTestApplication
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import java.nio.file.Path
import java.util.UUID
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * Keeps a large library quick (#77): a generated 20,000-book stand-in Kavita, synced once, then Home, catalog pages,
 * search and resuming a book each timed over many requests. The test fails when any path's p95 goes over its budget.
 * The times are the server's: requests run in process, and the stand-in Kavita answers over loopback.
 */
class LargeLibraryBenchmarkTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)
    private val aliceId = "aaaaaaaa-0000-4000-8000-000000000001"
    private val bobId = "bbbbbbbb-0000-4000-8000-000000000002"

    private class World(val store: Store, val setup: LibrarySetup, val kavita: LargeLibrary)

    private fun world(root: Path, kavita: LargeLibrary): World {
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            for ((index, user) in listOf(aliceId, bobId).withIndex()) {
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
        return World(store, setup, kavita)
    }

    private suspend fun ApplicationTestBuilder.get(session: String, path: String, vararg query: Pair<String, String>): HttpResponse =
        client.get("/app/api/v2/$path") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            for ((k, v) in query) parameter(k, v)
        }

    private suspend fun ok(response: HttpResponse): JsonObject {
        val text = response.bodyAsText()
        assertEquals(HttpStatusCode.OK, response.status, text.take(300))
        return Json.parseToJsonElement(text).jsonObject
    }

    private suspend fun ApplicationTestBuilder.prepare(session: String, book: String): String {
        val response = client.post("/app/api/v2/books/$book/prepare") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
        }
        return ok(response)["editionId"]!!.jsonPrimitive.content
    }

    private suspend fun ApplicationTestBuilder.saveProgress(session: String, edition: String, offset: Int) {
        val response = client.put("/app/api/v2/editions/$edition/progress") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
            header("Idempotency-Key", UUID.randomUUID().toString())
            header("WordPerch-Reader", aliceId)
            header(HttpHeaders.IfNoneMatch, "*")
            contentType(ContentType.Application.Json)
            setBody("""{"href":"a.xhtml","offset":$offset}""")
        }
        assertTrue(response.status.value in 200..299, response.bodyAsText())
    }

    private fun finishedAt(world: World, principal: String): Long? = world.store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT finished_at FROM catalog_sync WHERE principal_id=?").use { st ->
            st.setString(1, principal); st.executeQuery().use { r -> if (r.next()) r.getLong(1).takeIf { !r.wasNull() } else null }
        }
    }

    /** Asks for the shelf until the reader's catalog sync has finished, and returns how long it took. */
    private suspend fun ApplicationTestBuilder.synced(world: World, session: String, principal: String, after: Long = 0): Long {
        val start = System.nanoTime()
        repeat(1200) {
            get(session, "books")
            val done = finishedAt(world, principal)
            if (done != null && done >= after) return (System.nanoTime() - start) / 1_000_000
            delay(250)
        }
        error("The catalog never finished syncing")
    }

    private class Timing(val path: String, val budget: Long) {
        val samples = ArrayList<Long>()
        fun p(q: Double) = samples.sorted().let { it[((it.size - 1) * q).toInt()] }
    }

    private suspend fun Timing.time(block: suspend () -> Unit) {
        val start = System.nanoTime()
        block()
        samples += (System.nanoTime() - start) / 1_000_000
    }

    @Test
    fun aLargeLibraryStaysWithinItsBudgets() = LargeLibrary().use { kavita ->
        // Real time, not the test dispatcher's one-minute limit: syncing 20,000 books takes a while.
        runBlocking { runTestApplication {
            val root = directory.root.toPath()
            val world = world(root, kavita)
            application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
            try {
                val syncMs = synced(world, alice, aliceId)
                val all = ok(get(alice, "books"))
                assertEquals(kavita.bookCount, all["total"]!!.jsonPrimitive.int, "Every generated book is listed")

                // Alice is partway through a few books, so Home has a Continue reading row and resuming has a place.
                val opened = all["books"]!!.jsonArray.take(4).map { it.jsonObject["id"]!!.jsonPrimitive.content }
                val editions = opened.associateWith { prepare(alice, it) }
                editions.values.forEachIndexed { i, edition -> saveProgress(alice, edition, 40 + i) }

                // A library scan adds books to a few series: the next sync reads only those series again.
                val changed = kavita.series.takeLast(25).map { it.id }
                kavita.addBooks(changed, "2027-01-01T00:00:00")
                kavita.detailCalls.set(0)
                world.store.transaction { db -> db.prepareStatement("UPDATE catalog_sync SET finished_at=1, started_at=1").use { it.executeUpdate() } }
                val refreshMs = synced(world, alice, aliceId, after = 2)
                assertEquals(changed.size, kavita.detailCalls.get(), "Only the changed series are read again")
                assertEquals(kavita.bookCount, ok(get(alice, "books"))["total"]!!.jsonPrimitive.int)

                val home = Timing("Home", 300)
                val page = Timing("Catalog page", 150)
                val search = Timing("Search", 200)
                val resume = Timing("Resume", 100)
                val writers = kavita.writers.take(400)
                val names = kavita.series.map { it.name }
                val queries = listOf("lantern", "harbor of", "kestrel", "Ночь", "灯台", "Zoë", "ii", "xyzzy", "the") +
                    List(20) { i -> names[(i * 997) % names.size].split(' ').take(2).joinToString(" ") } +
                    List(20) { i -> writers[(i * 31) % writers.size].substringAfter(' ') }

                // Warm the JVM and the caches before timing.
                repeat(5) {
                    ok(get(alice, "home")); ok(get(alice, "books")); ok(get(alice, "search", "query" to queries[it]))
                    prepare(alice, opened.first()); ok(get(alice, "editions/${editions.getValue(opened.first())}/progress"))
                }
                repeat(40) { i ->
                    home.time { ok(get(alice, "home")) }
                    val book = opened[i % opened.size]
                    resume.time { prepare(alice, book); ok(get(alice, "editions/${editions.getValue(book)}/progress")) }
                }
                for (q in queries) search.time { ok(get(alice, "search", "query" to q)) }
                for (sort in listOf("added", "title", "author")) for (status in listOf("all", "unread")) {
                    // First pages, then a run of pages deep into the shelf.
                    var cursor: String? = null
                    repeat(12) {
                        page.time {
                            val body = ok(get(alice, "books", *listOfNotNull("sort" to sort, "status" to status, cursor?.let { "cursor" to it }).toTypedArray()))
                            cursor = body["nextCursor"]?.jsonPrimitive?.content
                        }
                    }
                }
                repeat(5) { page.time { ok(get(alice, "series")) }; page.time { ok(get(alice, "authors")) } }

                val timings = listOf(home, page, search, resume)
                val report = buildString {
                    appendLine("Large library (#77): ${kavita.bookCount} books in ${kavita.series.size} series by ${kavita.writers.size} writers")
                    appendLine("First sync ${syncMs} ms; refresh of ${changed.size} changed series ${refreshMs} ms")
                    for (t in timings) appendLine("%-13s n=%-3d p50=%4d ms  p95=%4d ms  max=%4d ms  budget=%d ms".format(t.path, t.samples.size, t.p(0.5), t.p(0.95), t.samples.max(), t.budget))
                }
                println(report)
                root.resolve("large-library-report.txt").toFile().writeText(report)
                System.getenv("WP_BENCHMARK_REPORT")?.let { java.io.File(it).writeText(report) }
                for (t in timings) assertTrue(t.p(0.95) <= t.budget, "${t.path} p95 ${t.p(0.95)} ms is over its ${t.budget} ms budget\n$report")
            } finally {
                world.setup.active?.close()
            }
        } }
    }
}
