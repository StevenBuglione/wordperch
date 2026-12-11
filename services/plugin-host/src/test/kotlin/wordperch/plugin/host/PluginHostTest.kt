package wordperch.plugin.host

import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.int
import kotlinx.serialization.json.jsonPrimitive
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.Access
import wordperch.plugin.api.Caller
import wordperch.plugin.api.ExtensionPoint
import wordperch.plugin.api.PluginRequest
import java.nio.file.Files
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import kotlin.io.path.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

class PluginHostTest {
    @get:Rule val temp = TemporaryFolder()
    private lateinit var directory: Path
    private lateinit var state: InMemoryPluginStateStore
    private lateinit var host: PluginHost
    private val reader = Caller(Access.READER, "reader-1")

    private fun fixture(name: String): Path = Path(requireNotNull(System.getProperty("fixture.$name")) { "Run through Gradle." })

    @Before fun setUp() {
        directory = temp.newFolder("plugins").toPath()
        state = InMemoryPluginStateStore()
        host = PluginHost(directory, state, PluginHost.Options(drainTimeout = 5.seconds))
    }

    @After fun tearDown() = host.close()

    private suspend fun hello(name: String): JsonObject {
        val endpoint = host.extensions(ExtensionPoint.Endpoints).single { it.use { e -> e.path } == "hello/{name}" }
        return endpoint.use { it.handler(PluginRequest(reader, mapOf("name" to name), emptyMap(), null)) }.body as JsonObject
    }

    @Test fun `a new plugin waits for the owner to approve its permissions`() {
        val info = host.install(Files.readAllBytes(fixture("greeter-v1")))
        assertEquals(PluginStatus.AWAITING_APPROVAL, info.status)
        assertEquals(listOf("storage"), info.permissions)
        assertTrue(host.extensions(ExtensionPoint.Endpoints).isEmpty())
        assertFailsWith<IllegalArgumentException> { host.approve("fixture.greeter", emptyList()) }
        assertEquals(PluginStatus.ACTIVE, host.approve("fixture.greeter", listOf("storage")).status)
    }

    @Test fun `install, upgrade and uninstall without restarting`() = runBlocking {
        host.install(Files.readAllBytes(fixture("greeter-v1")))
        host.approve("fixture.greeter", listOf("storage"))
        assertEquals("Hello, Ada", hello("Ada")["greeting"]?.jsonPrimitive?.content)
        assertEquals(1, hello("Ada")["version"]?.jsonPrimitive?.int)

        // New code under the same id replaces the old, and its storage carries over.
        assertEquals(PluginStatus.ACTIVE, host.install(Files.readAllBytes(fixture("greeter-v2"))).status)
        val upgraded = hello("Ada")
        assertEquals("Hola, Ada", upgraded["greeting"]?.jsonPrimitive?.content)
        assertEquals(3, upgraded["calls"]?.jsonPrimitive?.int)
        assertEquals("2.0.0", host.info("fixture.greeter")?.version)

        assertTrue(host.uninstall("fixture.greeter"))
        assertTrue(host.extensions(ExtensionPoint.Endpoints).isEmpty())
        assertEquals(null, state.record("fixture.greeter"))
        assertEquals(null, state.get("fixture.greeter", "calls"))
    }

    @Test fun `unloaded plugin code is released to the garbage collector`() {
        host.install(Files.readAllBytes(fixture("greeter-v1")))
        host.approve("fixture.greeter", listOf("storage"))
        runBlocking { hello("Ada") }
        host.install(Files.readAllBytes(fixture("greeter-v2")))
        host.uninstall("fixture.greeter")
        repeat(50) {
            if (host.retainedLoaders().isEmpty()) return
            System.gc()
            Thread.sleep(100)
        }
        error("Plugin class loaders were not collected: ${host.retainedLoaders()}")
    }

