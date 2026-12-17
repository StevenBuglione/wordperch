package wordperch.intelligence.sandbox

import java.io.PipedInputStream
import java.io.PipedOutputStream
import java.nio.file.Path
import java.util.concurrent.TimeUnit
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

private val IMAGE = "sha256:" + "a".repeat(64)
private fun agent(network: SandboxNetwork = SandboxNetwork.None, volume: String? = "wp-agent-test-0123") =
    SandboxRun(SandboxRole.AGENT, IMAGE, listOf("agent", "--serve"), volume = volume, network = network, provider = "test")

private fun JsonObject.with(key: String, value: JsonElement?) = JsonObject(if (value == null) this - key else this + (key to value))
private fun JsonObject.host(key: String, value: JsonElement?) = with("HostConfig", this["HostConfig"]!!.jsonObject.with(key, value))
private fun strings(vararg values: String) = JsonArray(values.map { JsonPrimitive(it) })

class SandboxGateTest {
    private val internal = SandboxNetwork.Internal("wp-agent-test-int", "http://egress:3128")

    @Test
    fun everyRoleSpecPassesTheGateOnBothEngines() {
        for (kind in EngineKind.entries) {
            Sandbox.check(Sandbox.spec(agent(), kind), SandboxRole.AGENT)
            Sandbox.check(Sandbox.spec(agent(internal), kind), SandboxRole.AGENT)
            Sandbox.check(Sandbox.spec(SandboxRun(SandboxRole.PREPARE, IMAGE, listOf("ignored"), volume = "wp-agent-test-0123", provider = "test"), kind), SandboxRole.PREPARE)
            val proxy = SandboxRun(SandboxRole.PROXY, IMAGE, listOf("proxy"), network = SandboxNetwork.Outbound("wp-agent-test-out"), provider = "test")
            Sandbox.check(Sandbox.spec(proxy, kind), SandboxRole.PROXY)
        }
    }

    @Test
    fun theSpecCarriesEverySandboxSetting() {
        val spec = Sandbox.spec(agent(internal), EngineKind.DOCKER)
        val host = spec["HostConfig"]!!.jsonObject
        assertEquals("1000:1000", spec["User"]!!.jsonPrimitive.content)
        assertEquals("true", host["ReadonlyRootfs"].toString())
        assertEquals(strings("ALL"), host["CapDrop"])
        assertEquals(JsonArray(emptyList()), host["CapAdd"])
        assertEquals(strings("no-new-privileges"), host["SecurityOpt"])
        assertEquals(host["Memory"], host["MemorySwap"])
        assertEquals("wp-agent-test-int", host["NetworkMode"]!!.jsonPrimitive.content)
        assertTrue(spec["Env"]!!.jsonArray.any { it.jsonPrimitive.content == "HTTPS_PROXY=http://egress:3128" })
        assertEquals(setOf("/work", "/tmp"), host["Tmpfs"]!!.jsonObject.keys)
        assertTrue("uid=1000" in host["Tmpfs"]!!.jsonObject["/work"]!!.jsonPrimitive.content)
        // Podman's compatible API refuses tmpfs uid= and gid=.
        val podman = Sandbox.spec(agent(), EngineKind.PODMAN)["HostConfig"]!!.jsonObject["Tmpfs"]!!.jsonObject
        assertFalse("uid=" in podman["/work"]!!.jsonPrimitive.content)
        assertTrue("noexec" in podman["/work"]!!.jsonPrimitive.content)
    }

    private fun refused(role: SandboxRole = SandboxRole.AGENT, base: JsonObject = Sandbox.spec(agent(), EngineKind.PODMAN), change: (JsonObject) -> JsonObject) {
        assertFailsWith<SandboxRefused> { Sandbox.check(change(base), role) }
    }

