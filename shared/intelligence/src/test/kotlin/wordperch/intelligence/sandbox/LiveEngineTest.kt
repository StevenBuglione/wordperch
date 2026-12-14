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
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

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
            // On macOS and Windows the engine runs in the user's own virtual machine (#179).
            val vm = HostSystem.current() != HostSystem.LINUX
            val socket = EngineSocket(kind, Path.of(path), rootless = !vm, virtualMachine = vm, namedPipe = path.startsWith(EngineDiscovery.PIPE_PREFIX))
            val status = EngineDiscovery.detect(listOf(socket), allowRootful = false)
            assertIs<EngineStatus.Ready>(status, "$kind at the named socket")
            assertTrue(status.facts.rootless || status.facts.virtualMachine)
            println("live engine: ${status.facts}")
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

    private val egressBinary = System.getProperty("wordperch.test.egress")?.takeIf { it.isNotBlank() }?.let { Path.of(it) }

    /** The proxy built from the current source when `-Pwordperch.test.egress` names a build, else the lab's local image. */
    private fun egressImage(runtime: AgentRuntime, kind: EngineKind): String {
        egressBinary?.let { return runtime.buildEgressImage(it) }
        val image = runCatching { runtime.image("localhost/wordperch-egress:r3") }.getOrNull()
        assumeTrue("set -Pwordperch.test.egress or keep localhost/wordperch-egress:r3 on $kind", image != null)
        return image!!
    }

    private fun withProxy(kind: EngineKind, runtime: AgentRuntime, policy: EgressPolicy, block: (EgressProxy, String) -> Unit): EgressProxy {
        val proxy = runtime.startEgress(PROVIDER, egressImage(runtime, kind), policy)
        try {
            block(proxy, proxy.url.removePrefix("http://").replace(':', ' '))
        } finally {
            proxy.close()
            assertEquals(0, settled { runtime.count(PROVIDER, SandboxRole.PROXY) }, "$kind: the proxy is removed")
            for (network in listOf(runtime.internalNetwork(PROVIDER), runtime.egressNetwork(PROVIDER)))
                runtime.ready().api.call("DELETE", "/networks/$network", ok = setOf(204, 404, 409))
        }
        return proxy
    }

    /** Podman may still be finishing a removal when its API answers; wait up to ten seconds for a count of zero. */
    private fun settled(count: () -> Int): Int {
        val deadline = System.nanoTime() + 10_000_000_000L
        var now = count()
        while (now > 0 && System.nanoTime() < deadline) { Thread.sleep(200); now = count() }
        return now
    }

    private fun connect(host: String, target: String) =
        "printf 'CONNECT $host HTTP/1.1\\r\\nHost: $host\\r\\n\\r\\n' | nc -w 10 $target | head -1 | tr -d '\\r'"

    @Test
    fun theEgressProxyIsTheOnlyWayOutAndLogsEveryRequest() {
        for ((kind, runtime) in runtimes()) {
            val proxy = withProxy(kind, runtime, EgressPolicy(listOf("example.com"))) { proxy, target ->
                val script = listOf(
                    "echo \"allowed:$(${connect("example.com:443", target)})\"",
                    "echo \"other:$(${connect("github.com:443", target)})\"",
                    "echo \"port:$(${connect("example.com:80", target)})\"",
                    "nc -w 3 93.184.215.14 443 </dev/null && echo direct:open || echo direct:refused",
                ).joinToString("\n")
                val lines = run(runtime, script, network = SandboxNetwork.Internal(runtime.internalNetwork(PROVIDER), proxy.url)).lines()
                assertTrue(lines.any { it.startsWith("allowed:HTTP/1.1 200") }, "$kind: $lines")
                assertTrue("other:HTTP/1.1 403 Forbidden" in lines, "$kind: $lines")
                assertTrue("port:HTTP/1.1 403 Forbidden" in lines, "$kind: $lines")
                assertTrue("direct:refused" in lines, "$kind: $lines")
            }
            val decisions = proxy.events.filter { it.decision != null }
            assertEquals(listOf("allow example.com:443", "deny github.com:443", "deny example.com:80"),
                decisions.map { "${it.decision} ${it.host}:${it.port}" }, "$kind")
            assertTrue(decisions.all { it.time != null && it.provider == PROVIDER }, "$kind: $decisions")
            if (egressBinary != null) assertEquals("allowlist", decisions.first().mode, "$kind")
        }
    }

    @Test
    fun openWebAccessIsLoggedApartFromTheRecipesHosts() {
        assumeTrue("set -Pwordperch.test.egress to a build of the current proxy", egressBinary != null)
        for ((kind, runtime) in runtimes()) {
            val proxy = withProxy(kind, runtime, EgressPolicy(listOf("example.com"), openWeb = true)) { proxy, target ->
                val script = listOf(
                    "echo \"recipe:$(${connect("example.com:443", target)})\"",
                    "echo \"open:$(${connect("example.org:443", target)})\"",
                    "echo \"port:$(${connect("example.org:80", target)})\"",
                ).joinToString("\n")
                val lines = run(runtime, script, network = SandboxNetwork.Internal(runtime.internalNetwork(PROVIDER), proxy.url)).lines()
                assertTrue(lines.any { it.startsWith("recipe:HTTP/1.1 200") } && lines.any { it.startsWith("open:HTTP/1.1 200") }, "$kind: $lines")
                assertTrue("port:HTTP/1.1 403 Forbidden" in lines, "$kind: $lines")
            }
            assertEquals(listOf("allow example.com allowlist", "allow example.org open", "deny example.org null"),
                proxy.events.filter { it.decision != null }.map { "${it.decision} ${it.host} ${it.mode}" }, "$kind")
        }
    }

    @Test
    fun cancellingAnAgentClosesItsUpstreamConnection() {
        assumeTrue("set -Pwordperch.test.egress to a build of the current proxy", egressBinary != null)
        for ((kind, runtime) in runtimes()) {
            withProxy(kind, runtime, EgressPolicy(listOf("example.com"))) { proxy, target ->
                // The agent opens a tunnel and holds it, as a model stream does, until WordPerch cancels it (#159).
                val agent = runtime.start(SandboxRun(SandboxRole.AGENT, runtime.image("alpine:3.22"), listOf("/bin/sh", "-c",
                    "(printf 'CONNECT example.com:443 HTTP/1.1\\r\\nHost: example.com:443\\r\\n\\r\\n'; sleep 120) | nc $target"),
                    network = SandboxNetwork.Internal(runtime.internalNetwork(PROVIDER), proxy.url), provider = PROVIDER,
                    memoryMiB = 64, processes = 16))
                try {
                    val status = agent.inputStream.bufferedReader().readLine().orEmpty()
                    assertTrue(status.startsWith("HTTP/1.1 200"), "$kind: $status")
                } finally {
                    agent.destroy()
                }
                val deadline = System.nanoTime() + 10_000_000_000L
                while (proxy.events.none { it.event == "close" } && System.nanoTime() < deadline) Thread.sleep(100)
                val closed = proxy.events.singleOrNull { it.event == "close" }
                assertTrue(closed != null && closed.host == "example.com", "$kind: the upstream connection stays open after cancel")
                assertEquals(0, settled { runtime.count(PROVIDER, SandboxRole.AGENT) }, "$kind: the agent is gone")
            }
        }
    }

    /** The proxy containers of [PROVIDER], by id, straight from the engine. */
    private fun proxies(runtime: AgentRuntime): List<String> {
        val filter = java.net.URLEncoder.encode("""{"label":["${Sandbox.LABEL}=proxy","${Sandbox.LABEL}.provider=$PROVIDER"]}""", Charsets.UTF_8)
        return runtime.ready().api.json("GET", "/containers/json?filters=$filter").jsonArray
            .map { it.jsonObject["Id"]!!.jsonPrimitive.content }
    }

    @Test
    fun theServerKeepsItsProxyRunningAndReportsWhatItRefused() {
        assumeTrue("set -Pwordperch.test.egress to a build of the current proxy", egressBinary != null)
        for ((kind, runtime) in runtimes()) {
            val image = egressImage(runtime, kind)
            val supervisor = EgressSupervisor(runtime, { image }, { if (it == PROVIDER) EgressPolicy(listOf("example.com")) else null })
            try {
                val url = supervisor.url(PROVIDER)
                val first = proxies(runtime).single()
                // Something outside WordPerch stops the proxy.
                runtime.ready().api.call("POST", "/containers/$first/kill", ok = setOf(204, 409))
                val deadline = System.nanoTime() + 20_000_000_000L
                while (supervisor.states().single().status == EgressState.Status.RUNNING && System.nanoTime() < deadline) {
                    supervisor.check()
                    Thread.sleep(200)
                }
                val restarted = supervisor.states().single()
                assertEquals(EgressState.Status.RUNNING, restarted.status, "$kind: $restarted")
                assertEquals(1, restarted.restarts, "$kind")
                assertEquals("The proxy stopped", restarted.problem, "$kind")
                assertEquals(0, settled { proxies(runtime).count { it == first } }, "$kind: the stopped proxy is removed")
                assertTrue(proxies(runtime).single() != first, "$kind: a new proxy container")
                val now = supervisor.url(PROVIDER)
                println("$kind: proxy $url, after the restart $now")
                // The new proxy works, and what it refuses reaches the owner's view.
                val target = now.removePrefix("http://").replace(':', ' ')
                val script = listOf(
                    "echo \"allowed:$(${connect("example.com:443", target)})\"",
                    "echo \"other:$(${connect("github.com:443", target)})\"",
                ).joinToString("\n")
                val lines = run(runtime, script, network = SandboxNetwork.Internal(runtime.internalNetwork(PROVIDER), now)).lines()
                assertTrue(lines.any { it.startsWith("allowed:HTTP/1.1 200") } && "other:HTTP/1.1 403 Forbidden" in lines, "$kind: $lines")
                val seen = System.nanoTime() + 5_000_000_000L
                while (supervisor.states().single().refused < 1 && System.nanoTime() < seen) Thread.sleep(100)
                val state = supervisor.states().single()
                assertEquals(1L, state.admitted, "$kind: $state")
                assertEquals(listOf("CONNECT github.com 443 not-allowed"),
                    state.refusals.map { "${it.method} ${it.host} ${it.port} ${it.reason}" }, "$kind")
            } finally {
                supervisor.close()
                assertEquals(0, settled { runtime.count(PROVIDER, SandboxRole.PROXY) }, "$kind: the proxy is removed")
                for (network in listOf(runtime.internalNetwork(PROVIDER), runtime.egressNetwork(PROVIDER)))
                    runtime.ready().api.call("DELETE", "/networks/$network", ok = setOf(204, 404, 409))
            }
        }
    }

    /** `alpine:3.22` pinned by the digest this engine already holds, or null. Nothing is pulled. */
    private fun pinnedAlpine(runtime: AgentRuntime): String? {
        val digests = runCatching { runtime.ready().api.json("GET", "/images/alpine:3.22/json").jsonObject["RepoDigests"]!!.jsonArray }
            .getOrNull() ?: return null
        return digests.map { it.jsonPrimitive.content }.firstOrNull { "alpine@sha256:" in it }
            ?.let { "docker.io/library/alpine@" + it.substringAfter('@') }
    }

    @Test
    fun aRecipeImageIsBuiltFromAnApprovedBaseVerifiedBeforeUseAndRolledBack() {
        for ((kind, runtime) in runtimes()) {
            val base = pinnedAlpine(runtime)
            assumeTrue("keep alpine:3.22 on $kind", base != null)
            // A synthetic program; the base is approved for this test only.
            val program = "#!/bin/sh\necho \"synthetic agent $1\"\n".encodeToByteArray()
            val sha = java.security.MessageDigest.getInstance("SHA-256").digest(program).joinToString("") { "%02x".format(it) }
            val layout: (ByteArray) -> ImageLayout = { ImageLayout(listOf(TarEntry("opt", null, 0x1ed), TarEntry("opt/agent", it, 0x1ed)), listOf("/opt/agent")) }
            fun runs(image: String): String {
                val process = runtime.start(SandboxRun(SandboxRole.AGENT, image, listOf("ready"), provider = PROVIDER, memoryMiB = 64, processes = 16))
                try {
                    process.outputStream.close()
                    val output = process.inputStream.readAllBytes().decodeToString().trim()
                    assertTrue(process.waitFor(60, TimeUnit.SECONDS), "$kind: the program stops")
                    return output
                } finally {
                    process.destroy()
                }
            }
            val passes = SmokeTest { image -> if (runs(image) == "synthetic agent ready") emptyList() else listOf("The program did not answer") }
            val ledger = MemoryImageLedger()
            val images = RecipeImages(runtime, ledger, approvedBases = setOf(base!!))
            fun recipe(revision: String, from: String? = base) = ImageRecipe("wplivetest", "1.0.0", sha, revision, from)
            try {
                val unapproved = assertIs<ImageUpdate.Failed>(RecipeImages(runtime, ledger).update(recipe("r0"), { program }, layout, passes))
                assertEquals(listOf("The recipe's base image is not on the approved list"), unapproved.reasons, "$kind")
                val first = assertIs<ImageUpdate.Updated>(images.update(recipe("r1"), { program }, layout, passes), "$kind").image
                assertEquals(first, images.verified("wplivetest"))
                assertEquals("synthetic agent ready", runs(images.verified("wplivetest")), "$kind")
                // A candidate that fails its check never replaces the working image, and is removed.
                val failed = assertIs<ImageUpdate.Failed>(images.update(recipe("r2"), { program }, layout) { listOf("The canary was read") })
                assertEquals(first, failed.kept, "$kind")
                assertEquals(listOf(first), runtime.images(RuntimeStatus.PROGRAM_LABEL, "wplivetest"), "$kind")
                val second = assertIs<ImageUpdate.Updated>(images.update(recipe("r3"), { program }, layout, passes), "$kind")
                assertEquals(first, second.previous, "$kind")
                val described = images.describe("wplivetest")
                assertEquals(listOf("r3" to true, "r1" to true),
                    listOf(described.current!!, described.previous!!).map { it.facts!!.revision to it.verified }, "$kind")
                assertEquals(first, images.rollback("wplivetest"), "$kind")
                assertEquals("synthetic agent ready", runs(images.verified("wplivetest")), "$kind")
                println("$kind: built ${second.image} from $base, rolled back to $first")
            } finally {
                // A container that just stopped may hold its image for a moment.
                assertEquals(0, settled {
                    for (image in runtime.images(RuntimeStatus.PROGRAM_LABEL, "wplivetest")) runCatching { runtime.removeImage(image) }
                    runtime.images(RuntimeStatus.PROGRAM_LABEL, "wplivetest").size
                }, "$kind: nothing is left behind")
            }
        }
    }

    private val prepareBinary = System.getProperty("wordperch.test.prepare")?.takeIf { it.isNotBlank() }?.let { Path.of(it) }

    /** Claude's sign-in prints its address, then waits for the code the reader pastes (#175). */
    @Test
    fun aProgramGetsItsInputAfterItHasPrintedSomething() {
        for ((kind, runtime) in runtimes()) {
            val process = runtime.start(SandboxRun(SandboxRole.AGENT, runtime.image("alpine:3.22"),
                listOf("/bin/sh", "-c", "echo ready; read code; echo \"got:\$code\""), provider = PROVIDER, memoryMiB = 64, processes = 16))
            try {
                val output = process.inputStream.bufferedReader()
                assertEquals("ready", output.readLine(), "$kind")
                process.outputStream.write("code-123\n".encodeToByteArray())
                process.outputStream.flush()
                process.outputStream.close()
                assertEquals("got:code-123", output.readLine(), "$kind: " + process.errorStream.readNBytes(512).decodeToString())
                assertTrue(process.waitFor(30, TimeUnit.SECONDS), "$kind")
                assertEquals(0, process.exitValue(), "$kind")
            } finally {
                process.destroy()
            }
        }
    }

    @Test
    fun theBundledVolumeHelperPreparesAVolumeWithoutAShellImage() {
        assumeTrue("set -Pwordperch.test.prepare to a build of tools/dev/opencode/prepare", prepareBinary != null)
        for ((kind, runtime) in runtimes()) {
            val helper = PrepareImage.build(runtime, prepareBinary!!)
            assertEquals(prepareBinary.toFile().readBytes().let { b ->
                java.security.MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) } },
                runtime.labels(helper)[PrepareImage.LABEL], "$kind")
            val reader = "prepare-" + java.util.UUID.randomUUID()
            try {
                val volume = runtime.volume(PROVIDER, reader, helper)
                val out = run(runtime, "stat -c 'profile:%a:%u' /profile; echo note > /profile/note && echo written", volume = volume)
                assertEquals(listOf("profile:700:1000", "written"), out.lines().filter { it.isNotBlank() }, "$kind")
                // An image with its own root-owned /profile, as Claude's has, must not take the volume back (Docker's
                // copy-up of an empty volume did, #175). A read-only mount refuses every write.
                val base = pinnedAlpine(runtime)
                assumeTrue("alpine:3.22 with its digest on $kind", base != null)
                val image = runtime.buildImage("localhost/wordperch-livetest:profile-${java.util.UUID.randomUUID().toString().take(8)}",
                    listOf(TarEntry("profile", null, 0x1ed)), "1000:1000", listOf("/bin/sh", "-c"), from = base!!)
                try {
                    val fresh = "prepare-" + java.util.UUID.randomUUID()
                    try {
                        val second = runtime.volume(PROVIDER, fresh, helper)
                        fun inImage(script: String, readOnly: Boolean): String {
                            val process = runtime.start(SandboxRun(SandboxRole.AGENT, image, listOf(script), volume = second,
                                volumeReadOnly = readOnly, provider = PROVIDER, memoryMiB = 64, processes = 16))
                            process.outputStream.close()
                            val text = process.inputStream.readAllBytes().decodeToString()
                            assertTrue(process.waitFor(60, TimeUnit.SECONDS), "$kind")
                            return text
                        }
                        assertEquals("profile:700:1000 written", inImage("stat -c 'profile:%a:%u' /profile; echo a > /profile/a && echo written", false)
                            .lines().filter { it.isNotBlank() }.joinToString(" "), "$kind")
                        assertEquals("a refused", inImage("cat /profile/a; echo b > /profile/b 2>/dev/null && echo written || echo refused", true)
                            .lines().filter { it.isNotBlank() }.joinToString(" "), "$kind")
                    } finally {
                        runtime.removeVolume(PROVIDER, fresh)
                    }
                } finally {
                    runCatching { runtime.removeImage(image) }
                }
            } finally {
                runtime.removeVolume(PROVIDER, reader)
                runCatching { runtime.removeImage(helper) }
            }
        }
    }

    @Test
    fun anImportedVolumeBelongsToTheAgentsUser() {
        for ((kind, runtime) in runtimes()) {
            val image = runtime.image("alpine:3.22")
            val archive = Tar.write(listOf(TarEntry("folder", null, 0x1c0), TarEntry("folder/note", "synthetic-note".encodeToByteArray(), 0x180)))
            val volume = runtime.importVolume(PROVIDER, "synthetic-reader-import", image, archive)
            try {
                val lines = run(runtime, "stat -c '%n:%a:%u' /profile/folder /profile/folder/note; cat /profile/folder/note; echo", volume = volume).lines()
                assertEquals(listOf("/profile/folder:700:1000", "/profile/folder/note:600:1000", "synthetic-note"), lines.filter { it.isNotBlank() }, "$kind")
            } finally {
                runtime.removeVolume(PROVIDER, "synthetic-reader-import")
            }
        }
    }

    @Test
    fun aFileWrittenInTheSandboxIsReadBackThroughTheArchiveApi() {
        for ((kind, runtime) in runtimes()) {
            val image = runtime.image("alpine:3.22")
            val reader = "synthetic-reader-files"
            val volume = runtime.importVolume(PROVIDER, reader, image,
                Tar.write(listOf(TarEntry("auth.json", "synthetic-token".encodeToByteArray(), 0x180))))
            try {
                assertEquals("synthetic-token", runtime.readFile(PROVIDER, reader, image, "auth.json")?.decodeToString(), "$kind")
                run(runtime, "echo refreshed > /profile/auth.json", volume = volume)
                assertEquals("refreshed\n", runtime.readFile(PROVIDER, reader, image, "auth.json")?.decodeToString(), "$kind")
                assertEquals(null, runtime.readFile(PROVIDER, reader, image, "missing.json"), "$kind")
                // Reading changes nothing the agent's user relies on.
                val lines = run(runtime, "stat -c '%n:%a:%u' /profile /profile/auth.json", volume = volume).lines().filter { it.isNotBlank() }
                assertEquals(listOf("/profile:700:1000", "/profile/auth.json:600:1000"), lines, "$kind")
            } finally {
                runtime.removeVolume(PROVIDER, reader)
            }
        }
    }

    @Test
    fun anImageBuiltFromScratchCarriesItsLabels() {
        for ((kind, runtime) in runtimes()) {
            val id = runtime.buildImage("localhost/wordperch-livetest:1", listOf(TarEntry("etc", null, 0x1ed), TarEntry("etc/marker", "x".encodeToByteArray(), 0x1a4)),
                "1000:1000", listOf("/nothing"), mapOf("dev.wordperch.livetest" to "yes"))
            try {
                assertTrue(id.startsWith("sha256:"), "$kind")
                assertEquals("yes", runtime.labels(id)["dev.wordperch.livetest"], "$kind")
                assertEquals("image", runtime.labels(id)[Sandbox.LABEL], "$kind")
            } finally {
                runtime.ready().api.call("DELETE", "/images/localhost/wordperch-livetest:1?force=1", ok = setOf(200, 404, 409))
            }
        }
    }

    private companion object {
        const val PROVIDER = "livetest"
    }
}