    @Test fun `a call in progress finishes on the old version during an upgrade`() = runBlocking {
        host.install(Files.readAllBytes(fixture("greeter-v1")))
        host.approve("fixture.greeter", listOf("storage"))
        val slow = host.extensions(ExtensionPoint.Endpoints).single { it.use { e -> e.path } == "slow" }
        val running = async(kotlinx.coroutines.Dispatchers.Default) {
            slow.use { it.handler(PluginRequest(reader, emptyMap(), emptyMap(), null)) }
        }
        delay(200.milliseconds)
        host.install(Files.readAllBytes(fixture("greeter-v2")))
        assertEquals(JsonPrimitive("finished by version 1"), running.await().body)
        assertFailsWith<PluginUnavailable> { slow.use { } }
        assertEquals(2, hello("Ada")["version"]?.jsonPrimitive?.int)
    }

    @Test fun `copying a JAR into the directory installs it, deleting it uninstalls`() = runBlocking {
        state.save(PluginRecord("fixture.greeter", enabled = true, granted = setOf("storage"), settings = emptyMap()))
        host.watch(poll = 200.milliseconds)
        Files.copy(fixture("greeter-v1"), directory.resolve("greeter.jar"))
        awaitStatus(PluginStatus.ACTIVE)
        assertEquals(1, hello("Ada")["version"]?.jsonPrimitive?.int)

        // Replacing the file in place upgrades the running plugin.
        val staged = directory.resolve(".incoming/next.jar")
        Files.copy(fixture("greeter-v2"), staged)
        Files.move(staged, directory.resolve("greeter.jar"), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
        repeat(100) { if (host.info("fixture.greeter")?.version == "2.0.0") return@repeat; delay(100) }
        assertEquals(2, hello("Ada")["version"]?.jsonPrimitive?.int)

        Files.delete(directory.resolve("greeter.jar"))
        repeat(100) { if (host.extensions(ExtensionPoint.Endpoints).isEmpty()) return@runBlocking; delay(100) }
        error("The plugin was not unloaded after its JAR was deleted.")
    }

    @Test fun `scheduled tasks run while the plugin runs and stop with it`() = runBlocking {
        host.install(Files.readAllBytes(fixture("greeter-v1")))
        host.approve("fixture.greeter", listOf("storage"))
        delay(2_500)
        val ticks = state.get("fixture.greeter", "ticks")?.toInt() ?: 0
        assertTrue(ticks >= 1, "expected the task to have run, saw $ticks")
        host.setEnabled("fixture.greeter", false)
        val stopped = state.get("fixture.greeter", "ticks")
        delay(1_500)
        assertEquals(stopped, state.get("fixture.greeter", "ticks"))
        assertEquals(PluginStatus.DISABLED, host.info("fixture.greeter")?.status)
    }

    @Test fun `a plugin cannot see the server's classes, and a failing plugin is contained`() {
        host.install(Files.readAllBytes(fixture("broken")))
        val info = host.approve("fixture.broken", emptyList())
        assertEquals(PluginStatus.FAILED, info.status)
        assertTrue(info.problem!!.contains("ClassNotFoundException"), info.problem)
        // The failure is remembered for this file, so the host does not retry it in a loop.
        assertEquals(PluginStatus.FAILED, host.reconcile().single().status)
    }

    @Test fun `a file that is not a plugin is reported, not loaded`() {
        Files.writeString(directory.resolve("notes.jar"), "not a jar")
        Files.setLastModifiedTime(directory.resolve("notes.jar"), java.nio.file.attribute.FileTime.fromMillis(0))
        val listed = host.reconcile().single()
        assertEquals(PluginStatus.INVALID, listed.status)
        assertFailsWith<InvalidPlugin> { host.install("not a jar".toByteArray()) }
    }

    @Test fun `a plugin without the storage grant cannot use storage`() = runBlocking {
        host.install(Files.readAllBytes(fixture("greeter-v1")))
        host.approve("fixture.greeter", listOf("storage"))
        // An owner revoking a permission sends the plugin back for approval rather than running it without.
        state.save(state.record("fixture.greeter")!!.copy(granted = emptySet()))
        host.reconcile()
        assertEquals(PluginStatus.AWAITING_APPROVAL, host.info("fixture.greeter")?.status)
        assertTrue(host.extensions(ExtensionPoint.Endpoints).isEmpty())
    }

    private suspend fun awaitStatus(status: PluginStatus) {
        repeat(100) {
            if (host.info("fixture.greeter")?.status == status) return
            delay(100)
        }
        error("Expected $status, saw ${host.list()}")
    }
}
