package wordperch.plugin.host

import com.sun.net.httpserver.HttpServer
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.Access
import wordperch.plugin.api.Caller
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginRequest
import java.net.InetSocketAddress
import java.nio.file.Files
import kotlin.io.path.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * What a plugin's context lets it do (#106): a fixture that holds only `network:127.0.0.1` tries each limit against a
 * stand-in server on this machine and reports what happened. Nothing leaves the machine.
 */
class PluginBoundaryTest {
    @get:Rule val temp = TemporaryFolder()
    private lateinit var host: PluginHost
    private lateinit var server: HttpServer

    @Before fun setUp() {
        server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0).apply {
            createContext("/ok") { it.sendResponseHeaders(200, 2); it.responseBody.use { body -> body.write("ok".toByteArray()) } }
            createContext("/redirect") { it.responseHeaders.add("Location", "/ok"); it.sendResponseHeaders(302, -1); it.close() }
            createContext("/large") { exchange ->
                val size = 4 * 1024 * 1024 + 1
                exchange.sendResponseHeaders(200, size.toLong())
                exchange.responseBody.use { body -> body.write(ByteArray(size) { 'x'.code.toByte() }) }
            }
            start()
        }
        host = PluginHost(temp.newFolder("plugins").toPath(), InMemoryPluginStateStore(), PluginHost.Options(allowLoopbackHttp = true))
        host.install(Files.readAllBytes(Path(requireNotNull(System.getProperty("fixture.boundary-lab")) { "Run through Gradle." })))
        host.approve("fixture.boundary", listOf("network:127.0.0.1"))
    }

    @After fun tearDown() { host.close(); server.stop(0) }

    private fun probe(): Map<String, String> = runBlocking {
        val endpoint = host.extensions(ExtensionPoint.Endpoints).single { it.use { e -> e.path } == "probe/{port}" }
        val answer = endpoint.use { it.handler(PluginRequest(Caller(Access.READER, "reader-1"), mapOf("port" to "${server.address.port}"), emptyMap(), null)) }
        (answer.body as JsonObject).mapValues { it.value.jsonPrimitive.content }
    }

    @Test fun aPluginGetsOnlyWhatTheOwnerGranted() {
        val seen = probe()
        assertEquals("PermissionDenied", seen["metadata"], "a metadata source needs library:read")
        assertEquals("PermissionDenied", seen["storage"], "storage needs the storage grant")
        assertTrue(host.extensions(ExtensionPoint.MetadataSources).isEmpty())
        assertEquals("status 200", seen["allowed"], "the one host it was granted answers")
        assertEquals("PermissionDenied", seen["unlistedHost"])
        assertEquals("PermissionDenied", seen["localhostByName"], "the grant names a host, not whatever resolves to it")
    }

    @Test fun itsRequestsAreHttpsWithoutCredentialsRedirectsOrLargeBodies() {
        val seen = probe()
        assertEquals("IllegalArgumentException", seen["plainHttpElsewhere"], "only https, besides this test's loopback stand-in")
        assertEquals("IllegalArgumentException", seen["credentials"])
        assertEquals("status 302", seen["redirect"], "a redirect is returned to the plugin, never followed to another host")
        assertEquals("IllegalStateException", seen["largeAnswer"], "answers are capped at 4 MiB")
        assertEquals("IllegalArgumentException", seen["largeRequest"], "requests are capped at 1 MiB")
    }
}
