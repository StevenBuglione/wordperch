package wordperch.server

import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.server.testing.ApplicationTestBuilder
import io.ktor.server.testing.testApplication
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import wordperch.plugin.host.PluginHost
import wordperch.server.http.readerCookie
import wordperch.server.install.Store
import wordperch.server.install.verifier
import wordperch.server.library.LibrarySetup
import wordperch.server.library.initializeKey
import wordperch.server.library.installSource
import wordperch.server.library.readKey
import wordperch.server.plugins.SqlitePluginStateStore
import java.nio.file.Files
import kotlin.io.path.Path
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * Plugin views over HTTP (#107): a reader's switch, choice or button runs the view's own declared action on the
 * server, and only a tree within the catalog's limits reaches a client. Synthetic readers and a fixture plugin.
 */
class PluginViewsTest {
    @get:Rule val directory = TemporaryFolder()

    private val origin = "https://books.test"
    private val alice = "a".repeat(43)
    private val bob = "b".repeat(43)

    private class World(val setup: LibrarySetup)

    private fun scenario(test: suspend ApplicationTestBuilder.(World) -> Unit) = testApplication {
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
        val host = PluginHost(Files.createDirectories(root.resolve("plugins")), SqlitePluginStateStore(store))
        host.install(Files.readAllBytes(Path(requireNotNull(System.getProperty("fixture.view-lab")) { "Run through Gradle." })))
        host.approve("fixture.views", emptyList())
        val setup = LibrarySetup(store, keyPath, root.resolve("assets"), true, false, 30, null).also { it.load() }
        application { wordperch(store, WebConfig(setOf(origin), "/app", root), setup, plugins = host) }
        try { test(World(setup)) } finally { setup.active?.close(); kavita.close(); host.close() }
    }

    private suspend fun ApplicationTestBuilder.views(session: String, slot: String, query: String = "") =
        Json.parseToJsonElement(client.get("/app/api/v2/plugin-views?slot=$slot$query") { header(HttpHeaders.Cookie, "$readerCookie=$session") }
            .also { assertEquals(HttpStatusCode.OK, it.status) }.bodyAsText()).jsonObject["views"]!!.jsonArray.map { it.jsonObject }

    private suspend fun ApplicationTestBuilder.act(session: String, view: String, body: String, withOrigin: Boolean = true) =
        client.post("/app/api/v2/plugin-views/fixture.views/$view/actions") {
            header(HttpHeaders.Cookie, "$readerCookie=$session")
            if (withOrigin) header(HttpHeaders.Origin, origin)
            contentType(ContentType.Application.Json)
            setBody(body)
        }

    private fun count(view: JsonObject) =
        view["node"]!!.jsonObject["children"]!!.jsonArray[0].jsonObject["value"]!!.jsonPrimitive.content

    @Test fun aReadersActionRunsOnTheServerAndStaysTheirs() = scenario {
        val shown = views(alice, "settings")
        // The view that breaks the rules and the owner's view never reach a reader.
        assertEquals(listOf("counter"), shown.map { it["view"]!!.jsonPrimitive.content })
        assertEquals("0", count(shown.single()))

        repeat(2) {
            val after = act(alice, "counter", """{"slot":"settings","action":"add"}""")
            assertEquals(HttpStatusCode.OK, after.status, after.bodyAsText())
            assertEquals("no-store", after.headers[HttpHeaders.CacheControl])
        }
        assertEquals("2", count(views(alice, "settings").single()))
        assertEquals("0", count(views(bob, "settings").single()), "another reader's count is untouched")
    }

    @Test fun onlyTheViewsOwnDeclaredActionsRunAndOnlySafeTreesComeBack() = scenario {
        assertEquals(HttpStatusCode.Forbidden, act(alice, "counter", """{"slot":"settings","action":"add"}""", withOrigin = false).status)
        val undeclared = act(alice, "counter", """{"slot":"settings","action":"fly"}""")
        assertEquals(HttpStatusCode.UnprocessableEntity, undeclared.status)
        assertTrue("undeclared_view_action" in undeclared.bodyAsText())
        // The plugin answers with a part naming an action it never declared: the reader gets a failure, not the part.
        assertEquals(HttpStatusCode.BadGateway, act(alice, "counter", """{"slot":"settings","action":"break"}""").status)
        assertEquals(HttpStatusCode.Forbidden, act(alice, "owner", """{"slot":"settings","action":"go"}""").status)
        assertEquals(HttpStatusCode.NotFound, act(alice, "counter", """{"slot":"reader","action":"add","book":"x"}""").status)
        assertEquals(HttpStatusCode.NotFound, act(alice, "missing", """{"slot":"settings","action":"add"}""").status)
        assertEquals(HttpStatusCode.UnprocessableEntity, act(alice, "counter", """{"slot":"attic","action":"add"}""").status)
        assertEquals(HttpStatusCode.UnprocessableEntity, act(alice, "counter", """{"slot":"settings","action":"Add One"}""").status)
    }

    @Test fun theReaderSlotGetsTheChapterButNotTheTitleWithoutLibraryRead() = scenario { world ->
        val library = assertNotNull(world.setup.active)
        var book: String? = null
        repeat(150) {
            if (book == null) book = runCatching { library.search(alice, "Lantern").books.firstOrNull()?.id }.getOrNull()
                ?: runCatching { library.search(alice, "").books.firstOrNull()?.id }.getOrNull()
            if (book == null) delay(100)
        }
        val id = assertNotNull(book, "the fixture library lists a book")
        val shown = views(alice, "reader", "&book=$id&href=chapter-2.xhtml").single()
        val lines = shown["node"]!!.jsonObject["children"]!!.jsonArray.map { it.jsonObject["text"]!!.jsonPrimitive.content }
        assertEquals(listOf("title=withheld", "book=$id href=chapter-2.xhtml"), lines)
    }
}