    @Test
    fun theGateRefusesEveryWeakenedSetting() {
        refused { it.with("Image", JsonPrimitive("alpine:latest")) }
        refused { it.host("ReadonlyRootfs", JsonPrimitive(false)) }
        refused { it.host("ReadonlyRootfs", null) }
        refused { it.host("CapDrop", strings("NET_RAW")) }
        refused { it.host("CapAdd", strings("SYS_ADMIN")) }
        refused { it.host("CapAdd", strings("CHOWN")) }
        refused { it.host("SecurityOpt", strings()) }
        refused { it.host("SecurityOpt", strings("no-new-privileges", "seccomp=unconfined")) }
        refused { it.host("SecurityOpt", strings("no-new-privileges", "label=disable")) }
        refused { it.host("Privileged", JsonPrimitive(true)) }
        refused { it.host("Binds", strings("/var/run/docker.sock:/var/run/docker.sock")) }
        refused { it.host("Devices", JsonArray(listOf(JsonObject(mapOf("PathOnHost" to JsonPrimitive("/dev/kvm")))))) }
        refused { it.host("PidMode", JsonPrimitive("host")) }
        refused { it.host("UsernsMode", JsonPrimitive("host")) }
        refused { it.host("PidsLimit", null) }
        refused { it.host("PidsLimit", JsonPrimitive(-1)) }
        refused { it.host("Memory", JsonPrimitive(0)) }
        refused { it.host("MemorySwap", JsonPrimitive(-1)) }
        refused { it.with("Tty", JsonPrimitive(true)) }
        refused { it.with("User", JsonPrimitive("0:0")) }
        refused { it.with("User", JsonPrimitive("root")) }
        refused { it.with("User", null) }
        refused { it.host("NetworkMode", JsonPrimitive("bridge")) }
        refused { it.host("NetworkMode", JsonPrimitive("host")) }
        refused { it.host("NetworkMode", JsonPrimitive("wp-agent-test-out")) }
        refused { it.host("NetworkMode", JsonPrimitive("wp-agent-test-int")) } // no proxy
        refused { it.host("Tmpfs", JsonObject(mapOf("/home" to JsonPrimitive("rw")))) }
        refused { it.host("Mounts", JsonArray(listOf(JsonObject(mapOf("Type" to JsonPrimitive("bind"), "Source" to JsonPrimitive("/home"), "Target" to JsonPrimitive("/profile")))))) }
        refused { it.host("Mounts", JsonArray(listOf(JsonObject(mapOf("Type" to JsonPrimitive("volume"), "Source" to JsonPrimitive("someone-else"), "Target" to JsonPrimitive("/profile")))))) }
        refused { it.host("Mounts", JsonArray(listOf(JsonObject(mapOf("Type" to JsonPrimitive("volume"), "Source" to JsonPrimitive("wp-agent-x"), "Target" to JsonPrimitive("/etc")))))) }
        refused { it.host("Mounts", JsonArray(listOf(JsonObject(mapOf("Type" to JsonPrimitive("volume"), "Source" to JsonPrimitive("wp-agent-docker.sock"), "Target" to JsonPrimitive("/profile")))))) }
        refused { it.with("Env", strings("DOCKER_HOST=unix:///run/docker.sock")) }
        refused { it.with("Env", strings("CONTAINER_HOST=unix:///run/podman.sock")) }
        refused { it.with("Env", strings("SSH_AUTH_SOCK=/tmp/agent")) }
        refused { it.with("HostConfig", null) }
    }

