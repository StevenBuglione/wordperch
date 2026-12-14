package wordperch.server

import io.ktor.client.request.delete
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
import java.net.URLEncoder
import java.nio.file.Path
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.http.cookieName
import wordperch.server.http.readerCookie
import wordperch.server.install.Claim
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.library.sectionHrefs

/**
 * Scripts' API keys (#149) against a stand-in Kavita with synthetic books. Alice sees two libraries, Stories and
 * Archive, with an age limit of 12; the owner runs the server. A key reaches only the routes its scopes list, acts as
 * its reader within the libraries it was given, stops when it expires or is revoked, and every request is logged.
 */
class ApiKeysTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)

    private class World(val store: Store, val setup: LibrarySetup, val kavita: OpdsKavita, val owner: String)

    private fun world(root: Path): World {
        val kavita = OpdsKavita { title -> listOf("$title begins by the river, where Mara counted the stones.", "$title ends at the mill.") }
        val store = Store(root.resolve("db"), root.resolve("assets"))
        val keyPath = root.resolve("fixture.tink")
        initializeKey(keyPath)
        val cipher = readKey(keyPath)
        store.transaction { db ->
            val source = installSource(db, 1, kavita.origin, null)
            val sealed = cipher.encrypt("1".encodeToByteArray(), "${source.id}/alice/1".encodeToByteArray())
            db.prepareStatement("INSERT INTO library_reader(id,connection_id,upstream_id,name,key_ciphertext,active) VALUES(?,?,?,?,?,1)").use {
                it.setString(1, "alice"); it.setString(2, source.id); it.setString(3, "1"); it.setString(4, "Alice"); it.setBytes(5, sealed)
                it.executeUpdate()
            }
            db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                it.setBytes(1, verifier(alice)); it.setString(2, "alice"); it.executeUpdate()
            }
        }
        val owner = (store.claim(store.issue(recovery = false), "Owner") as Claim.Success).session
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        return World(store, setup, kavita, owner)
    }

    private fun scenario(test: suspend ApplicationTestBuilder.(World) -> Unit) = testApplication {
        val root = directory.root.toPath()
        val world = world(root)
        application { wordperch(world.store, WebConfig(setOf(origin), "/app", root), world.setup) }
        try { test(world) } finally { world.setup.active?.close(); world.kavita.close() }
    }

    private fun String.json(): JsonObject = Json.parseToJsonElement(this).jsonObject
    private suspend fun HttpResponse.code(): String = bodyAsText().substringAfter("\"code\":\"").substringBefore('"')
    private fun encoded(id: String) = URLEncoder.encode(id, Charsets.UTF_8).replace("+", "%20")

    /** Makes a key as Alice in Settings (or as the owner in Admin) and returns its id and secret. */
    private suspend fun ApplicationTestBuilder.key(world: World, body: String, owner: Boolean = false,
                                                   status: HttpStatusCode = HttpStatusCode.Created): Pair<String, String>? {
        val made = client.post(if (owner) "/app/api/v2/admin/keys" else "/app/api/v2/me/keys") {
            header(HttpHeaders.Cookie, if (owner) "$cookieName=${world.owner}" else "$readerCookie=$alice")
            header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json)
            setBody(body)
        }
        val text = made.bodyAsText()
        assertEquals(status, made.status, text)
        if (status != HttpStatusCode.Created) return null
        val json = text.json()
        return json["key"]!!.jsonObject["id"]!!.jsonPrimitive.content to json["secret"]!!.jsonPrimitive.content
    }

    private suspend fun ApplicationTestBuilder.asKey(secret: String, path: String): HttpResponse =
        client.get("/app$path") { header(HttpHeaders.Authorization, "Bearer $secret") }

    /** The titles the key lists, once Alice's catalog has synced (the stand-in lists five books for her). */
    private suspend fun ApplicationTestBuilder.titles(secret: String, expect: Int): List<String> {
        var titles = emptyList<String>()
        repeat(150) {
            val books = asKey(secret, "/api/v2/books")
            assertEquals(HttpStatusCode.OK, books.status, books.bodyAsText())
            titles = books.bodyAsText().json()["books"]!!.jsonArray.map { it.jsonObject["title"]!!.jsonPrimitive.content }
            if (titles.size == expect) return titles
            delay(100)
        }
        return titles
    }

    private suspend fun ApplicationTestBuilder.keys(world: World, owner: Boolean = false): JsonObject =
        client.get(if (owner) "/app/api/v2/admin/keys" else "/app/api/v2/me/keys") {
            header(HttpHeaders.Cookie, if (owner) "$cookieName=${world.owner}" else "$readerCookie=$alice")
        }.also { assertEquals(HttpStatusCode.OK, it.status, it.bodyAsText()) }.bodyAsText().json()

    @Test fun aReadOnlyKeyReadsTheLibraryAndChangesNothing() = scenario { world ->
        val (_, secret) = key(world, """{"label":"Shelf report","scopes":["library:read","notes:read","progress:read"]}""")!!
        val titles = titles(secret, 5)
        assertEquals(setOf("The Lantern Road", "The River Gate", "The Last Ferry", "Mara's Key", "Archive Notes"), titles.toSet())
        val book = asKey(secret, "/api/v2/books").bodyAsText().json()["books"]!!.jsonArray.first().jsonObject["id"]!!.jsonPrimitive.content
        assertEquals(HttpStatusCode.OK, asKey(secret, "/api/v2/books/${encoded(book)}").status)
        assertEquals(HttpStatusCode.OK, asKey(secret, "/api/v2/books/${encoded(book)}/notes").status)
        assertEquals(HttpStatusCode.OK, asKey(secret, "/api/v2/me/stats?zone=UTC").status)

        // Writing needs notes:write; a browser's Origin isn't what stops it.
        val write = client.post("/app/api/v2/books/${encoded(book)}/notes") {
            header(HttpHeaders.Authorization, "Bearer $secret")
            contentType(ContentType.Application.Json)
            setBody("""{"href":"c1.xhtml","start":0,"end":4,"quote":"Mara","body":"x"}""")
        }
        assertEquals(HttpStatusCode.Forbidden, write.status)
        assertEquals("api_key_scope", write.code())
        // Nothing outside the key's routes: not Settings, not the keys themselves, not MCP, not Admin.
        for (path in listOf("/api/v2/me/keys", "/api/v2/me/agents", "/api/v2/me/preferences", "/api/v2/admin/overview", "/api/v2/me/export")) {
            val refused = asKey(secret, path)
            assertEquals(HttpStatusCode.Forbidden, refused.status, path)
            assertEquals("api_key_scope", refused.code(), path)
        }
        val mcp = client.post("/app/mcp") {
            header(HttpHeaders.Authorization, "Bearer $secret")
            contentType(ContentType.Application.Json)
            setBody("""{"jsonrpc":"2.0","id":1,"method":"tools/list"}""")
        }
        assertEquals(HttpStatusCode.Forbidden, mcp.status)
    }

    @Test fun aNotesKeyAddsANoteFromAScript() = scenario { world ->
        val (_, reader) = key(world, """{"label":"Reader","scopes":["library:read"]}""")!!
        titles(reader, 5)
        val lantern = asKey(reader, "/api/v2/books").bodyAsText().json()["books"]!!.jsonArray
            .first { it.jsonObject["title"]!!.jsonPrimitive.content == "The Lantern Road" }.jsonObject["id"]!!.jsonPrimitive.content
        // The reader opens the book once in WordPerch, which prepares its text.
        val prepared = client.post("/app/api/v2/books/${encoded(lantern)}/prepare") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin)
        }
        assertEquals(HttpStatusCode.OK, prepared.status, prepared.bodyAsText())
        val edition = prepared.bodyAsText().json()["editionId"]!!.jsonPrimitive.content
        val href = world.store.transaction { db -> sectionHrefs(db, edition).first() }

        val (_, writer) = key(world, """{"label":"Journal sync","scopes":["notes:read","notes:write"],"expiresInDays":30}""")!!
        val added = client.post("/app/api/v2/books/${encoded(lantern)}/notes") {
            header(HttpHeaders.Authorization, "Bearer $writer")
            contentType(ContentType.Application.Json)
            setBody("""{"href":"$href","start":0,"end":4,"quote":"The ","body":"From my journal script."}""")
        }
        assertEquals(HttpStatusCode.Created, added.status, added.bodyAsText())
        // Alice sees the note in WordPerch as her own.
        val notes = client.get("/app/api/v2/books/${encoded(lantern)}/notes") { header(HttpHeaders.Cookie, "$readerCookie=$alice") }.bodyAsText()
        assertTrue("From my journal script." in notes)
        assertTrue("From my journal script." in asKey(writer, "/api/v2/books/${encoded(lantern)}/notes").bodyAsText())
        // Without library:read the same key can't list the library.
        assertEquals("api_key_scope", asKey(writer, "/api/v2/books").code())
    }

    @Test fun aKeyLimitedToOneLibrarySeesOnlyThatLibrary() = scenario { world ->
        // Settings offers the libraries Alice may see now.
        val (_, warm) = key(world, """{"label":"Warm-up","scopes":["library:read"]}""")!!
        titles(warm, 5)
        val libraries = keys(world)["libraries"]!!.jsonArray.associate {
            it.jsonObject["name"]!!.jsonPrimitive.content to it.jsonObject["id"]!!.jsonPrimitive.content
        }
        assertEquals(setOf("Stories", "Archive"), libraries.keys)
        val (_, archive) = key(world, """{"label":"Archive only","scopes":["library:read"],"libraries":["${libraries.getValue("Archive")}"]}""")!!
        assertEquals(listOf("Archive Notes"), titles(archive, 1))
        val listed = keys(world)["keys"]!!.jsonArray.first { it.jsonObject["label"]!!.jsonPrimitive.content == "Archive only" }.jsonObject
        assertEquals(listOf(libraries.getValue("Archive")), listed["libraries"]!!.jsonArray.map { it.jsonPrimitive.content })
    }

    @Test fun anExpiredOrRevokedKeyStopsAndEveryUseIsLogged() = scenario { world ->
        val (id, secret) = key(world, """{"label":"Nightly","scopes":["library:read"],"expiresInDays":7}""")!!
        assertEquals(HttpStatusCode.OK, asKey(secret, "/api/v2/books").status)
        assertEquals(HttpStatusCode.Forbidden, asKey(secret, "/api/v2/notebook").status)
        // Every request is in the key's log with the answer it got.
        var uses = emptyList<JsonObject>()
        repeat(50) {
            uses = keys(world)["keys"]!!.jsonArray.single { it.jsonObject["id"]!!.jsonPrimitive.content == id }.jsonObject["recent"]!!.jsonArray.map { it.jsonObject }
            if (uses.size >= 2) return@repeat
            delay(50)
        }
        assertEquals(listOf("/app/api/v2/notebook" to 403, "/app/api/v2/books" to 200),
            uses.map { it["path"]!!.jsonPrimitive.content to it["status"]!!.jsonPrimitive.content.toInt() })

        // Once it expires it's refused, and listed as expired.
        world.store.transaction { db ->
            db.prepareStatement("UPDATE api_key SET expires_at=1 WHERE id=?").use { it.setString(1, id); it.executeUpdate() }
        }
        val expired = asKey(secret, "/api/v2/books")
        assertEquals(HttpStatusCode.Unauthorized, expired.status)
        assertEquals("api_key_invalid", expired.code())
        assertEquals("true", keys(world)["keys"]!!.jsonArray.single { it.jsonObject["id"]!!.jsonPrimitive.content == id }.jsonObject["expired"]!!.jsonPrimitive.content)

        val (other, live) = key(world, """{"label":"Weekly","scopes":["library:read"]}""")!!
        assertEquals(HttpStatusCode.OK, asKey(live, "/api/v2/books").status)
        val revoked = client.delete("/app/api/v2/me/keys/$other") { header(HttpHeaders.Cookie, "$readerCookie=$alice"); header(HttpHeaders.Origin, origin) }
        assertEquals(HttpStatusCode.NoContent, revoked.status)
        assertEquals("api_key_invalid", asKey(live, "/api/v2/books").code())
        assertEquals("api_key_invalid", asKey("wpk_" + "x".repeat(43), "/api/v2/books").code())
        // Only a digest is kept.
        world.store.dataSource.connection.use { db ->
            db.createStatement().use { s ->
                s.executeQuery("SELECT verifier, hint FROM api_key WHERE id='$other'").use { rows ->
                    rows.next()
                    assertTrue(rows.getBytes(1).contentEquals(verifier(live)))
                    assertEquals(live.takeLast(4), rows.getString(2))
                }
            }
        }
    }

    @Test fun keysAskOnlyForWhatTheirHolderMayHave() = scenario { world ->
        // A reader's key can't run the server, and the owner's key only can.
        assertNull(key(world, """{"label":"Bad","scopes":["admin"]}""", status = HttpStatusCode.UnprocessableEntity))
        assertNull(key(world, """{"label":"Bad","scopes":["library:read"]}""", owner = true, status = HttpStatusCode.UnprocessableEntity))
        assertNull(key(world, """{"label":"Bad","scopes":[]}""", status = HttpStatusCode.UnprocessableEntity))
        assertNull(key(world, """{"label":"Bad","scopes":["library:read"],"expiresInDays":0}""", status = HttpStatusCode.UnprocessableEntity))
        assertNull(key(world, """{"label":"Bad","scopes":["admin"],"libraries":["1"]}""", owner = true, status = HttpStatusCode.UnprocessableEntity))
        // Keys are made only from a signed-in browser.
        val anonymous = client.post("/app/api/v2/me/keys") {
            header(HttpHeaders.Origin, origin); contentType(ContentType.Application.Json); setBody("""{"label":"x","scopes":["library:read"]}""")
        }
        assertEquals(HttpStatusCode.Unauthorized, anonymous.status)
        val forged = client.post("/app/api/v2/me/keys") {
            header(HttpHeaders.Cookie, "$readerCookie=$alice"); contentType(ContentType.Application.Json); setBody("""{"label":"x","scopes":["library:read"]}""")
        }
        assertEquals(HttpStatusCode.Forbidden, forged.status)
    }

    @Test fun theOwnersKeyRunsTheEverydayAdminAndNothingElse() = scenario { world ->
        val (id, secret) = key(world, """{"label":"Monitoring","scopes":["admin"],"expiresInDays":365}""", owner = true)!!
        val overview = asKey(secret, "/api/v2/admin/overview")
        assertEquals(HttpStatusCode.OK, overview.status, overview.bodyAsText())
        assertEquals(HttpStatusCode.OK, asKey(secret, "/api/v2/admin/readers").status)
        // A change, without a browser's Origin.
        val backup = client.post("/app/api/v2/admin/jobs/backup") { header(HttpHeaders.Authorization, "Bearer $secret") }
        assertTrue(backup.status.isSuccess() || backup.status == HttpStatusCode.Accepted, backup.bodyAsText())
        // Not a reader, not the keys, not the server's setup.
        assertEquals("api_key_scope", asKey(secret, "/api/v2/books").code())
        assertEquals("api_key_scope", asKey(secret, "/api/v2/admin/keys").code())
        val setup = client.post("/app/api/v2/admin/setup") {
            header(HttpHeaders.Authorization, "Bearer $secret"); contentType(ContentType.Application.Json); setBody("{}")
        }
        assertEquals("api_key_scope", setup.code())
        // The owner's keys are listed in Admin, not in a reader's Settings.
        assertNotNull(keys(world, owner = true)["keys"]!!.jsonArray.singleOrNull { it.jsonObject["id"]!!.jsonPrimitive.content == id })
        assertTrue(keys(world)["keys"]!!.jsonArray.isEmpty())
        val revoked = client.delete("/app/api/v2/admin/keys/$id") { header(HttpHeaders.Cookie, "$cookieName=${world.owner}"); header(HttpHeaders.Origin, origin) }
        assertEquals(HttpStatusCode.NoContent, revoked.status)
        assertEquals("api_key_invalid", asKey(secret, "/api/v2/admin/overview").code())
    }

    private fun HttpStatusCode.isSuccess() = value in 200..299
}
