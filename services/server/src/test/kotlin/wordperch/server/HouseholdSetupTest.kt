package wordperch.server

import com.sun.net.httpserver.HttpServer
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import java.net.InetSocketAddress
import java.net.ServerSocket
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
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
import wordperch.server.http.cookieName
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey

/**
 * A household from an empty server to a book open in the reader (#76), over HTTP against a stand-in Kavita: claim,
 * connecting and each kind of wrong answer, the kept preview, skips and resuming, an invitation, and the owner reading
 * with their own key while the server only admits invited readers. Nothing is made twice. All synthetic.
 */
class HouseholdSetupTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val ownerKey = "owner-key-0001"
    private val emptyKey = "empty-key-0001"
    private val wrongKey = "wrong-key-0001"
    private val readerKey = "reader-key-0002"

    private fun count(store: Store, table: String) = store.dataSource.connection.use { db ->
        db.createStatement().use { it.executeQuery("SELECT count(*) FROM $table").use { r -> r.next(); r.getInt(1) } }
    }

    private suspend fun json(response: HttpResponse): JsonObject = Json.parseToJsonElement(response.bodyAsText()).jsonObject

    private fun cookie(response: HttpResponse, name: String): String? =
        response.headers.getAll(HttpHeaders.SetCookie).orEmpty().firstOrNull { it.startsWith("$name=") }?.substringAfter("=")?.substringBefore(";")

    @Test
    fun anEmptyServerBecomesAHouseholdReadingItsFirstBook() = testApplication {
        val root = directory.root.toPath()
        val kavita = OfflineKavita().apply {
            aliases[ownerKey] = "1"; aliases[emptyKey] = "3"; aliases[readerKey] = "2"
            admins += "1"; admins += "3"; rejected += wrongKey
        }
        // Something that answers, but isn't Kavita.
        val notKavita = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/") { e -> val b = "<html>A router</html>".encodeToByteArray(); e.sendResponseHeaders(200, b.size.toLong()); e.responseBody.use { it.write(b) } }
            start()
        }
        val closed = ServerSocket(0).use { it.localPort }
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        // Readers are admitted only by invitation, as by default.
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        application { wordperch(store, WebConfig(setOf(origin), "/app", root), setup) }
        try {
            suspend fun ApplicationTestBuilder.send(path: String, body: String, owner: String? = null, reader: String? = null) =
                client.post("/app/api/v2/$path") {
                    header(HttpHeaders.Origin, origin)
                    header(HttpHeaders.Cookie, listOfNotNull(owner?.let { "$cookieName=$it" }, reader?.let { "$readerCookie=$it" }).joinToString("; "))
                    contentType(ContentType.Application.Json); setBody(body)
                }
            assertEquals("claim_required", json(client.get("/app/api/v2/setup/status"))["state"]!!.jsonPrimitive.content)

            // Owner: the one-time code from the host makes this browser the owner. A second claim is refused.
            val claimed = send("setup/claim", """{"name":"Robin","code":"${store.issue(recovery = false)}"}""")
            assertEquals(HttpStatusCode.Created, claimed.status, claimed.bodyAsText())
            val owner = assertNotNull(cookie(claimed, cookieName))
            assertEquals(HttpStatusCode.Conflict, send("setup/claim", """{"name":"Sam","code":"${"x".repeat(43)}"}""").status)
            suspend fun progress(): JsonObject {
                val response = client.get("/app/api/v2/admin/setup") { header(HttpHeaders.Cookie, "$cookieName=$owner") }
                assertEquals(HttpStatusCode.OK, response.status, response.bodyAsText())
                return json(response)
            }
            fun JsonObject.state(step: String) = this["steps"]!!.jsonArray.map { it.jsonObject }.single { it["id"]!!.jsonPrimitive.content == step }["state"]!!.jsonPrimitive.content
            assertEquals("library", progress()["next"]!!.jsonPrimitive.content)
            assertEquals("done", progress().state("owner"))
            // Readers can't see the owner's setup.
            assertEquals(HttpStatusCode.Forbidden, client.get("/app/api/v2/admin/setup").status)

            // Library: each wrong answer has its own code, and none repeats the key.
            suspend fun connect(address: String, key: String) = send("admin/library", """{"origin":"$address","authKey":"$key"}""", owner = owner)
            for ((address, key, expected) in listOf(
                Triple("http://127.0.0.1:$closed", ownerKey, "upstream_unavailable"),
                Triple("http://127.0.0.1:${notKavita.address.port}", ownerKey, "upstream_contract"),
                Triple(kavita.origin, wrongKey, "upstream_key_rejected"),
            )) {
                val refused = connect(address, key)
                assertEquals(expected, json(refused)["code"]?.jsonPrimitive?.content, "$address: ${refused.bodyAsText()}")
                assertFalse(key in refused.bodyAsText())
            }
            assertEquals(0, count(store, "library_connection"))
            // An account that sees no books connects, and the preview says so.
            val empty = json(connect(kavita.origin, emptyKey))["found"]!!.jsonObject
            assertEquals(0, empty["books"]!!.jsonPrimitive.int)
            assertTrue(empty["libraries"]!!.jsonArray.isEmpty())
            // Connecting again with the right key replaces what was found, on the same connection.
            val found = json(connect(kavita.origin, ownerKey))["found"]!!.jsonObject
            assertEquals(listOf("Stories"), found["libraries"]!!.jsonArray.map { it.jsonPrimitive.content })
            assertTrue(found["books"]!!.jsonPrimitive.int > 0)
            assertTrue("Mara's Key" in found["titles"]!!.jsonArray.map { it.jsonPrimitive.content })
            assertEquals(1, count(store, "library_connection"))

            // Preview is kept for a resumed setup, and is done once the owner moves past it.
            assertEquals(found, progress()["found"]!!.jsonObject)
            assertEquals("preview", progress()["next"]!!.jsonPrimitive.content)
            assertEquals("invite", json(send("admin/setup", """{"step":"preview","action":"done"}""", owner = owner))["next"]!!.jsonPrimitive.content)
            // Invite, skipped for now; Owner can't be skipped.
            assertEquals(HttpStatusCode.UnprocessableEntity, send("admin/setup", """{"step":"owner","action":"skip"}""", owner = owner).status)
            val skipped = json(send("admin/setup", """{"step":"invite","action":"skip"}""", owner = owner))
            assertEquals("skipped", skipped.state("invite"))
            assertEquals("read", skipped["next"]!!.jsonPrimitive.content)

            // Read: a reader without an invitation is turned away...
            val stranger = send("auth/kavita", """{"key":"$readerKey"}""")
            assertEquals("reader_admission_closed", json(stranger)["code"]!!.jsonPrimitive.content)
            // ...but the owner's browser reads with the key it connected the library with, and signing in again is the same reader.
            val signedIn = send("auth/kavita", """{"key":"$ownerKey"}""", owner = owner)
            assertEquals(HttpStatusCode.OK, signedIn.status, signedIn.bodyAsText())
            val reader = assertNotNull(cookie(signedIn, readerCookie))
            assertEquals(HttpStatusCode.OK, send("auth/kavita", """{"key":"$ownerKey"}""", owner = owner).status)
            assertEquals(1, count(store, "library_reader"))
            // The first book opens.
            var book: String? = null
            repeat(100) {
                val books = client.get("/app/api/v2/books") { header(HttpHeaders.Cookie, "$readerCookie=$reader") }
                if (books.status == HttpStatusCode.OK) book = json(books)["books"]!!.jsonArray.map { it.jsonObject }
                    .firstOrNull { it["title"]!!.jsonPrimitive.content == "Mara's Key" }?.get("id")?.jsonPrimitive?.content
                if (book != null) return@repeat
                delay(100)
            }
            val opened = send("books/${assertNotNull(book)}/prepare", "{}", reader = reader)
            assertEquals(HttpStatusCode.OK, opened.status, opened.bodyAsText())
            val read = progress()
            assertEquals("done", read.state("read"))
            assertTrue(read["next"] == null || read["next"] is kotlinx.serialization.json.JsonNull, "nothing left to do but the skipped Invite")
            assertFalse(read["finished"]!!.jsonPrimitive.boolean)

            // Resuming the skipped Invite: an invitation finishes setup.
            assertEquals("invite", json(send("admin/setup", """{"step":"invite","action":"resume"}""", owner = owner))["next"]!!.jsonPrimitive.content)
            assertEquals(HttpStatusCode.Created, send("admin/reader-invitations", """{"upstreamName":"reader2"}""", owner = owner).status)
            val done = progress()
            assertTrue(done["finished"]!!.jsonPrimitive.boolean)
            assertEquals(1, done["invitations"]!!.jsonPrimitive.int)
            // Still one connection and one reader after all of it.
            assertEquals(1, count(store, "library_connection"))
            assertEquals(1, count(store, "library_reader"))
        } finally {
            setup.active?.close(); kavita.close(); notKavita.stop(0)
        }
    }
}