    @Test
    fun preparationRunsOnlyTheFixedStepAndTheProxyHasNoVolume() {
        val prepare = Sandbox.spec(SandboxRun(SandboxRole.PREPARE, IMAGE, listOf("rm", "-rf", "/"), volume = "wp-agent-test-0123", provider = "test"), EngineKind.DOCKER)
        assertEquals(Sandbox.PREPARE_COMMAND, prepare["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content })
        refused(SandboxRole.PREPARE, prepare) { it.with("Cmd", strings("rm -rf /profile")) }
        refused(SandboxRole.PREPARE, prepare) { it.host("CapAdd", strings("CHOWN", "DAC_OVERRIDE")) }
        refused(SandboxRole.PREPARE, prepare) { it.host("NetworkMode", JsonPrimitive("wp-agent-test-int")) }
        // An agent spec is never accepted as preparation, and root is never accepted as an agent.
        refused(SandboxRole.PREPARE) { it }
        refused(SandboxRole.AGENT, prepare) { it }
        val proxy = Sandbox.spec(SandboxRun(SandboxRole.PROXY, IMAGE, listOf("proxy"), volume = "wp-agent-test-0123",
            network = SandboxNetwork.Outbound("wp-agent-test-out"), provider = "test"), EngineKind.DOCKER)
        refused(SandboxRole.PROXY, proxy) { it }
    }

    private fun inspected(spec: JsonObject, kind: EngineKind) = FakeEngine(kind).run {
        containers["c"] = spec
        kotlinx.serialization.json.Json.parseToJsonElement(exchange("GET", "/v1.41/containers/c/json").text()).jsonObject
    }

    private fun libpod(spec: JsonObject, kind: EngineKind) = FakeEngine(kind).run {
        containers["c"] = spec
        exchange("GET", "/v4.0.0/libpod/containers/c/json").takeIf { it.status == 200 }
            ?.let { kotlinx.serialization.json.Json.parseToJsonElement(it.text()).jsonObject }
    }

    @Test
    fun podmanCapabilitiesAreReadFromItsOwnApi() {
        val spec = Sandbox.spec(agent(), EngineKind.PODMAN)
        val compat = inspected(spec, EngineKind.PODMAN)
        val bounding = JsonObject(mapOf("BoundingCaps" to strings("CAP_NET_RAW"), "EffectiveCaps" to JsonArray(emptyList())))
        assertFailsWith<SandboxRefused> { Sandbox.verify(compat, spec, EngineKind.PODMAN, bounding) }
        assertFailsWith<SandboxRefused> { Sandbox.verify(compat, spec, EngineKind.PODMAN, null) }
        // Podman's list of named drops is not "ALL", so the compatible answer alone never passes as Docker's would.
        assertFailsWith<SandboxRefused> { Sandbox.verify(compat, spec, EngineKind.DOCKER) }
        val prepare = Sandbox.spec(SandboxRun(SandboxRole.PREPARE, IMAGE, emptyList(), volume = "wp-agent-test-0123", provider = "test"), EngineKind.PODMAN)
        Sandbox.verify(inspected(prepare, EngineKind.PODMAN), prepare, EngineKind.PODMAN, libpod(prepare, EngineKind.PODMAN))
    }

    @Test
    fun theReadBackAcceptsAFaithfulEngineAndRefusesADroppedSetting() {
        for (kind in EngineKind.entries) {
            for (spec in listOf(Sandbox.spec(agent(), kind), Sandbox.spec(agent(internal), kind))) {
                Sandbox.verify(inspected(spec, kind), spec, kind, libpod(spec, kind))
                assertFailsWith<SandboxRefused> { Sandbox.verify(inspected(spec, kind).host("ReadonlyRootfs", JsonPrimitive(false)), spec, kind, libpod(spec, kind)) }
                assertFailsWith<SandboxRefused> { Sandbox.verify(inspected(spec, kind).host("SecurityOpt", strings()), spec, kind, libpod(spec, kind)) }
                assertFailsWith<SandboxRefused> { Sandbox.verify(inspected(spec, kind).host("CapAdd", strings("CAP_SYS_ADMIN")), spec, kind, libpod(spec, kind)) }
                assertFailsWith<SandboxRefused> { Sandbox.verify(inspected(spec, kind).host("PidsLimit", JsonPrimitive(0)), spec, kind, libpod(spec, kind)) }
                assertFailsWith<SandboxRefused> { Sandbox.verify(inspected(spec, kind).with("Config", JsonObject(mapOf("User" to JsonPrimitive("0")))), spec, kind, libpod(spec, kind)) }
                assertFailsWith<SandboxRefused> {
                    // An image's own VOLUME would add a writable mount the request never asked for.
                    val extra = inspected(spec, kind)
                    Sandbox.verify(extra.with("Mounts", JsonArray(extra["Mounts"]!!.jsonArray + JsonObject(mapOf("Type" to JsonPrimitive("volume"), "Destination" to JsonPrimitive("/data"))))), spec, kind, libpod(spec, kind))
                }
                assertFailsWith<SandboxRefused> {
                    Sandbox.verify(inspected(spec, kind).with("NetworkSettings", JsonObject(mapOf("Networks" to JsonObject(mapOf("bridge" to JsonObject(emptyMap())))))), spec, kind, libpod(spec, kind))
                }
            }
        }
    }
}

class EngineDiscoveryTest {
    @Test
    fun aPendingCallLogAssertionSurvivesALaterRequest() {
        val engine = FakeEngine()
        engine.exchange("GET", "/version")
        val pending = engine.calls.iterator()
        engine.exchange("GET", "/info")
        assertEquals(listOf("/version"), pending.asSequence().map { it.path }.toList())
        assertEquals(listOf("/version", "/info"), engine.calls.map { it.path })
    }

    private val podman = EngineSocket(EngineKind.PODMAN, Path.of("/run/user/1000/podman/podman.sock"), rootless = true)
    private val docker = EngineSocket(EngineKind.DOCKER, Path.of("/run/user/1000/docker.sock"), rootless = true)
    private val rootful = EngineSocket(EngineKind.DOCKER, Path.of("/run/docker.sock"), rootless = false)

    private fun detect(
        sockets: List<EngineSocket>, engines: Map<EngineSocket, FakeEngine>, allowRootful: Boolean = false, owner: Int = 1000,
    ) = EngineDiscovery.detect(sockets, allowRootful, uid = 1000, present = { path -> engines.keys.any { it.path == path } },
        owner = { if (it.startsWith("/run/user")) owner else 0 }, transportFor = { engines.getValue(it) })

    @Test
    fun rootlessPodmanIsPreferredAndItsOwnApiConfirmsRootless() {
        val status = detect(listOf(podman, docker), mapOf(podman to FakeEngine(EngineKind.PODMAN), docker to FakeEngine(EngineKind.DOCKER)))
        assertIs<EngineStatus.Ready>(status)
        assertEquals(EngineFacts(EngineKind.PODMAN, "5.4.0", "1.41", rootless = true), status.facts)
        assertNull(status.warning)
    }

    @Test
    fun rootlessDockerIsUsedWhenPodmanIsMissing() {
        val status = detect(EngineDiscovery.candidates(Path.of("/run/user/1000")).filter { it.kind == EngineKind.DOCKER && it.rootless } + rootful,
            mapOf(docker to FakeEngine(EngineKind.DOCKER), rootful to FakeEngine(EngineKind.DOCKER, rootless = false)))
        assertIs<EngineStatus.Ready>(status)
        assertEquals(EngineKind.DOCKER, status.facts.kind)
        assertTrue(status.facts.rootless)
    }

    @Test
    fun aSocketOfAnotherUserOrAnEngineThatIsNotRootlessIsSkipped() {
        assertIs<EngineStatus.Unavailable>(detect(listOf(podman), mapOf(podman to FakeEngine()), owner = 1001))
        assertIs<EngineStatus.Unavailable>(detect(listOf(podman), mapOf(podman to FakeEngine(rootless = false))))
    }

    @Test
    fun rootfulIsRefusedUnlessAllowedAndThenAlwaysWarns() {
        val engines = mapOf(rootful to FakeEngine(EngineKind.DOCKER, rootless = false))
        val refused = detect(listOf(rootful), engines)
        assertIs<EngineStatus.Unavailable>(refused)
        assertTrue("rootful" in refused.reason)
        val allowed = detect(listOf(rootful), engines, allowRootful = true)
        assertIs<EngineStatus.Ready>(allowed)
        assertEquals(EngineDiscovery.ROOTFUL_WARNING, allowed.warning)
    }

    @Test
    fun noEngineMeansNeedsDockerOrPodman() {
        val status = detect(EngineDiscovery.candidates(Path.of("/run/user/1000")), emptyMap())
        assertEquals(EngineStatus.Unavailable("Needs Docker or Podman on your server"), status)
        // A relative runtime folder is ignored rather than resolved against the working folder.
        assertTrue(EngineDiscovery.candidates(Path.of("run")).none { it.rootless })
    }
}

class AgentRuntimeTest {
    private val key = ByteArray(32) { it.toByte() }
    private fun runtime(engine: FakeEngine) =
        AgentRuntime(EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", true), EngineApi(engine), null), key)

    /** #157: files reach a running agent's `/work` only on Podman, and an agent may reach named internal addresses directly. */
    @Test
    fun stagedFilesGoOnlyToPodmansWorkFolder() {
        val podman = FakeEngine(EngineKind.PODMAN)
        val running = PipedOutputStream()
        podman.outputSource = { PipedInputStream(running) }
        val runtime = runtime(podman)
        val id = runtime.start(agent()).container
        runtime.stage(id, Tar.write(listOf(TarEntry("shelf-notes.txt", "a synthetic note".encodeToByteArray(), 0x124))))
        assertEquals("a synthetic note", podman.staged.getValue(id).getValue("shelf-notes.txt").decodeToString())
        assertTrue(podman.calls.any { it.method == "PUT" && it.path.endsWith("/containers/$id/archive?path=%2Fwork") })
        assertFailsWith<SandboxRefused> { runtime.stage("../$id", ByteArray(0)) }
        running.close()

        val docker = FakeEngine(EngineKind.DOCKER)
        val onDocker = runtime(docker)
        val refused = assertFailsWith<SandboxRefused> { onDocker.stage(onDocker.start(agent()).container, ByteArray(1024)) }
        assertEquals("Staged files need Podman: Docker refuses copies into a read-only container", refused.message)
        assertTrue(docker.calls.none { it.method == "PUT" })

        fun env(network: SandboxNetwork) = Sandbox.spec(agent().copy(network = network), EngineKind.PODMAN)["Env"]!!.jsonArray
            .map { it.jsonPrimitive.content }.associate { it.substringBefore('=') to it.substringAfter('=') }
        val direct = env(SandboxNetwork.Internal("wp-agent-test-int", "http://10.89.0.3:3128", listOf("10.89.0.7")))
        assertEquals("localhost,127.0.0.1,::1,10.89.0.7", direct["NO_PROXY"])
        assertEquals("http://10.89.0.3:3128", direct["HTTPS_PROXY"])
        assertEquals("localhost,127.0.0.1,::1", env(SandboxNetwork.Internal("wp-agent-test-int", "http://10.89.0.3:3128"))["NO_PROXY"])
        assertFailsWith<IllegalArgumentException> { SandboxNetwork.Internal("wp-agent-test-int", "http://10.89.0.3:3128", listOf("tools.example")) }
    }

    @Test
    fun nothingStartsWithoutAnEngine() {
        val runtime = AgentRuntime(EngineStatus.Unavailable("Needs Docker or Podman on your server"), key)
        val failure = assertFailsWith<SandboxRefused> { runtime.start(agent()) }
        assertEquals("Needs Docker or Podman on your server", failure.message)
        assertFailsWith<SandboxRefused> { runtime.volume("test", "reader-1", IMAGE) }
    }

    @Test
    fun aStartIsGatedCreatedReadBackAttachedThenStarted() {
        val engine = FakeEngine().apply { output = frame(1, "hello ") + frame(2, "warn") + frame(1, "world") }
        val process = runtime(engine).start(agent())
        process.outputStream.use { it.write("synthetic question\n".encodeToByteArray()) }
        assertEquals("hello world", process.inputStream.readAllBytes().decodeToString())
        assertEquals("warn", process.errorStream.readAllBytes().decodeToString())
        assertTrue(process.waitFor(5, TimeUnit.SECONDS))
        assertEquals(0, process.exitValue())
        assertEquals("synthetic question\n", engine.stdin.toString())
        assertTrue(engine.stdinEnded)
        assertEquals(listOf("POST /containers/create", "GET /v4.0.0/libpod/containers/c0/json", "GET /containers/c0/json", "POST /containers/c0/attach", "POST /containers/c0/start",
            "POST /containers/c0/wait", "DELETE /containers/c0"), engine.paths)
        assertTrue(engine.calls.first().path.contains("name=wp-agent-test-agent-"))
    }

    @Test
    fun anEngineThatDropsASettingGetsItsContainerRemovedUnstarted() {
        val engine = FakeEngine().apply { tamper = { it.host("ReadonlyRootfs", JsonPrimitive(false)) } }
        assertFailsWith<SandboxRefused> { runtime(engine).start(agent()) }
        assertEquals(listOf("c0"), engine.removed)
        assertTrue(engine.started.isEmpty())
        assertTrue(engine.containers.isEmpty())
    }

    @Test
    fun aRefusedSpecNeverReachesTheEngine() {
        val engine = FakeEngine()
        assertFailsWith<SandboxRefused> { runtime(engine).start(agent().copy(user = "0:0")) }
        assertFailsWith<SandboxRefused> { runtime(engine).start(agent().copy(image = "alpine:3.22")) }
        assertFailsWith<SandboxRefused> { runtime(engine).start(agent(volume = "/var/run/docker.sock")) }
        assertFailsWith<SandboxRefused> { runtime(engine).start(agent().copy(provider = "../x")) }
        assertTrue(engine.calls.isEmpty())
    }

    @Test
    fun destroyKillsAndRemovesARunningContainer() {
        val held = PipedOutputStream()
        val source = PipedInputStream(held)
        val engine = FakeEngine().apply { outputSource = { source } }
        val process = runtime(engine).start(agent())
        assertTrue(process.isAlive)
        assertFailsWith<IllegalThreadStateException> { process.exitValue() }
        assertFalse(process.waitFor(50, TimeUnit.MILLISECONDS))
        process.destroyForcibly()
        held.close()
        assertTrue(process.waitFor(5, TimeUnit.SECONDS))
        assertEquals(listOf("c0"), engine.killed)
        assertEquals(listOf("c0"), engine.removed)
        assertEquals(0, process.descendants().count())
    }

    @Test
    fun readerVolumesAreNamedWithoutTheReaderAndPreparedOnce() {
        val engine = FakeEngine()
        val runtime = runtime(engine)
        val name = runtime.volume("test", "reader-1@example.invalid", IMAGE)
        assertTrue(name.startsWith("wp-agent-test-") && "reader" !in name && "example" !in name)
        assertEquals(name, runtime.volumeName("test", "reader-1@example.invalid"))
        assertNotEquals(name, runtime.volumeName("test", "reader-2@example.invalid"))
        assertNotEquals(name, runtime.volumeName("other", "reader-1@example.invalid"))
        assertNotEquals(name, AgentRuntime(runtime.ready(), ByteArray(32)).volumeName("test", "reader-1@example.invalid"))
        val prepare = engine.calls.single { it.path.contains("/containers/create") }.body!!.jsonObject
        assertEquals("0:0", prepare["User"]!!.jsonPrimitive.content)
        assertEquals(strings("CHOWN"), prepare["HostConfig"]!!.jsonObject["CapAdd"])
        assertEquals("none", prepare["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content)
        assertTrue(engine.containers.isEmpty())
        // A second use finds the volume and prepares nothing.
        val before = engine.calls.size
        runtime.volume("test", "reader-1@example.invalid", IMAGE)
        assertEquals(listOf("GET /volumes/$name"), engine.paths.drop(before))
        runtime.removeVolume("test", "reader-1@example.invalid")
        assertTrue(engine.volumes.isEmpty())
    }

    @Test
    fun aFailedPreparationLeavesNoVolume() {
        val engine = FakeEngine().apply { exitCode = 1 }
        assertFailsWith<SandboxRefused> { runtime(engine).volume("test", "reader-1", IMAGE) }
        assertTrue(engine.volumes.isEmpty())
        assertTrue(engine.containers.isEmpty())
    }

    @Test
    fun imagesAreLocalOnly() {
        val engine = FakeEngine()
        val runtime = runtime(engine)
        assertEquals("sha256:" + "a".repeat(64), runtime.image("localhost/agent:1"))
        assertEquals("sha256:" + "b".repeat(64), runtime.image("alpine:3.22"))
        assertFailsWith<SandboxRefused> { runtime.image("localhost/missing:1") }
        assertFailsWith<SandboxRefused> { runtime.image("../../containers/json") }
        assertFailsWith<SandboxRefused> { runtime.image("a/../../containers/json") }
        assertTrue(engine.paths.none { "/images/create" in it || "pull" in it })
    }

    @Test
    fun networksAreCreatedOnceWithTheRightIsolation() {
        val engine = FakeEngine()
        val runtime = runtime(engine)
        assertEquals("wp-agent-test-int", runtime.internalNetwork("test"))
        assertEquals("wp-agent-test-out", runtime.egressNetwork("test"))
        assertEquals(mapOf("wp-agent-test-int" to true, "wp-agent-test-out" to false), engine.networks)
        runtime.internalNetwork("test")
        assertEquals(2, engine.paths.count { it == "POST /networks/create" })
        engine.networks["wp-agent-test-int"] = false
        assertFailsWith<SandboxRefused> { runtime.internalNetwork("test") }
        val process = runtime.start(agent(SandboxNetwork.Internal("wp-agent-test-int", "http://egress:3128")).copy(volume = null))
        process.waitFor()
    }

    @Test
    fun sweepRemovesOnlyLabelledContainers() {
        val engine = FakeEngine()
        engine.containers["mine"] = Sandbox.spec(agent(), EngineKind.PODMAN)
        engine.containers["theirs"] = JsonObject(mapOf("Labels" to JsonObject(mapOf("other" to JsonPrimitive("x")))))
        assertEquals(1, runtime(engine).sweep())
        assertEquals(listOf("mine"), engine.removed)
    }

    @Test
    fun aSlowReaderHoldsTheContainerBackInsteadOfFillingMemory() {
        val pipe = Pipe(capacity = 8)
        val writer = Thread { repeat(4) { pipe.write(ByteArray(8) { 1 }) }; pipe.finish() }.apply { start() }
        Thread.sleep(100)
        assertTrue(writer.isAlive, "the writer waits while the pipe is full")
        assertEquals(32, pipe.input.readAllBytes().size)
        writer.join(2000)
        assertFalse(writer.isAlive)
        val abandoned = Pipe(capacity = 8)
        abandoned.input.close()
        abandoned.write(ByteArray(64)) // returns at once once nobody reads
    }
}

class EgressAndImagesTest {
    private val key = ByteArray(32) { it.toByte() }

    /** Keeps the fake proxy's output open, as a running proxy's is, until the test closes it. */
    private fun running(engine: FakeEngine): PipedOutputStream {
        val held = PipedOutputStream()
        val source = PipedInputStream(held, 1 shl 16)
        engine.outputSource = { source }
        return held
    }
    private fun runtime(engine: FakeEngine) =
        AgentRuntime(EngineStatus.Ready(EngineFacts(engine.kind, "5.4.0", "1.41", true), EngineApi(engine), null), key)

    @Test
    fun theProxyStartsOnTheEgressNetworkJoinsTheInternalOneAndLogsEveryRequest() {
        val engine = FakeEngine()
        val held = running(engine)
        held.write(frame(1, """{"event":"start","host":"example.com"}""" + "\n") +
            frame(1, """{"time":"2026-12-14T10:00:00.000Z","event":"open","id":1,"method":"CONNECT","host":"example.com","port":"443","decision":"allow","mode":"allowlist"}""" + "\n") +
            frame(1, """{"event":"refused","id":2,"host":"github.com","port":"443","decision":"deny","reason":"not-allowed"}""" + "\n"))
        val seen = java.util.concurrent.CopyOnWriteArrayList<EgressEvent>()
        val proxy = runtime(engine).startEgress("test", IMAGE, EgressPolicy(listOf("example.com", "*.example.org"))) { seen += it }
        val spec = engine.created.single()
        assertEquals("65534:65534", spec["User"]!!.jsonPrimitive.content)
        assertEquals("wp-agent-test-out", spec["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content)
        assertEquals(listOf("-listen", ":3128", "-allow", "example.com,*.example.org"), spec["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertTrue(spec["Env"]!!.jsonArray.none { "PROXY" in it.jsonPrimitive.content })
        assertEquals(mapOf("wp-agent-test-int" to true, "wp-agent-test-out" to false), engine.networks)
        assertEquals(setOf("wp-agent-test-int"), engine.connected.values.single())
        assertEquals("http://10.89.0.2:3128", proxy.url)
        assertTrue(proxy.running)
        held.close()
        proxy.close()
        assertEquals(listOf("allow example.com", "deny github.com"), proxy.events.filter { it.decision != null }.map { "${it.decision} ${it.host}" })
        assertEquals(3, seen.size)
        val opened = proxy.events.single { it.event == "open" }
        assertEquals(listOf("allowlist", "test", "2026-12-14T10:00:00.000Z"), listOf(opened.mode, opened.provider, opened.time))
        assertEquals(1L, opened.id)
        assertTrue(engine.containers.isEmpty())
    }

    @Test
    fun openWebIsOnlyEverAnExplicitPolicy() {
        val engine = FakeEngine()
        running(engine)
        runtime(engine).startEgress("test", IMAGE, EgressPolicy(emptyList(), openWeb = true)).close()
        assertEquals(listOf("-listen", ":3128", "-open"), engine.created.single()["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content })
        // The owner's open web access sits beside the recipe's hosts; the proxy logs which one admitted each request.
        running(engine)
        runtime(engine).startEgress("test", IMAGE, EgressPolicy(listOf("example.com"), openWeb = true)).close()
        assertEquals(listOf("-listen", ":3128", "-allow", "example.com", "-open"), engine.created.last()["Cmd"]!!.jsonArray.map { it.jsonPrimitive.content })
        for (bad in listOf(emptyList(), listOf("*"), listOf("10.0.0.1"), listOf("Example.com"), listOf("**.example.com"), listOf("example.com:443")))
            assertFailsWith<IllegalArgumentException> { EgressPolicy(bad) }
    }

    @Test
    fun aProxyOnTheWrongNetworksIsStoppedAndRefused() {
        val engine = FakeEngine()
        running(engine)
        // An engine that also leaves the proxy on a default network after it joins the internal one.
        engine.tamper = { inspect ->
            val settings = inspect["NetworkSettings"]!!.jsonObject
            val networks = settings["Networks"]!!.jsonObject
            if (networks.size < 2) inspect
            else inspect.with("NetworkSettings", JsonObject(settings + ("Networks" to JsonObject(networks + ("bridge" to JsonObject(emptyMap()))))))
        }
        val refused = assertFailsWith<SandboxRefused> { runtime(engine).startEgress("test", IMAGE, EgressPolicy(listOf("example.com"))) }
        assertTrue("bridge" in refused.message!!)
        assertTrue(engine.containers.isEmpty())
    }

    @Test
    fun imagesAreBuiltFromScratchWithoutPulling() {
        val engine = FakeEngine()
        val captured = mutableListOf<ByteArray>()
        val transport = object : EngineTransport by engine {
            override fun exchange(method: String, path: String, body: ByteArray?, timeoutSeconds: Long, contentType: String): EngineReply {
                if (path.contains("/build?")) {
                    captured += body!!
                    assertEquals(EngineTransport.TAR, contentType)
                    assertTrue("pull=0" in path && "t=localhost%2Fthing%3A1" in path)
                    engine.images["localhost/thing:1"] = "sha256:" + "e".repeat(64)
                    return EngineReply(200, """{"stream":"Step 1/5 : FROM scratch"}""".encodeToByteArray())
                }
                return engine.exchange(method, path, body, timeoutSeconds, contentType)
            }
        }
        val runtime = AgentRuntime(EngineStatus.Ready(EngineFacts(EngineKind.PODMAN, "5", "1.41", true), EngineApi(transport), null), key)
        val id = runtime.buildImage("localhost/thing:1", listOf(TarEntry("bin", null, 0x1ed), TarEntry("bin/tool", "x".encodeToByteArray(), 0x1ed)),
            "1000:1000", listOf("/bin/tool"), mapOf("dev.example.digest" to "abc"))
        assertEquals("sha256:" + "e".repeat(64), id)
        val text = captured.single().decodeToString()
        assertTrue("FROM scratch\nCOPY rootfs/ /\nUSER 1000:1000\n" in text)
        assertTrue("LABEL \"dev.example.digest\"=\"abc\"" in text && "ENTRYPOINT [\"/bin/tool\"]" in text)
        assertTrue("rootfs/bin/tool" in text)
        assertFailsWith<SandboxRefused> { runtime.buildImage("thing", emptyList(), "1000:1000", listOf("/x")) }
        assertFailsWith<SandboxRefused> { runtime.buildImage("localhost/../x:1", emptyList(), "1000:1000", listOf("/x")) }
    }

    @Test
    fun aFailedBuildIsReported() {
        val engine = FakeEngine()
        val transport = object : EngineTransport by engine {
            override fun exchange(method: String, path: String, body: ByteArray?, timeoutSeconds: Long, contentType: String) =
                if (path.contains("/build?")) EngineReply(200, "{\"stream\":\"x\"}\n{\"error\":\"no space\"}".encodeToByteArray())
                else engine.exchange(method, path, body, timeoutSeconds, contentType)
        }
        val runtime = AgentRuntime(EngineStatus.Ready(EngineFacts(EngineKind.DOCKER, "5", "1.41", true), EngineApi(transport), null), key)
        assertFailsWith<EngineFailure> { runtime.buildImage("localhost/thing:1", emptyList(), "1000:1000", listOf("/x")) }
    }

    @Test
    fun importedFilesAreUnpackedInsideTheSandboxByTheAgentsUser() {
        val engine = FakeEngine()
        val runtime = runtime(engine)
        val archive = Tar.write(listOf(TarEntry("note", "synthetic".encodeToByteArray(), 0x180)))
        val name = runtime.importVolume("test", "reader-1", IMAGE, archive)
        assertEquals(name, runtime.volumeName("test", "reader-1"))
        val unpack = engine.created.last()
        assertEquals("1000:1000", unpack["User"]!!.jsonPrimitive.content)
        assertEquals("none", unpack["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content)
        assertEquals(listOf("/bin/tar"), unpack["Entrypoint"]!!.jsonArray.map { it.jsonPrimitive.content })
        assertEquals(archive.toList(), engine.stdin.toByteArray().toList())
        assertFailsWith<SandboxRefused> { runtime.importVolume("test", "reader-1", IMAGE, archive) }
        engine.exitCode = 2
        assertFailsWith<SandboxRefused> { runtime.importVolume("test", "reader-2", IMAGE, archive) }
        assertFalse(runtime.hasVolume("test", "reader-2"))
    }

    @Test
    fun aFileIsReadBackFromAVolumeWithoutRunningAnything() {
        val engine = FakeEngine()
        val runtime = runtime(engine)
        assertNull(runtime.readFile("test", "reader-1", IMAGE, "auth.json"), "a reader without a volume has no files")
        val volume = runtime.volume("test", "reader-1", IMAGE)
        engine.volumeFiles[volume] = mutableMapOf("auth.json" to "{\"synthetic\":1}".encodeToByteArray())
        val started = engine.started.size
        assertEquals("{\"synthetic\":1}", runtime.readFile("test", "reader-1", IMAGE, "auth.json")!!.decodeToString())
        assertNull(runtime.readFile("test", "reader-1", IMAGE, "missing.json"))
        // Read through gated agent containers that are never started, have no network and are removed.
        assertEquals(started, engine.started.size)
        for (spec in engine.created.takeLast(2)) {
            assertEquals("1000:1000", spec["User"]!!.jsonPrimitive.content)
            assertEquals("none", spec["HostConfig"]!!.jsonObject["NetworkMode"]!!.jsonPrimitive.content)
        }
        assertTrue(engine.containers.isEmpty())
        for (bad in listOf("../auth.json", "/profile/auth.json", "a//b", "")) {
            assertFailsWith<IllegalArgumentException> { runtime.readFile("test", "reader-1", IMAGE, bad) }
        }
        // A link or an oversized file coming back is refused, never followed or cut short.
        val link = Tar.write(listOf(TarEntry("auth.json", ByteArray(0), 0x1a4))).also { it[156] = '2'.code.toByte() }
        assertFailsWith<SandboxRefused> { Tar.read(link, 1024) }
        assertFailsWith<SandboxRefused> { Tar.read(Tar.write(listOf(TarEntry("big", ByteArray(2048), 0x1a4))), 1024) }
        assertEquals(listOf("a/b"), Tar.read(Tar.write(listOf(TarEntry("a", null, 0x1ed), TarEntry("a/b", "hi".encodeToByteArray(), 0x1a4))), 16).map { it.path })
    }

    @Test
    fun tarEntriesAreFilesAndFoldersOnlyInsideTheArchive() {
        val bytes = Tar.write(listOf(TarEntry("a", null, 0x1ed), TarEntry("a/b", "hi".encodeToByteArray(), 0x1a4, 1000, 1000)))
        assertEquals(0, bytes.size % 512)
        assertEquals("a/", bytes.copyOfRange(0, 2).decodeToString())
        assertEquals('5'.code.toByte(), bytes[156])
        assertEquals("0001750", bytes.copyOfRange(512 + 108, 512 + 115).decodeToString())
        for (bad in listOf("/etc/passwd", "../x", "a/../../x", "")) assertFailsWith<IllegalArgumentException> { TarEntry(bad, null, 0) }
    }
}
