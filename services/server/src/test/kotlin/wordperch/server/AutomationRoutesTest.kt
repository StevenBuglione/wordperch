package wordperch.server

import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.server.automation.AutomationOptions
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** Settings → Automations over HTTP (#108): each reader manages only their own, and changes need this page's origin. */
class AutomationRoutesTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)

    private fun scenario(test: suspend ApplicationTestBuilder.() -> Unit) = testApplication {
        val root = directory.root.toPath()
        val kavita = OpdsKavita { title -> listOf("$title begins by the river.") }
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
                    it.setString(1, user); it.setString(2, source.id); it.setString(3, "$number"); it.setString(4, user); it.setBytes(5, sealed); it.executeUpdate()
                }
                db.prepareStatement("INSERT INTO reader_session VALUES(?,?,4000000000)").use {
                    it.setBytes(1, verifier(if (index == 0) alice else bob)); it.setString(2, user); it.executeUpdate()
                }
            }
        }
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        application { wordperch(store, WebConfig(setOf(origin), "/app", root), setup, automationOptions = AutomationOptions(exportRoot = root.resolve("exports"))) }
        try { test() } finally { setup.active?.close(); kavita.close() }
    }

    private suspend fun ApplicationTestBuilder.send(method: String, path: String, session: String, body: String? = null, withOrigin: Boolean = true) =
        client.request(path) {
            this.method = io.ktor.http.HttpMethod.parse(method)
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            if (withOrigin) header(HttpHeaders.Origin, origin)
            if (body != null) { contentType(ContentType.Application.Json); setBody(body) }
        }

    private val webhook = """{"target":"webhook","label":"Book club","events":["book.finished"],"url":"https://hooks.example/club"}"""

    @Test fun aReaderManagesOnlyTheirOwnAutomations() = scenario {
        assertEquals(HttpStatusCode.Forbidden, send("POST", "/app/api/v2/me/automations", alice, webhook, withOrigin = false).status)
        assertEquals(HttpStatusCode.Unauthorized, send("GET", "/app/api/v2/me/automations", "c".repeat(43)).status)

        val created = send("POST", "/app/api/v2/me/automations", alice, webhook)
        assertEquals(HttpStatusCode.Created, created.status, created.bodyAsText())
        assertEquals("no-store", created.headers[HttpHeaders.CacheControl])
        val made = Json.parseToJsonElement(created.bodyAsText()).jsonObject
        val secret = made["secret"]!!.jsonPrimitive.content
        val id = made["automation"]!!.jsonObject["id"]!!.jsonPrimitive.content

        val listed = send("GET", "/app/api/v2/me/automations", alice).bodyAsText()
        assertFalse(secret in listed)
        val list = Json.parseToJsonElement(listed).jsonObject
        assertEquals(id, list["automations"]!!.jsonArray.single().jsonObject["id"]!!.jsonPrimitive.content)
        assertEquals(listOf("markdown", "webhook", "readwise"), list["targets"]!!.jsonArray.map { it.jsonObject["target"]!!.jsonPrimitive.content })

        // Bob sees none of it and can change none of it.
        assertTrue(Json.parseToJsonElement(send("GET", "/app/api/v2/me/automations", bob).bodyAsText()).jsonObject["automations"]!!.jsonArray.isEmpty())
        assertEquals(HttpStatusCode.NotFound, send("PATCH", "/app/api/v2/me/automations/$id", bob, """{"paused":true}""").status)
        assertEquals(HttpStatusCode.NotFound, send("GET", "/app/api/v2/me/automations/$id/deliveries", bob).status)
        assertEquals(HttpStatusCode.NotFound, send("DELETE", "/app/api/v2/me/automations/$id", bob).status)

        val paused = send("PATCH", "/app/api/v2/me/automations/$id", alice, """{"paused":true,"events":["book.finished","quiz.completed"]}""")
        assertEquals(HttpStatusCode.OK, paused.status)
        val view = Json.parseToJsonElement(paused.bodyAsText()).jsonObject
        assertEquals("true", view["paused"]!!.jsonPrimitive.content)
        assertEquals(listOf("book.finished", "quiz.completed"), view["events"]!!.jsonArray.map { it.jsonPrimitive.content })

        assertEquals(HttpStatusCode.UnprocessableEntity, send("POST", "/app/api/v2/me/automations", alice,
            """{"target":"webhook","label":"x","events":["book.burned"],"url":"https://hooks.example/x"}""").status)
        assertEquals(HttpStatusCode.UnprocessableEntity, send("POST", "/app/api/v2/me/automations", alice,
            """{"target":"webhook","label":"x","events":["book.finished"],"url":"http://hooks.example/x"}""").status)

        assertEquals(HttpStatusCode.NoContent, send("DELETE", "/app/api/v2/me/automations/$id", alice).status)
        assertEquals(HttpStatusCode.NotFound, send("GET", "/app/api/v2/me/automations/$id/deliveries", alice).status)
    }
}
