package wordperch.server

import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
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
import io.ktor.server.testing.testApplication
import java.nio.file.Path
import java.time.LocalDate
import java.time.ZoneOffset
import java.time.temporal.ChronoUnit
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.boolean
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

/**
 * Owned, read and missing volumes in a series (#136). Alice sees the Stories library, which holds The Tide Atlas:
 * books 1, 2, 4 and an interlude numbered 2.5, listed out of order, in a series whose metadata expects 6. Bob sees only
 * the Archive. Every name here is made up.
 */
class SeriesVolumesTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)
    private val aliceId = "aaaaaaaa-0000-4000-8000-000000000001"
    private val bobId = "bbbbbbbb-0000-4000-8000-000000000002"

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OfflineKavita)

    private val tide = OfflineKavita.Series(5, 1, "The Tide Atlas", listOf(
        OfflineKavita.Book(51, "Tide One", 1), OfflineKavita.Book(52, "Tide Two", 2),
        OfflineKavita.Book(54, "Tide Four", 4), OfflineKavita.Book(53, "Tide Interlude", null, 2.5),
    ))

    private fun world(root: Path): World {
        val kavita = OfflineKavita(listOf(tide)).also { it.totals[5] = 6 }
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

    private fun scenario(test: suspend ApplicationTestBuilder.(World) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val world = world(root)
        application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
        try { test(world) } finally { world.setup.active?.close(); world.kavita.close() }
    }

    private suspend fun ApplicationTestBuilder.get(session: String, path: String): HttpResponse =
        client.get("/app/api/v2/$path") { header(HttpHeaders.Cookie, "$readerCookie=$session") }

    private suspend fun ApplicationTestBuilder.put(session: String, path: String, body: String): HttpResponse =
        client.put("/app/api/v2/$path") {
            header(HttpHeaders.Cookie, "$readerCookie=$session"); header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json); setBody(body)
        }

    private suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject

    /** The reader's books by title, once the catalog has read each book of each series. */
    private suspend fun ApplicationTestBuilder.books(session: String, count: Int): Map<String, JsonObject> {
        repeat(100) {
            val response = get(session, "books")
            if (response.status == HttpStatusCode.OK) {
                val books = json(response)["books"]!!.jsonArray.map { it.jsonObject }
                if (books.size == count) return books.associateBy { it["title"]!!.jsonPrimitive.content }
            }
            delay(100)
        }
        error("The catalog never listed $count books")
    }

    /**
     * [path] once the reader's catalog is ready. The book list answers while the first sync is still running, but a
     * series and next-issue answer 503 catalog_not_ready until it finishes, which on a busy machine can be a moment later.
     */
    private suspend fun ApplicationTestBuilder.settled(session: String, path: String): HttpResponse {
        repeat(100) {
            val response = get(session, path)
            if (response.status != HttpStatusCode.ServiceUnavailable) return response
            delay(100)
        }
        error("$path never stopped answering 503")
    }

    private suspend fun ApplicationTestBuilder.series(session: String, id: String): JsonObject {
        val response = settled(session, "series/$id")
        assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
        return json(response)
    }

    private fun JsonObject.missing() = this["missing"]?.jsonArray?.map { it.jsonPrimitive.int }.orEmpty()

    private suspend fun ApplicationTestBuilder.next(session: String, book: String): Pair<String?, List<Int>> {
        val response = settled(session, "books/$book/next-issue")
        assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
        val body = json(response)
        val next = (body["book"] as? JsonObject)?.get("title")?.jsonPrimitive?.content
        return next to body["skipped"]?.jsonArray?.map { it.jsonPrimitive.int }.orEmpty()
    }

    @Test
    fun aSeriesListsItsVolumesByNumberWithTheOnesTheLibraryLacks() = scenario { world ->
        val books = books(alice, 8)
        val seriesId = books.getValue("Tide One")["seriesId"]!!.jsonPrimitive.content
        // List pages read series metadata for writers too; count only what opening the series asks for.
        val before = world.kavita.metadataReads.get()
        val detail = series(alice, seriesId)
        // 1, 2, 2.5, 4 by number, though the library lists the interlude last.
        assertEquals(listOf("Tide One", "Tide Two", "Tide Interlude", "Tide Four"),
            detail["books"]!!.jsonArray.map { it.jsonObject["title"]!!.jsonPrimitive.content })
        // Gaps in the whole numbers, and 5 and 6 from the series' expected count; 2.5 implies no other fraction.
        assertEquals(listOf(3, 5, 6), detail.missing())
        assertEquals(before + 1, world.kavita.metadataReads.get())
        // The count is kept: the next visit doesn't ask the library again.
        assertEquals(listOf(3, 5, 6), series(alice, seriesId).missing())
        assertEquals(before + 1, world.kavita.metadataReads.get())

        // Bob's libraries don't hold the series, so it isn't there for him at all.
        books(bob, 1)
        assertEquals(HttpStatusCode.NotFound, settled(bob, "series/$seriesId").status)
    }

    @Test
    fun withoutTheSeriesCountOnlyTheGapsAreMissing() = scenario { world ->
        world.kavita.metadataFails = true
        val seriesId = books(alice, 8).getValue("Tide One")["seriesId"]!!.jsonPrimitive.content
        // The page still opens, with the gap its own numbering shows, and asks again next time.
        assertEquals(listOf(3), series(alice, seriesId).missing())
        world.kavita.metadataFails = false
        assertEquals(listOf(3, 5, 6), series(alice, seriesId).missing())
    }

    @Test
    fun readingOnSaysWhichVolumesItSkipsUnlessTheReaderHidesThem() = scenario { _ ->
        val listed = books(alice, 8)
        val books = listed.mapValues { it.value["id"]!!.jsonPrimitive.content }
        val seriesId = listed.getValue("Tide One")["seriesId"]!!.jsonPrimitive.content
        assertEquals("Tide Interlude" to emptyList<Int>(), next(alice, books.getValue("Tide Two")))
        assertEquals("Tide Four" to listOf(3), next(alice, books.getValue("Tide Interlude")))
        assertEquals(null to emptyList<Int>(), next(alice, books.getValue("Tide Four")))

        // Hiding missing volumes is the reader's own setting, and every place that names them follows it.
        val hidden = put(alice, "me/preferences", """{"values":{"library.missingVolumes":"hide"}}""")
        assertEquals(HttpStatusCode.OK, hidden.status, hidden.bodyAsText())
        assertEquals("hide", json(hidden)["values"]!!.jsonObject["library.missingVolumes"]!!.jsonPrimitive.content)
        assertEquals(emptyList(), series(alice, seriesId).missing())
        assertEquals("Tide Four" to emptyList<Int>(), next(alice, books.getValue("Tide Interlude")))
        // Bob's setting is his own.
        assertEquals("show", json(get(bob, "me/preferences"))["values"]!!.jsonObject["library.missingVolumes"]!!.jsonPrimitive.content)
        assertEquals(HttpStatusCode.UnprocessableEntity, put(alice, "me/preferences", """{"values":{"library.missingVolumes":"maybe"}}""").status)
    }
}
