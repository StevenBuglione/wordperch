package wordperch.intelligence.sandbox

import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.time.Duration
import java.time.Instant
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

/** The server's supervision of each provider's egress proxy (#176), against the in-memory engine. */
class EgressSupervisorTest {
    private val key = ByteArray(32) { it.toByte() }
    private val image = "sha256:" + "a".repeat(64)
    private val engine = FakeEngine()
    /** Each started proxy's output, held open as a running proxy's is, until the test closes it. */
    private val outputs = CopyOnWriteArrayList<PipedOutputStream>()
    private var now = Instant.parse("2026-12-14T12:00:00Z")
    private var hosts = listOf("anthropic.com", "*.anthropic.com")
    private var openWeb = false
    private val supervisor = EgressSupervisor(
        AgentRuntime(EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", true), EngineApi(engine), null), key),
        image = { image },
        policy = { provider -> if (provider == "claude") EgressPolicy(hosts, openWeb) else null },
        clock = { now },
        keep = 2,
    )

    init {
        engine.outputSource = {
            val held = PipedOutputStream()
            PipedInputStream(held, 1 shl 16).also { outputs += held }
        }
    }

    @AfterTest fun stop() = supervisor.close()

    private fun state() = supervisor.states(listOf("claude")).single { it.provider == "claude" }
    private fun cmd(index: Int) = engine.created[index]["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content }
    private fun eventually(what: String, test: () -> Boolean) {
        val deadline = System.nanoTime() + 5_000_000_000L
        while (!test()) {
            if (System.nanoTime() > deadline) throw AssertionError("timed out waiting for $what")
            Thread.sleep(10)
        }
    }

    @Test
    fun aProxyStartsWhenAnAgentFirstNeedsItAndReportsOnlyCountsAndRefusals() {
        val stopped = state()
        assertEquals(EgressState.Status.STOPPED, stopped.status)
        assertEquals(hosts, stopped.hosts)
        assertTrue(engine.created.isEmpty(), "nothing starts before an agent needs it")

        val url = supervisor.url("claude")
        assertEquals("http://10.89.0.2:3128", url)
        assertEquals(url, supervisor.url("claude"))
        assertEquals(1, engine.created.size, "a healthy proxy is reused")
        assertEquals(listOf("-listen", ":3128", "-allow", "anthropic.com,*.anthropic.com"), cmd(0))

        outputs[0].write(
            frame(1, """{"time":"t1","event":"open","id":1,"method":"CONNECT","host":"api.anthropic.com","port":"443","decision":"allow","mode":"allowlist"}""" + "\n") +
                frame(1, """{"time":"t2","event":"close","id":1,"host":"api.anthropic.com","port":"443","up":812,"down":4096,"ms":30}""" + "\n") +
                frame(1, """{"time":"t3","event":"refused","id":2,"method":"CONNECT","host":"github.com","port":"443","decision":"deny","reason":"not-allowed"}""" + "\n") +
                frame(1, """{"time":"t4","event":"refused","id":3,"method":"GET","host":"example.com","port":"80","decision":"deny","reason":"method"}""" + "\n") +
                frame(1, """{"time":"t5","event":"refused","id":4,"method":"CONNECT","host":"10.0.0.1","port":"443","decision":"deny","reason":"private-address"}""" + "\n"))
        eventually("three refusals") { state().refused == 3L }
        val running = state()
        assertEquals(EgressState.Status.RUNNING, running.status)
        assertEquals(1L, running.admitted)
        assertEquals(now, running.since)
        assertEquals(0, running.restarts)
        assertNull(running.problem)
        // Newest first, and only as many as the supervisor keeps.
        assertEquals(listOf(EgressRefusal("t5", "CONNECT", "10.0.0.1", "443", "private-address"),
            EgressRefusal("t4", "GET", "example.com", "80", "method")), running.refusals)

        supervisor.close()
        assertTrue(engine.containers.isEmpty(), "closing the server removes its proxies")
        assertEquals(EgressState.Status.STOPPED, state().status)
    }

    @Test
    fun aProviderWithoutDeclaredHostsGetsNoProxy() {
        val refused = assertFailsWith<SandboxRefused> { supervisor.url("unknown") }
        assertTrue("No hosts are declared" in refused.message!!)
        assertTrue(engine.created.isEmpty())
        assertEquals(EgressState.Status.FAILED, supervisor.states().single { it.provider == "unknown" }.status)
    }

    @Test
    fun aStoppedProxyIsRestartedAndAFailingStartWaitsLongerEachTime() {
        supervisor.url("claude")
        outputs[0].close() // the proxy exits
        eventually("the first proxy to stop") { engine.containers.isEmpty() }
        supervisor.check()
        assertEquals(2, engine.created.size)
        state().let {
            assertEquals(EgressState.Status.RUNNING, it.status)
            assertEquals(1, it.restarts)
            assertEquals("The proxy stopped", it.problem)
        }

        // Now the engine starts leaving proxies on an extra network, so every start is refused.
        engine.tamper = { inspect ->
            val settings = inspect["NetworkSettings"]!!.jsonObject
            val networks = settings["Networks"]!!.jsonObject
            if (networks.size < 2) inspect
            else JsonObject(inspect + ("NetworkSettings" to JsonObject(settings + ("Networks" to JsonObject(networks + ("bridge" to JsonObject(emptyMap())))))))
        }
        supervisor.check()
        state().let {
            assertEquals(EgressState.Status.FAILED, it.status)
            assertTrue(it.problem!!.startsWith("The proxy could not start"), it.problem)
            assertEquals(2, it.restarts)
        }
        val tries = engine.created.size
        supervisor.check()
        assertEquals(tries, engine.created.size, "a failed start waits before trying again")
        now += Duration.ofSeconds(1)
        supervisor.check()
        assertEquals(tries + 1, engine.created.size)
        now += Duration.ofSeconds(1)
        supervisor.check()
        assertEquals(tries + 1, engine.created.size, "the pause grows after each failure")
        now += Duration.ofSeconds(1)
        supervisor.check()
        assertEquals(tries + 2, engine.created.size)
        assertTrue(engine.containers.isEmpty(), "a refused proxy is never left behind")

        engine.tamper = { it }
        now += Duration.ofMinutes(5)
        supervisor.check()
        assertEquals(EgressState.Status.RUNNING, state().status)
        // An agent that needs the proxy does not wait out the pause.
        assertEquals("http://10.89.0.2:3128", supervisor.url("claude"))
    }

    @Test
    fun aProxyThatLeftItsNetworksIsReplaced() {
        supervisor.url("claude")
        val first = engine.containers.keys.single()
        engine.connected.getValue(first).clear() // no longer on the internal network
        supervisor.check()
        assertEquals(2, engine.created.size)
        assertTrue(first !in engine.containers)
        assertEquals("The proxy left its networks", state().problem)
        assertEquals(EgressState.Status.RUNNING, state().status)
    }

    @Test
    fun aChangedPolicyReplacesTheProxyWithoutCountingARestart() {
        supervisor.url("claude")
        hosts = listOf("anthropic.com", "hooks.example.org")
        openWeb = true
        supervisor.check()
        assertEquals(listOf("-listen", ":3128", "-allow", "anthropic.com,hooks.example.org", "-open"), cmd(1))
        assertEquals(1, engine.containers.size)
        state().let {
            assertEquals(0, it.restarts)
            assertEquals(listOf("anthropic.com", "hooks.example.org"), it.hosts)
            assertTrue(it.openWeb)
        }
        supervisor.check()
        assertEquals(2, engine.created.size, "an unchanged policy leaves the proxy alone")
    }
}
