package wordperch.server

import io.ktor.client.request.delete
import io.ktor.client.request.get
import io.ktor.client.request.header
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpStatusCode
import io.ktor.server.testing.testApplication
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.host.PluginHost
import wordperch.server.install.Store
import wordperch.server.plugins.PluginProviderSource
import wordperch.server.plugins.SqlitePluginStateStore
import wordperch.server.providers.ProviderRegistry
import java.nio.file.Files
import kotlin.io.path.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** Plugins installed, upgraded and removed through the admin API of one running server. */
class PluginServerTest {
    @get:Rule val directory = TemporaryFolder()
    private val origin = "https://wordperch.example.test"

    private fun fixture(name: String) = Files.readAllBytes(Path(requireNotNull(System.getProperty("fixture.$name"))))

    @Test fun pluginsChangeWhileTheServerKeepsRunning() = testApplication {
        val state = directory.newFolder("state").toPath()
        val assets = directory.newFolder("assets").toPath()
        val web = directory.newFolder("web").toPath()
        Files.writeString(web.resolve("index.html"), "<title>Plugin test</title>")
        val store = Store(state, assets)
        val pluginDir = state.resolve("plugins")
        val host = PluginHost(pluginDir, SqlitePluginStateStore(store))
        val registry = ProviderRegistry(emptyList(), PluginProviderSource(host)::providers)
        val code = store.issue(recovery = false)
        application { wordperch(store, WebConfig(setOf(origin), "", web), registry = registry, plugins = host) }

        val claimed = client.post("/api/v2/setup/claim") {
            header(HttpHeaders.Origin, origin)
            header(HttpHeaders.ContentType, "application/json")
            setBody("""{"name":"Fixture Owner","code":"$code"}""")
        }
        val owner = assertNotNull(claimed.headers[HttpHeaders.SetCookie]).substringBefore(';')

        suspend fun upload(jar: ByteArray): HttpResponse = client.post("/api/v2/admin/plugins") {
            header(HttpHeaders.Origin, origin)
            header(HttpHeaders.Cookie, owner)
            header(HttpHeaders.ContentType, "application/java-archive")
            setBody(jar)
        }
        suspend fun hello() = client.get("/api/v2/plugins/fixture.greeter/api/hello/Ada") { header(HttpHeaders.Cookie, owner) }
        fun json(text: String) = Json.parseToJsonElement(text).jsonObject

        // Only the owner may install.
        assertEquals(HttpStatusCode.Forbidden, client.post("/api/v2/admin/plugins") {
            header(HttpHeaders.Origin, origin)
            header(HttpHeaders.ContentType, "application/java-archive")
            setBody(fixture("greeter-v1"))
        }.status)

        val installed = upload(fixture("greeter-v1"))
        assertEquals(HttpStatusCode.Created, installed.status)
        assertEquals("AWAITING_APPROVAL", json(installed.bodyAsText())["status"]?.jsonPrimitive?.content)
        assertEquals(HttpStatusCode.NotFound, hello().status)

        val approved = client.post("/api/v2/admin/plugins/fixture.greeter/approve") {
            header(HttpHeaders.Origin, origin)
            header(HttpHeaders.Cookie, owner)
            header(HttpHeaders.ContentType, "application/json")
            setBody("""{"permissions":["storage"]}""")
        }
        assertEquals("ACTIVE", json(approved.bodyAsText())["status"]?.jsonPrimitive?.content)
        assertEquals("Hello, Ada", json(hello().bodyAsText())["greeting"]?.jsonPrimitive?.content)

        val views = json(client.get("/api/v2/plugin-views?slot=home") { header(HttpHeaders.Cookie, owner) }.bodyAsText())
        val node = views["views"]!!.jsonArray.single().jsonObject["node"]!!.jsonObject
        assertEquals("section", node["type"]?.jsonPrimitive?.content)
        assertEquals("Greeter", node["title"]?.jsonPrimitive?.content)

        // Upgrading replaces the code on the next request.
        assertEquals("ACTIVE", json(upload(fixture("greeter-v2")).bodyAsText())["status"]?.jsonPrimitive?.content)
        val upgraded = json(hello().bodyAsText())
        assertEquals("Hola, Ada", upgraded["greeting"]?.jsonPrimitive?.content)
        assertEquals("2", upgraded["calls"]?.jsonPrimitive?.content)

        // A second host on the same state, as after a server restart, resumes the approved plugin.
        PluginHost(pluginDir.resolveSibling("plugins-copy").also {
            Files.createDirectories(it)
            Files.copy(pluginDir.resolve("fixture.greeter.jar"), it.resolve("fixture.greeter.jar"))
            Files.setLastModifiedTime(it.resolve("fixture.greeter.jar"), java.nio.file.attribute.FileTime.fromMillis(0))
        }, SqlitePluginStateStore(store)).use { restarted ->
            assertEquals("ACTIVE", restarted.reconcile().single().status.name)
        }

        val listed = json(client.get("/api/v2/admin/plugins") { header(HttpHeaders.Cookie, owner) }.bodyAsText())
        assertEquals("2.0.0", listed["plugins"]!!.jsonArray.single().jsonObject["version"]?.jsonPrimitive?.content)

        assertEquals(HttpStatusCode.NoContent, client.delete("/api/v2/admin/plugins/fixture.greeter") {
            header(HttpHeaders.Origin, origin)
            header(HttpHeaders.Cookie, owner)
        }.status)
        assertEquals(HttpStatusCode.NotFound, hello().status)
        assertTrue(json(client.get("/api/v2/admin/plugins") { header(HttpHeaders.Cookie, owner) }.bodyAsText())["plugins"]!!.jsonArray.isEmpty())

        // A file that is not a plugin is refused with a reason.
        val refused = upload("not a jar".toByteArray())
        assertEquals(HttpStatusCode.UnprocessableEntity, refused.status)
        assertEquals("invalid_plugin", json(refused.bodyAsText())["code"]?.jsonPrimitive?.content)
        host.close()
    }
}
