package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.parameter
import io.ktor.client.request.post
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.runTestApplication
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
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
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A large library's shelf and search stay right (#77): a generated stand-in Kavita, paged through in every order while
 * books arrive and leave, and searched by two readers who may see different books. Every title and name is made up.
 */
class LargeLibraryShelfTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)
    private val aliceId = "aaaaaaaa-0000-4000-8000-000000000001"
    private val bobId = "bbbbbbbb-0000-4000-8000-000000000002"

    private class World(val store: Store, val setup: LibrarySetup)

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
        return World(store, LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() })
    }

    private fun scenario(books: Int, test: suspend ApplicationTestBuilder.(World, LargeLibrary) -> Unit) = LargeLibrary(books, seed = 7).use { kavita ->
        runBlocking { runTestApplication {
            val root = directory.root.toPath()
            val world = world(root, kavita)
            application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
            try { test(world, kavita) } finally { world.setup.active?.close() }
        } }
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

    private fun finishedAt(world: World, principal: String): Long? = world.store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT finished_at FROM catalog_sync WHERE principal_id=?").use { st ->
            st.setString(1, principal); st.executeQuery().use { r -> if (r.next()) r.getLong(1).takeIf { !r.wasNull() } else null }
        }
    }

    /** Waits for the reader's catalog to sync; with [again], first marks the last sync as long ago so another runs. */
    private suspend fun ApplicationTestBuilder.synced(world: World, session: String, principal: String, again: Boolean = false) {
        if (again) world.store.transaction { db ->
            db.prepareStatement("UPDATE catalog_sync SET finished_at=1, started_at=1 WHERE principal_id=?").use { it.setString(1, principal); it.executeUpdate() }
        }
        repeat(600) {
            get(session, "books")
            if ((finishedAt(world, principal) ?: 0) > 1) return
            delay(100)
        }
        error("The catalog never finished syncing")
    }

    private fun ids(page: JsonObject) = page["books"]!!.jsonArray.map { it.jsonObject["id"]!!.jsonPrimitive.content }
    private fun titles(page: JsonObject) = page["books"]!!.jsonArray.map { it.jsonObject["title"]!!.jsonPrimitive.content }
    private fun next(page: JsonObject) = page["nextCursor"]?.jsonPrimitive?.takeIf { it.isString }?.content

    /** Every page of the shelf in [sort], following each cursor to the end. */
    private suspend fun ApplicationTestBuilder.walk(session: String, sort: String, status: String = "all"): List<String> {
        val seen = ArrayList<String>()
        var cursor: String? = null
        do {
            val page = ok(get(session, "books", *listOfNotNull("sort" to sort, "status" to status, cursor?.let { "cursor" to it }).toTypedArray()))
            seen += ids(page)
            cursor = next(page)
        } while (cursor != null)
        return seen
    }

    @Test
    fun everyOrderPagesThroughEveryBookOnce() = scenario(1500) { world, kavita ->
        synced(world, alice, aliceId)
        val total = ok(get(alice, "books"))["total"]!!.jsonPrimitive.int
        assertEquals(kavita.bookCount, total)
        for (sort in listOf("added", "title", "author")) {
            val seen = walk(alice, sort)
            assertEquals(seen.size, seen.toSet().size, "$sort: no book twice")
            assertEquals(total, seen.size, "$sort: every book")
        }
        // Long and multilingual titles sort and page like any other.
        val byTitle = walk(alice, "title")
        assertEquals(byTitle, walk(alice, "title"), "the same order every time")
    }

    @Test
    fun booksAddedOrRemovedWhilePagingNeitherRepeatNorSkipTheRest() = scenario(1500) { world, kavita ->
        synced(world, alice, aliceId)
        val before = walk(alice, "title")
        // Three pages in, the library changes: a series leaves, and others gain a book.
        var cursor: String? = null
        val shown = ArrayList<String>()
        repeat(3) {
            val page = ok(get(alice, "books", *listOfNotNull("sort" to "title", cursor?.let { "cursor" to it }).toTypedArray()))
            shown += ids(page); cursor = next(page)
        }
        val gone = kavita.series.filter { s -> s.books.size == 1 }.map { it.id }.let { listOf(it[3], it[it.size / 2], it.last()) }
        kavita.hidden += gone
        kavita.addBooks(kavita.series.filter { it.books.size > 2 }.take(4).map { it.id }, "2027-02-01T00:00:00")
        synced(world, alice, aliceId, again = true)
        val rest = ArrayList<String>()
        while (cursor != null) {
            val page = ok(get(alice, "books", "sort" to "title", "cursor" to cursor!!))
            rest += ids(page); cursor = next(page)
        }
        val after = walk(alice, "title")
        assertTrue(rest.none { it in shown }, "No book shown before the change is shown again")
        // Every book still in the library that comes after the last one shown is shown once.
        val last = after.indexOf(shown.last()).takeIf { it >= 0 } ?: error("The last book shown is still in the library")
        assertEquals(after.drop(last + 1), rest)
        assertTrue(after.size != before.size, "The change reached the catalog")
    }

    private fun found(body: JsonObject, key: String = "books", field: String = "title") =
        body[key]!!.jsonArray.map { it.jsonObject[field]!!.jsonPrimitive.content }

    private fun plain(text: String) = java.text.Normalizer.normalize(text, java.text.Normalizer.Form.NFD).replace(Regex("\\p{Mn}+"), "").lowercase()

    @Test
    fun searchFindsTitlesSeriesAndWritersAndShowsEachReaderOnlyTheirBooks() = scenario(1500) { world, kavita ->
        synced(world, alice, aliceId)
        synced(world, bob, bobId)
        fun unique(s: LargeLibrary.Series) = kavita.series.count { it.name == s.name } == 1
        // A series in the Archive, which only Alice's account can see.
        val archived = kavita.series.first { it.library == 2 && it.books.size > 1 && unique(it) && it.books.all { b -> b.age == 0 } }
        assertTrue(found(ok(get(alice, "search", "query" to archived.name))).any { it.startsWith(archived.name) }, "Alice finds the Archive's books")
        assertTrue(archived.name in found(ok(get(alice, "search", "query" to archived.name)), "series", "name"), "Alice finds the Archive's series")
        val forBob = ok(get(bob, "search", "query" to archived.name))
        assertTrue(found(forBob).none { it.startsWith(archived.name) }, "Bob never sees the Archive's books")
        assertTrue(archived.name !in found(forBob, "series", "name"), "or its series")

        // A book rated above Bob's limit stays out of his results; Alice sees it.
        val mature = kavita.series.first { s -> s.library == 1 && s.books.size == 1 && s.books.single().age == LargeLibrary.MATURE && unique(s) }
        assertTrue(mature.name in found(ok(get(alice, "search", "query" to mature.name))))
        assertTrue(mature.name !in found(ok(get(bob, "search", "query" to mature.name))), "Bob's age limit hides the book")

        // A writer by the start of their name, accents aside: "zoe" finds every Zoë.
        val authors = found(ok(get(alice, "search", "query" to "zoe")), "authors", "name")
        assertTrue(authors.isNotEmpty() && authors.all { a -> plain(a).split(' ', '-').any { it.startsWith("zoe") } }, authors.toString())
        assertTrue(found(ok(get(alice, "search", "query" to "harbor"))).isNotEmpty(), "A word from a title finds books")

        // A cursor is the reader's own: Bob can't continue Alice's shelf.
        val cursor = next(ok(get(alice, "books")))!!
        assertTrue(get(bob, "books", "cursor" to cursor).status.value in 400..499, "Bob can't use Alice's cursor")
    }

    private suspend fun ApplicationTestBuilder.prepare(session: String, book: String): String =
        ok(client.post("/app/api/v2/books/$book/prepare") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
        })["editionId"]!!.jsonPrimitive.content

    @Test
    fun aReopenedBookUsesItsCopyUntilItsSeriesChanges() = scenario(600) { world, kavita ->
        synced(world, alice, aliceId)
        val book = ids(ok(get(alice, "books", "sort" to "title"))).first()
        val series = world.store.dataSource.connection.use { db ->
            db.prepareStatement("SELECT upstream_series FROM catalog_book WHERE book_id=?").use { st ->
                st.setString(1, book); st.executeQuery().use { r -> r.next(); r.getString(1).toInt() }
            }
        }
        val first = prepare(alice, book)
        val fetched = kavita.downloads.get()
        assertEquals(first, prepare(alice, book), "Opening it again uses the copy prepared")
        assertEquals(first, prepare(alice, book))
        // The opens don't wait for the file: at most one check of it with the library runs behind them.
        delay(1_000)
        assertTrue(kavita.downloads.get() <= fetched + 1, "without fetching its file on every open")
        // Kavita finds a newer file. A check behind a later open notices it before the catalog's next refresh does,
        // as a forced rescan must show within the household check's 40 seconds.
        kavita.revise(series, "2027-04-01T00:00:00")
        var second = prepare(alice, book)
        val until = System.nanoTime() + 30_000_000_000L
        while (second == first && System.nanoTime() < until) { delay(500); second = prepare(alice, book) }
        assertTrue(second != first, "The newer file is fetched and prepared")
        assertEquals(second, prepare(alice, book), "and that copy is used from then on")
    }

    @Test
    fun searchFollowsTheLibraryAsItChanges() = scenario(600) { world, kavita ->
        synced(world, alice, aliceId)
        // A series of several books, since the Series results list only those; a book that is a whole series stands for it.
        val renamedSeries = kavita.series.first { it.books.size in 2..4 && it.library == 1 && it.books.all { b -> b.age == 0 } }
        val other = kavita.series.last { it.books.size == 1 && it.library == 1 }
        val titles = renamedSeries.books.map { it.title }
        kavita.rename(renamedSeries.id, "Quillon Varnadine", "2027-03-01T00:00:00")
        kavita.hidden += other.id
        kavita.addBooks(listOf(kavita.series.first { it.books.size > 4 && it.library == 1 && it.books.all { b -> b.age == 0 } }.id), "2027-03-01T00:00:00")
        synced(world, alice, aliceId, again = true)
        val renamed = ok(get(alice, "search", "query" to "varnad"))
        assertEquals(listOf("Quillon Varnadine"), found(renamed, "series", "name"), "A renamed series is found by its new name")
        assertEquals(titles.sorted(), found(renamed).sorted(), "and so are its books, through their series")
        assertTrue(found(ok(get(alice, "search", "query" to "new edition"))).any { it.endsWith("(new edition)") }, "A new book is found")
        if (kavita.series.count { it.name == other.name } == 1)
            assertTrue(found(ok(get(alice, "search", "query" to other.name))).none { it == other.name }, "A book the library no longer has is not found")
    }
}
