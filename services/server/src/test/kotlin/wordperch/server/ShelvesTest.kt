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
import wordperch.server.library.ReaderArchiveStore
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey

/**
 * Collections and smart shelves (#135). Alice sees the Stories library and Bob only the Archive, through [OfflineKavita]'s
 * synthetic books: The Lantern Road series (a mystery), Mara's Key (a fantasy) and Archive Notes. Every name is made up.
 */
class ShelvesTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)
    private val aliceId = "aaaaaaaa-0000-4000-8000-000000000001"
    private val bobId = "bbbbbbbb-0000-4000-8000-000000000002"

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OfflineKavita)

    private fun world(root: Path): World {
        val kavita = OfflineKavita()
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

    private suspend fun ApplicationTestBuilder.send(session: String, method: String, path: String, body: String? = null): HttpResponse {
        val build: io.ktor.client.request.HttpRequestBuilder.() -> Unit = {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            header(HttpHeaders.Origin, origin)
            if (body != null) { contentType(ContentType.Application.Json); setBody(body) }
        }
        return when (method) {
            "POST" -> client.post("/app/api/v2/$path", build)
            "PUT" -> client.put("/app/api/v2/$path", build)
            "DELETE" -> client.delete("/app/api/v2/$path", build)
            else -> error(method)
        }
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

    private suspend fun ApplicationTestBuilder.create(session: String, body: String): String {
        val response = send(session, "POST", "me/shelves", body)
        assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
        return json(response)["id"]!!.jsonPrimitive.content
    }

    /** The titles on a shelf, in the order the server lists them. */
    private suspend fun ApplicationTestBuilder.titles(session: String, shelf: String, extra: String = ""): List<String> {
        val response = get(session, "books?shelf=$shelf$extra")
        assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
        return json(response)["books"]!!.jsonArray.map { it.jsonObject["title"]!!.jsonPrimitive.content }
    }

    private fun ids(vararg ids: String) = ids.joinToString(",", "[", "]") { "\"$it\"" }

    @Test
    fun aCollectionKeepsItsReadersOrderAndOnlyThatReaderSeesOrChangesIt() = scenario { _ ->
        val shelf = books(alice, 4).mapValues { it.value["id"]!!.jsonPrimitive.content }
        books(bob, 1)
        val evening = create(alice, """{"kind":"collection","name":"Evening","description":"For winding down"}""")
        val added = send(alice, "POST", "me/shelves/$evening/books",
            """{"add":${ids(shelf.getValue("The Last Ferry"), shelf.getValue("Mara's Key"), shelf.getValue("The Lantern Road"))}}""")
        assertEquals(3, json(added)["books"]!!.jsonPrimitive.int)
        assertEquals(listOf("The Last Ferry", "Mara's Key", "The Lantern Road"), titles(alice, evening))

        val reorder = send(alice, "PUT", "me/shelves/$evening/books/order",
            """{"ids":${ids(shelf.getValue("The Lantern Road"), shelf.getValue("The Last Ferry"), shelf.getValue("Mara's Key"))}}""")
        assertEquals(HttpStatusCode.NoContent, reorder.status, reorder.bodyAsText())
        assertEquals(listOf("The Lantern Road", "The Last Ferry", "Mara's Key"), titles(alice, evening))
        // Titles sort without their leading article.
        assertEquals(listOf("The Lantern Road", "The Last Ferry", "Mara's Key"), titles(alice, evening, "&sort=title"))
        // An order that leaves a book out is refused, so none is lost.
        assertEquals(HttpStatusCode.UnprocessableEntity,
            send(alice, "PUT", "me/shelves/$evening/books/order", """{"ids":${ids(shelf.getValue("Mara's Key"))}}""").status)

        val holding = json(get(alice, "me/shelves?book=${shelf.getValue("Mara's Key")}"))["mine"]!!.jsonArray.single().jsonObject
        assertTrue(holding["holds"]!!.jsonPrimitive.boolean)
        send(alice, "POST", "me/shelves/$evening/books", """{"remove":${ids(shelf.getValue("Mara's Key"))}}""")
        assertEquals(listOf("The Lantern Road", "The Last Ferry"), titles(alice, evening))

        // Bob can't see, read or change a collection Alice keeps to herself.
        assertEquals(0, json(get(bob, "me/shelves"))["shared"]?.jsonArray?.size ?: 0)
        assertEquals(HttpStatusCode.NotFound, get(bob, "me/shelves/$evening").status)
        assertEquals(HttpStatusCode.NotFound, get(bob, "books?shelf=$evening").status)
        assertEquals(HttpStatusCode.NotFound, send(bob, "PUT", "me/shelves/$evening", """{"kind":"collection","name":"Mine now"}""").status)
        assertEquals(HttpStatusCode.NotFound, send(bob, "DELETE", "me/shelves/$evening").status)

        // A collection never turns into a smart shelf, and a smart shelf holds no chosen books.
        assertEquals(HttpStatusCode.UnprocessableEntity, send(alice, "PUT", "me/shelves/$evening", """{"kind":"smart","name":"Evening","rules":{"formats":["epub"]}}""").status)
        val smart = create(alice, """{"kind":"smart","name":"Every epub","rules":{"formats":["epub"]}}""")
        assertEquals(HttpStatusCode.UnprocessableEntity, send(alice, "POST", "me/shelves/$smart/books", """{"add":${ids(shelf.getValue("Mara's Key"))}}""").status)

        val order = send(alice, "PUT", "me/shelves/order", """{"ids":${ids(smart, evening)}}""")
        assertEquals(HttpStatusCode.NoContent, order.status, order.bodyAsText())
        assertEquals(listOf("Every epub", "Evening"), json(get(alice, "me/shelves"))["mine"]!!.jsonArray.map { it.jsonObject["name"]!!.jsonPrimitive.content })
        assertEquals(HttpStatusCode.NoContent, send(alice, "DELETE", "me/shelves/$evening").status)
        assertEquals(HttpStatusCode.NotFound, get(alice, "books?shelf=$evening").status)
    }

    @Test
    fun aSharedCollectionIsReadOnlyAndEachReaderSeesOnlyTheBooksTheyMayOpen() = scenario { _ ->
        val stories = books(alice, 4).mapValues { it.value["id"]!!.jsonPrimitive.content }
        val archive = books(bob, 1).getValue("Archive Notes")["id"]!!.jsonPrimitive.content
        val picks = create(alice, """{"kind":"collection","name":"Household picks","shared":true,"home":true}""")
        send(alice, "POST", "me/shelves/$picks/books", """{"add":${ids(stories.getValue("Mara's Key"), archive)}}""")

        val shared = json(get(bob, "me/shelves"))["shared"]!!.jsonArray.single().jsonObject
        assertEquals("Household picks", shared["name"]!!.jsonPrimitive.content)
        assertEquals("Alice", shared["owner"]!!.jsonPrimitive.content)
        // Alice's Home row is hers; Bob's Home has only the rows he chose.
        assertTrue(shared["home"]?.jsonPrimitive?.boolean != true)
        // Each reads it through their own libraries: Bob can't open Mara's Key, Alice can't open Archive Notes.
        assertEquals(listOf("Archive Notes"), titles(bob, picks))
        assertEquals(listOf("Mara's Key"), titles(alice, picks))

        for ((method, path) in listOf("PUT" to "me/shelves/$picks", "DELETE" to "me/shelves/$picks", "POST" to "me/shelves/$picks/books")) {
            val body = if (method == "DELETE") null else if (method == "PUT") """{"kind":"collection","name":"Bob's"}""" else """{"remove":${ids(archive)}}"""
            assertEquals(HttpStatusCode.NotFound, send(bob, method, path, body).status, "$method $path")
        }
        // Smart shelves stay their reader's own: they follow that reader's reading and ratings.
        assertEquals(HttpStatusCode.UnprocessableEntity,
            send(alice, "POST", "me/shelves", """{"kind":"smart","name":"Shared rules","shared":true,"rules":{"formats":["epub"]}}""").status)

        // Once Alice stops sharing it, it's gone from Bob's shelves.
        send(alice, "PUT", "me/shelves/$picks", """{"kind":"collection","name":"Household picks"}""")
        assertEquals(0, json(get(bob, "me/shelves"))["shared"]?.jsonArray?.size ?: 0)
        assertEquals(HttpStatusCode.NotFound, get(bob, "books?shelf=$picks").status)
    }

    @Test
    fun smartShelvesMatchEveryRuleAndFollowTheReadersOwnReadingLive() = scenario { _ ->
        val shelf = books(alice, 4)
        val id = shelf.mapValues { it.value["id"]!!.jsonPrimitive.content }
        val lantern = shelf.getValue("The River Gate")["seriesId"]!!.jsonPrimitive.content
        suspend fun matching(rules: String, wpm: Int? = null): List<String> {
            val smart = create(alice, """{"kind":"smart","name":"Rules ${System.nanoTime()}","sort":"title","rules":$rules}""")
            val listed = titles(alice, smart, wpm?.let { "&wpm=$it" }.orEmpty())
            val preview = json(send(alice, "POST", "me/shelves/preview" + (wpm?.let { "?wpm=$it" }.orEmpty()), rules))
            assertEquals(listed.size, preview["books"]!!.jsonPrimitive.int, "the preview counts what the shelf lists for $rules")
            send(alice, "DELETE", "me/shelves/$smart")
            return listed
        }
        val all = listOf("The Lantern Road", "The Last Ferry", "Mara's Key", "The River Gate")
        val lanternRoad = listOf("The Lantern Road", "The Last Ferry", "The River Gate")
        assertEquals(all, matching("{}"))
        assertEquals(lanternRoad, matching("""{"genres":["mystery"]}"""))
        assertEquals(all, matching("""{"genres":["Mystery","#fantasy"]}"""))
        assertEquals(lanternRoad, matching("""{"series":["$lantern"]}"""))
        assertEquals(all, matching("""{"authors":["1"]}"""))
        assertEquals(emptyList(), matching("""{"authors":["9"]}"""))
        assertEquals(all, matching("""{"formats":["epub"]}"""))
        assertEquals(emptyList(), matching("""{"formats":["pdf","comic"]}"""))
        assertEquals(all, matching("""{"libraries":["1"]}"""))
        assertEquals(emptyList(), matching("""{"libraries":["2"]}"""))
        // Each book is 30,000 words: two hours at the usual 250 words a minute, five at 100.
        assertEquals(all, matching("""{"maxHours":3}"""))
        assertEquals(emptyList(), matching("""{"minHours":3}"""))
        assertEquals(all, matching("""{"minHours":3}""", wpm = 100))
        // Series 1 was added on January 1st and Mara's Key on February 1st.
        val sinceMid = ChronoUnit.DAYS.between(LocalDate.of(2026, 1, 15), LocalDate.now(ZoneOffset.UTC))
        assertEquals(listOf("Mara's Key"), matching("""{"addedWithinDays":$sinceMid}"""))
        // Rules together must all match.
        assertEquals(emptyList(), matching("""{"genres":["fantasy"],"series":["$lantern"]}"""))

        // Alice is partway through The River Gate in Kavita's own reader.
        assertEquals(listOf("The River Gate"), matching("""{"states":["reading"]}"""))
        val reading = create(alice, """{"kind":"smart","name":"On the go","rules":{"states":["reading","finished"]}}""")
        val loved = create(alice, """{"kind":"smart","name":"Loved","rules":{"ratings":["loved"]}}""")
        val unrated = create(alice, """{"kind":"smart","name":"Not rated yet","sort":"title","rules":{"ratings":["unrated"],"states":["unread"]}}""")
        assertEquals(listOf("The River Gate"), titles(alice, reading))
        assertEquals(emptyList(), titles(alice, loved))
        assertEquals(listOf("The Lantern Road", "The Last Ferry", "Mara's Key"), titles(alice, unrated))
        // Shelves follow what the reader does next without being saved again.
        assertEquals(HttpStatusCode.OK, send(alice, "PUT", "me/books/${id.getValue("Mara's Key")}/marks", """{"finished":true,"rating":"loved"}""").status)
        assertEquals(setOf("Mara's Key", "The River Gate"), titles(alice, reading).toSet())
        assertEquals(listOf("Mara's Key"), titles(alice, loved))
        assertEquals(listOf("The Lantern Road", "The Last Ferry"), titles(alice, unrated))
        // Bob's ratings and reading are his own: Alice's shelves don't follow them, and he can't read hers.
        assertEquals(HttpStatusCode.NotFound, get(bob, "books?shelf=$loved").status)

        assertEquals(HttpStatusCode.UnprocessableEntity, send(alice, "POST", "me/shelves/preview", """{"formats":["mobi"]}""").status)
        assertEquals(HttpStatusCode.UnprocessableEntity, send(alice, "POST", "me/shelves", """{"kind":"smart","name":"Too long","rules":{"minHours":5,"maxHours":2}}""").status)
    }

    @Test
    fun shelvesLeaveWithTheReadersExportAndComeBackOnceOnImport() = scenario { world ->
        val id = books(alice, 4).mapValues { it.value["id"]!!.jsonPrimitive.content }
        val evening = create(alice, """{"kind":"collection","name":"Evening","home":true}""")
        send(alice, "POST", "me/shelves/$evening/books", """{"add":${ids(id.getValue("The Last Ferry"), id.getValue("Mara's Key"))}}""")
        create(alice, """{"kind":"smart","name":"Mysteries","sort":"title","rules":{"genres":["Mystery"],"maxHours":4}}""")
        val archive = world.store.dataSource.connection.use { db -> ReaderArchiveStore.archive(db, aliceId, 0) }
        assertEquals(listOf("Evening", "Mysteries"), archive.shelves.map { it.name })
        assertEquals(listOf(id.getValue("The Last Ferry"), id.getValue("Mara's Key")), archive.shelves[0].books)

        for (shelf in json(get(alice, "me/shelves"))["mine"]!!.jsonArray) send(alice, "DELETE", "me/shelves/${shelf.jsonObject["id"]!!.jsonPrimitive.content}")
        val report = world.store.transaction { db -> ReaderArchiveStore.restore(db, aliceId, archive, emptySet(), emptyMap(), 0) }
        assertEquals(2, report.shelves)
        val again = world.store.transaction { db -> ReaderArchiveStore.restore(db, aliceId, archive, emptySet(), emptyMap(), 0) }
        assertEquals(0, again.shelves)

        val mine = json(get(alice, "me/shelves"))["mine"]!!.jsonArray.map { it.jsonObject }
        assertEquals(listOf("Evening", "Mysteries"), mine.map { it["name"]!!.jsonPrimitive.content })
        assertTrue(mine[0]["home"]!!.jsonPrimitive.boolean)
        assertEquals(listOf("The Last Ferry", "Mara's Key"), titles(alice, mine[0]["id"]!!.jsonPrimitive.content))
        assertEquals(listOf("The Lantern Road", "The Last Ferry", "The River Gate"), titles(alice, mine[1]["id"]!!.jsonPrimitive.content))
        // Another reader's archive never brings shelves into Alice's account.
        assertNull(world.store.dataSource.connection.use { db -> ReaderArchiveStore.archive(db, bobId, 0) }.shelves.firstOrNull())

        // Deleting Alice's profile takes her shelves and their books with it, and leaves Bob's.
        create(bob, """{"kind":"collection","name":"Bob's own"}""")
        world.store.transaction { db -> wordperch.server.library.ReaderAccountStore.deleteProfile(db, aliceId) }
        fun count(sql: String, who: String) = world.store.dataSource.connection.use { db ->
            db.prepareStatement(sql).use { it.setString(1, who); it.executeQuery().use { r -> r.next(); r.getInt(1) } }
        }
        assertEquals(0, count("SELECT count(*) FROM reader_shelf WHERE principal_id=?", aliceId))
        assertEquals(0, count("SELECT count(*) FROM reader_shelf_book WHERE principal_id=?", aliceId))
        assertEquals(1, count("SELECT count(*) FROM reader_shelf WHERE principal_id=?", bobId))
    }
}
