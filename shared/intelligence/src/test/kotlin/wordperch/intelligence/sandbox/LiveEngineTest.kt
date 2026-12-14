package wordperch.intelligence.sandbox

import java.nio.file.Path
import java.security.SecureRandom
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertTrue
import org.junit.Assume.assumeTrue

/**
 * The sandbox on the real engines of this computer, with the local `alpine:3.22` image and synthetic text only.
 * Skipped unless `-Pwordperch.test.engines` names the engine sockets. Nothing is downloaded.
 */
class LiveEngineTest {
    private val sockets = System.getProperty("wordperch.test.engines").orEmpty().split(',').filter { it.isNotBlank() }

    private fun runtimes(): List<Pair<EngineKind, AgentRuntime>> {
        assumeTrue("set -Pwordperch.test.engines to run the live sandbox checks", sockets.isNotEmpty())
        return sockets.map { path ->
            val kind = if ("podman" in path) EngineKind.PODMAN else EngineKind.DOCKER
            val status = EngineDiscovery.detect(listOf(EngineSocket(kind, Path.of(path), rootless = true)), allowRootful = false)
            assertIs<EngineStatus.Ready>(status, "$kind at the named socket")
            assertTrue(status.facts.rootless)
            kind to AgentRuntime(status, ByteArray(32).also(SecureRandom()::nextBytes))
        }
    }

    private fun run(runtime: AgentRuntime, script: String, stdin: String = "", volume: String? = null,
                    network: SandboxNetwork = SandboxNetwork.None): String {
        val process = runtime.start(SandboxRun(SandboxRole.AGENT, runtime.image("alpine:3.22"), listOf("/bin/sh", "-c", script),
            volume = volume, network = network, provider = PROVIDER, memoryMiB = 256, processes = 64))
        try {
            process.outputStream.use { it.write(stdin.encodeToByteArray()) }
            val output = process.inputStream.readAllBytes().decodeToString()
            assertTrue(process.waitFor(60, TimeUnit.SECONDS), "the container stops")
            assertEquals(0, process.exitValue(), output + process.errorStream.readAllBytes().decodeToString())
            return output
        } finally {
            process.destroy()
        }
    }

    private val probe = """
        echo "uid:$(id -u):$(id -g)"
        grep -E '^(CapEff|CapPrm|NoNewPrivs|Seccomp):' /proc/self/status | tr -d '\t '
        touch /probe 2>/dev/null && echo rootfs:writable || echo rootfs:readonly
        touch /work/probe && echo work:writable
        echo "pids:$(cat /sys/fs/cgroup/pids.max)"
        echo "memory:$(cat /sys/fs/cgroup/memory.max)"
        awk '${'$'}2=="00000000"{print "route:default"}' /proc/net/route
        test -e /var/run/docker.sock -o -e /run/podman/podman.sock -o -e /run/docker.sock && echo socket:present || echo socket:absent
        read line; echo "stdin:${'$'}line"
    """.trimIndent()

    @Test
    fun anAgentRunsUnprivilegedReadOnlyLimitedAndOffline() {
        for ((kind, runtime) in runtimes()) {
            val lines = run(runtime, probe, stdin = "synthetic question\n").lines()
            fun has(line: String) = assertTrue(line in lines, "$kind: expected $line in $lines")
            has("uid:1000:1000")
            has("CapEff:0000000000000000")
            has("CapPrm:0000000000000000")
            has("NoNewPrivs:1")
            has("Seccomp:2")
            has("rootfs:readonly")
            has("work:writable")
            has("pids:64")
            has("memory:${256L shl 20}")
            has("socket:absent")
            has("stdin:synthetic question")
            assertFalse("route:default" in lines, "$kind: no route out")
        }
    }

    @Test
    fun anAgentOnTheInternalNetworkHasNoRouteOut() {
        for ((kind, runtime) in runtimes()) {
            val network = runtime.internalNetwork(PROVIDER)
            try {
                val lines = run(runtime, probe, stdin = "x\n", network = SandboxNetwork.Internal(network, "http://egress.invalid:3128")).lines()
                assertTrue("stdin:x" in lines, "$kind: $lines")
                assertFalse("route:default" in lines, "$kind: the internal network has no default route")
                assertTrue(lines.any { it.startsWith("uid:1000") })
            } finally {
                runtime.ready().api.call("DELETE", "/networks/$network", ok = setOf(204, 404, 409))
            }
        }
    }

    @Test
    fun eachReaderKeepsTheirOwnVolumeAndNoOneElseSeesIt() {
        for ((kind, runtime) in runtimes()) {
            val image = runtime.image("alpine:3.22")
            val first = runtime.volume(PROVIDER, "synthetic-reader-a", image)
            val second = runtime.volume(PROVIDER, "synthetic-reader-b", image)
            try {
                val script = """
                    stat -c 'profile:%a:%u' /profile
                    cat /profile/note 2>/dev/null || echo note:absent
                    read line; echo "${'$'}line" > /profile/note
                """.trimIndent()
                assertEquals(listOf("profile:700:1000", "note:absent"), run(runtime, script, "note-for-a\n", first).lines().filter { it.isNotBlank() }, "$kind")
                assertEquals(listOf("profile:700:1000", "note:absent"), run(runtime, script, "note-for-b\n", second).lines().filter { it.isNotBlank() }, "$kind")
                assertEquals(listOf("profile:700:1000", "note-for-a"), run(runtime, script, "note-for-a\n", first).lines().filter { it.isNotBlank() }, "$kind")
            } finally {
                runtime.removeVolume(PROVIDER, "synthetic-reader-a")
                runtime.removeVolume(PROVIDER, "synthetic-reader-b")
            }
        }
    }

    @Test
    fun destroyStopsARunningAgentAndRemovesIt() {
        for ((kind, runtime) in runtimes()) {
            val process = runtime.start(SandboxRun(SandboxRole.AGENT, runtime.image("alpine:3.22"), listOf("/bin/sh", "-c", "echo started; sleep 300"),
                provider = PROVIDER, memoryMiB = 64, processes = 16))
            assertEquals("started", process.inputStream.bufferedReader().readLine(), "$kind")
            assertTrue(process.isAlive)
            process.destroyForcibly()
            assertTrue(process.waitFor(30, TimeUnit.SECONDS), "$kind: stopped")
            assertEquals(404, runtime.ready().api.call("GET", "/containers/${process.container}/json", ok = setOf(200, 404)).status, "$kind: removed")
        }
    }

    private companion object {
        const val PROVIDER = "livetest"
    }
}
