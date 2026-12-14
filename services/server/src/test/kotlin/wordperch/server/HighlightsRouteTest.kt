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
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey

/**
 * The Highlights view's routes (#143): each reader lists, searches and exports only their own highlights. Alice sees
 * the Stories library and Bob only the Archive, through [OfflineKavita]'s synthetic books. Every name here is made up.
 */
class HighlightsRouteTest {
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

    private suspend fun ApplicationTestBuilder.highlight(session: String, book: String, quote: String, body: String) {
        val saved = send(session, "POST", "books/$book/notes", """{"href":"a.xhtml","start":0,"end":${quote.length},"quote":"$quote","body":"$body"}""")
        assertTrue(saved.status.value in 200..299, saved.bodyAsText())
    }

    @Test
    fun aReaderListsSearchesAndExportsOnlyTheirOwnHighlights() = scenario { _ ->
        val mara = books(alice, 4).getValue("Mara's Key")
        val archive = books(bob, 1).values.single()
        send(alice, "POST", "books/$mara/prepare")
        send(bob, "POST", "books/$archive/prepare")
        highlight(alice, mara, "Mara's K", "")
        highlight(alice, mara, "Mara", "The key returns. #motif")
        highlight(bob, archive, "Archive line", "Bob's own thought #motif")

        val all = json(get(alice, "highlights"))
        assertEquals(2, all["total"]!!.jsonPrimitive.content.toInt())
        assertTrue("Bob" !in all.toString())
        assertEquals(listOf("motif"), all["tags"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals("Mara's Key", all["books"]!!.jsonArray.single().jsonObject["title"]!!.jsonPrimitive.content)
        assertEquals(1, json(get(alice, "highlights?tag=motif"))["total"]!!.jsonPrimitive.content.toInt())
        assertEquals(1, json(get(alice, "highlights?q=returns"))["total"]!!.jsonPrimitive.content.toInt())
        assertEquals(0, json(get(alice, "highlights?q=thought"))["total"]!!.jsonPrimitive.content.toInt())
        assertEquals(HttpStatusCode.UnprocessableEntity, get(alice, "highlights?from=later").status)
        assertEquals(HttpStatusCode.Unauthorized, client.get("/app/api/v2/highlights").status)

        // The browser downloads through a one-use link; a phone asks for the file itself.
        val link = send(alice, "POST", "highlights/export-link", """{"format":"markdown","filter":{"tag":"motif"}}""")
        assertEquals(HttpStatusCode.OK, link.status, link.bodyAsText())
        val path = json(link)["path"]!!.jsonPrimitive.content
        val file = client.get("/app/$path")
        assertEquals(HttpStatusCode.OK, file.status)
        assertTrue(file.headers[HttpHeaders.ContentDisposition]!!.contains(".md"))
        val markdown = file.bodyAsText()
        assertTrue(markdown.startsWith("# Highlights\n\n1 highlight, tagged #motif."), markdown)
        assertTrue("## Mara's Key" in markdown && "> Mara\n" in markdown && "Bob" !in markdown, markdown)
        assertEquals(HttpStatusCode.Unauthorized, client.get("/app/$path").status)
        val csv = get(alice, "highlights/export?format=csv")
        assertTrue(csv.headers[HttpHeaders.ContentType]!!.startsWith("text/csv"))
        assertEquals(3, csv.bodyAsText().trim().lines().size)
        assertEquals(HttpStatusCode.UnprocessableEntity, send(alice, "POST", "highlights/export-link", """{"format":"pdf"}""").status)
    }
}
