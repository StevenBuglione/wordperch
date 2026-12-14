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
import java.util.UUID
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.admin.ServerSettings
import wordperch.server.admin.ServerSettingsChange
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.Loans
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey

/**
 * Lending a book to another reader in the household (#100). Alice sees the Stories library and Bob only the Archive,
 * through [OfflineKavita]'s synthetic books. Every name and title here is made up.
 */
class LendingTest {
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
            "DELETE" -> client.delete("/app/api/v2/$path", build)
            else -> error(method)
        }
    }

    private suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject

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

    private suspend fun ApplicationTestBuilder.lend(session: String, book: String, borrower: String) =
        send(session, "POST", "books/$book/loans", """{"borrower":"$borrower"}""")

    private suspend fun ApplicationTestBuilder.prepare(session: String, book: String) = send(session, "POST", "books/$book/prepare")

    private suspend fun ApplicationTestBuilder.inbox(session: String): List<String> =
        json(get(session, "me/inbox"))["items"]!!.jsonArray.map { it.jsonObject["title"]!!.jsonPrimitive.content }

    private fun loanEnded(world: World, book: String): String? = world.store.dataSource.connection.use { db ->
        db.prepareStatement("SELECT ended_reason FROM book_loan WHERE book_id=? ORDER BY lent_at DESC, rowid DESC LIMIT 1").use {
            it.setString(1, book); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
    }

    @Test
    fun aLentBookOpensForTheBorrowerThroughTheLendersAccessAndNeverDownloads() = scenario { world ->
        val mara = books(alice, 4).getValue("Mara's Key")
        books(bob, 1)
        // Bob can't see the Stories library, so he can't open it, and Alice may lend it to him.
        assertEquals(HttpStatusCode.NotFound, prepare(bob, mara).status)
        val before = json(get(alice, "books/$mara/loans"))
        assertEquals(listOf("Bob"), before["candidates"]!!.jsonArray.map { it.jsonObject["name"]!!.jsonPrimitive.content })

        val lent = lend(alice, mara, bobId)
        assertEquals(HttpStatusCode.Created, lent.status, lent.bodyAsText())
        assertEquals(listOf("Bob"), json(lent)["lent"]!!.jsonArray.map { it.jsonObject["borrower"]!!.jsonPrimitive.content })
        assertTrue(json(lent)["candidates"]!!.jsonArray.isEmpty())
        assertTrue("Alice lent you Mara's Key" in inbox(bob))

        // Bob opens and reads it, with Alice's access; his key never sees it.
        val opened = prepare(bob, mara)
        assertEquals(HttpStatusCode.OK, opened.status, opened.bodyAsText())
        val edition = json(opened)["editionId"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.OK, get(bob, "editions/$edition/manifest").status)
        val mine = json(get(bob, "books/$mara/loans"))["borrowed"]!!.jsonObject
        assertEquals("Alice", mine["lender"]!!.jsonPrimitive.content)
        // The book's page and Home's Borrowed row say whose it is.
        val detail = get(bob, "books/$mara/detail")
        assertEquals(HttpStatusCode.OK, detail.status, detail.bodyAsText())
        assertEquals("Alice", json(detail)["book"]!!.jsonObject["loan"]!!.jsonObject["lender"]!!.jsonPrimitive.content)
        val homeBody = get(bob, "home").bodyAsText()
        val shelves = Json.parseToJsonElement(homeBody).jsonObject["shelves"]?.jsonArray?.map { it.jsonObject } ?: error(homeBody)
        val row = shelves.single { it["id"]!!.jsonPrimitive.content == "borrowed" }
        assertEquals(listOf("Mara's Key"), row["books"]!!.jsonArray.map { it.jsonObject["title"]!!.jsonPrimitive.content })
        assertTrue(row["why"]!!.jsonPrimitive.content.startsWith("From Alice until "))
        // The original file stays on the server; Alice can still download her own.
        assertEquals(HttpStatusCode.Forbidden, get(bob, "editions/$edition/content").status)
        assertEquals(HttpStatusCode.OK, get(alice, "editions/$edition/content").status)

        // One loan of a book to a reader at a time, and never to oneself or a stranger.
        assertEquals(HttpStatusCode.Conflict, lend(alice, mara, bobId).status)
        assertEquals(HttpStatusCode.UnprocessableEntity, lend(alice, mara, aliceId).status)
        assertEquals(HttpStatusCode.UnprocessableEntity, lend(alice, mara, UUID.randomUUID().toString()).status)
        // Bob can't lend what he only borrowed.
        assertEquals(HttpStatusCode.NotFound, lend(bob, mara, aliceId).status)
    }

    @Test
    fun aLoanRenewsOnceAndEndsWhenReturnedRecalledOrDueWhileTheBorrowersNotesAndPlaceStay() = scenario { world ->
        val mara = books(alice, 4).getValue("Mara's Key")
        books(bob, 1)
        assertEquals(HttpStatusCode.Created, lend(alice, mara, bobId).status)
        val loan = json(get(bob, "books/$mara/loans"))["borrowed"]!!.jsonObject
        val id = loan["id"]!!.jsonPrimitive.content
        val due = loan["dueAt"]!!.jsonPrimitive.long

        // Bob renews once, for 21 more days; a second time is refused. Alice can't renew it for him.
        assertEquals(HttpStatusCode.NotFound, send(alice, "POST", "loans/$id/renew").status)
        val renewed = send(bob, "POST", "loans/$id/renew")
        assertEquals(HttpStatusCode.OK, renewed.status, renewed.bodyAsText())
        assertEquals(due + Loans.SECONDS, json(renewed)["dueAt"]!!.jsonPrimitive.long)
        assertEquals(HttpStatusCode.Conflict, send(bob, "POST", "loans/$id/renew").status)

        // Bob reads, saves a place and a note.
        val edition = json(prepare(bob, mara))["editionId"]!!.jsonPrimitive.content
        val saved = client.put("/app/api/v2/editions/$edition/progress") {
            header(HttpHeaders.Cookie, "$readerCookie=$bob"); header(HttpHeaders.Origin, origin)
            header("Idempotency-Key", UUID.randomUUID().toString()); header("WordPerch-Reader", bobId); header(HttpHeaders.IfNoneMatch, "*")
            contentType(ContentType.Application.Json); setBody("""{"href":"a.xhtml","offset":20}""")
        }
        assertEquals(HttpStatusCode.OK, saved.status, saved.bodyAsText())
        val note = send(bob, "POST", "books/$mara/notes", """{"href":"a.xhtml","start":0,"end":8,"quote":"Mara's K","body":"Bob's own thought"}""")
        assertTrue(note.status.value in 200..299, note.bodyAsText())

        // He gives it back: the book closes for him, Alice is told, and his note and place stay his.
        assertEquals(HttpStatusCode.NoContent, send(bob, "DELETE", "loans/$id").status)
        assertEquals("returned", loanEnded(world, mara))
        assertEquals(HttpStatusCode.NotFound, prepare(bob, mara).status)
        assertTrue("Bob gave back Mara's Key" in inbox(alice))
        assertTrue(json(get(bob, "books/$mara/loans")).let { it["borrowed"] == null || it["borrowed"].toString() == "null" })

        // Lent again, his place and note are there; Alice sees none of them.
        assertEquals(HttpStatusCode.Created, lend(alice, mara, bobId).status)
        assertEquals(edition, json(prepare(bob, mara))["editionId"]!!.jsonPrimitive.content)
        assertEquals(20, json(get(bob, "editions/$edition/progress"))["offset"]!!.jsonPrimitive.content.toInt())
        assertTrue(get(bob, "books/$mara/notes").bodyAsText().contains("Bob's own thought"))
        assertTrue(!get(alice, "books/$mara/notes").bodyAsText().contains("Bob's own thought"))
        assertTrue(json(get(alice, "books/$mara/loans")).toString().let { "offset" !in it && "note" !in it })

        // Alice recalls it.
        val second = json(get(alice, "books/$mara/loans"))["lent"]!!.jsonArray.single().jsonObject["id"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.NoContent, send(alice, "DELETE", "loans/$second").status)
        assertEquals("recalled", loanEnded(world, mara))
        assertEquals(HttpStatusCode.NotFound, prepare(bob, mara).status)
        assertTrue("Alice asked for Mara's Key back" in inbox(bob))

        // A loan past due ends on its own.
        assertEquals(HttpStatusCode.Created, lend(alice, mara, bobId).status)
        world.store.transaction { db -> db.createStatement().use { it.executeUpdate("UPDATE book_loan SET due_at=1 WHERE ended_at IS NULL") } }
        assertEquals(HttpStatusCode.NotFound, prepare(bob, mara).status)
        assertEquals("expired", loanEnded(world, mara))
        assertTrue("Your loan of Mara's Key has ended" in inbox(bob))
        assertTrue("Mara's Key is back" in inbox(alice))
    }

    @Test
    fun aLoanEndsWhenTheLenderLosesTheBookOrTheOwnerTurnsLendingOff() = scenario { world ->
        val alices = books(alice, 4)
        val mara = alices.getValue("Mara's Key")
        val ferry = alices.getValue("The Last Ferry")
        books(bob, 1)
        assertEquals(HttpStatusCode.Created, lend(alice, mara, bobId).status)
        assertEquals(HttpStatusCode.Created, lend(alice, ferry, bobId).status)

        // Kavita stops showing Alice the book: Bob's loan of it ends.
        world.kavita.hidden += 2
        assertEquals(HttpStatusCode.NotFound, prepare(bob, mara).status)
        assertEquals("lender_lost_access", loanEnded(world, mara))
        assertEquals(HttpStatusCode.OK, prepare(bob, ferry).status)

        // The owner turns lending off: every loan ends, and no new one starts.
        assertTrue(ServerSettings.write(world.store, ServerSettingsChange(lending = false)))
        assertEquals("lending_off", loanEnded(world, ferry))
        assertEquals(HttpStatusCode.NotFound, prepare(bob, ferry).status)
        assertEquals(HttpStatusCode.Forbidden, lend(alice, ferry, bobId).status)
        assertEquals(false, json(get(alice, "books/$ferry/loans"))["enabled"]!!.jsonPrimitive.content.toBoolean())
        assertTrue("Your loan of The Last Ferry has ended" in inbox(bob))
        assertTrue(ServerSettings.write(world.store, ServerSettingsChange(lending = true)))
        assertEquals(HttpStatusCode.Created, lend(alice, ferry, bobId).status)
    }

    @Test
    fun theBorrowersOwnAgeLimitStillApplies() = scenario { world ->
        val mara = books(alice, 4).getValue("Mara's Key")
        books(bob, 1)
        // Bob's account leaves out unrated books; Mara's Key has no rating.
        world.kavita.ageLimits["2"] = 12
        assertEquals(HttpStatusCode.Forbidden, lend(alice, mara, bobId).status)
        assertNull(loanEnded(world, mara))
        // A limit set after the book was lent closes it too.
        world.kavita.ageLimits.remove("2")
        assertEquals(HttpStatusCode.Created, lend(alice, mara, bobId).status)
        world.kavita.ageLimits["2"] = 12
        assertEquals(HttpStatusCode.NotFound, prepare(bob, mara).status)
    }
}
