package wordperch.intelligence.sandbox

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.io.OutputStream
import java.nio.file.Path
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * A named pipe in memory. It reads the request the transport writes, then answers from [routes] by method and path.
 * Detection tests use it as every engine, so they need no real socket, pipe or engine.
 */
class FakePipe(private val routes: (String, String) -> Pair<Int, String>) {
    val requests = mutableListOf<String>()
    var inputEnded = false
    var closed = 0

    fun open(@Suppress("UNUSED_PARAMETER") pipe: String): PipeConnection = object : PipeConnection {
        private val sent = ByteArrayOutputStream()
        private var reply: InputStream? = null

        private fun reply(): InputStream = reply ?: run {
            val head = sent.toByteArray().decodeToString()
            requests += head.substringBefore("\r\n")
            val (method, path) = head.substringBefore("\r\n").split(' ').let { it[0] to it[1] }
            val (status, body) = routes(method, path.removePrefix("/v1.41").substringBefore('?'))
            val upgrade = "Upgrade: tcp" in head
            val text = if (upgrade) "HTTP/1.1 $status Switched\r\nConnection: Upgrade\r\n\r\n$body"
            else "HTTP/1.1 $status OK\r\nContent-Length: ${body.encodeToByteArray().size}\r\n\r\n$body"
            ByteArrayInputStream(text.encodeToByteArray()).also { reply = it }
        }

        override val input = object : InputStream() {
            override fun read() = reply().read()
            override fun read(b: ByteArray, off: Int, len: Int) = reply().read(b, off, len)
        }
        override val output: OutputStream = sent
        override fun endInput() { inputEnded = true }
        override fun close() { closed++ }
    }

    fun transport() = NamedPipeTransport(EngineDiscovery.PIPE_PREFIX + "fake", ::open)

    companion object {
        fun engine(version: String, components: String, securityOptions: String, libpodRootless: Boolean? = null) = FakePipe { method, path ->
            when {
                method == "GET" && path == "/version" -> 200 to """{"Version":"$version","ApiVersion":"1.41","Arch":"aarch64","Components":[$components]}"""
                method == "GET" && path == "/info" -> 200 to """{"SecurityOptions":$securityOptions}"""
                path == "/v4.0.0/libpod/info" && libpodRootless != null -> 200 to """{"host":{"security":{"rootless":$libpodRootless}}}"""
                else -> 404 to "{}"
            }
        }

        /** Docker Desktop: dockerd runs as root inside its own virtual machine. */
        fun dockerDesktop() = engine("29.3.1", """{"Name":"Engine"}""", """["name=seccomp,profile=builtin","name=cgroupns"]""")

        /** Podman machine: rootless inside its virtual machine, said only by Podman's own API. */
        fun podmanMachine() = engine("5.6.0", """{"Name":"Podman Engine"}""", """["name=seccomp,profile=default"]""", libpodRootless = true)

        /** A socket file left behind by an engine that is not running: every connection fails. */
        fun silent() = FakePipe { _, _ -> throw java.io.IOException("connection refused") }
    }
}

class EngineDetectionTest {
    private val home = Path.of("/Users/reader")
    private val tmp = Path.of("/var/folders/xy/abc/T")
    private val mac = EngineDiscovery.macCandidates(home, tmp)
    private val dockerDesktopSocket = home.resolve(".docker/run/docker.sock")
    private val podman5Socket = tmp.resolve("podman/podman-machine-default-api.sock")

    private fun detect(
        sockets: List<EngineSocket>, engines: Map<Path, FakePipe>, owner: Int = 501, allowRootful: Boolean = false,
    ) = EngineDiscovery.detect(sockets, allowRootful, uid = 501, present = { it in engines },
        owner = { if (it.toString().startsWith(EngineDiscovery.PIPE_PREFIX)) error("a pipe has no owner") else owner },
        transportFor = { engines.getValue(it.path).transport() })

    @Test
    fun theSystemDecidesWhereToLook() {
        assertEquals(HostSystem.MACOS, HostSystem.of("Mac OS X"))
        assertEquals(HostSystem.WINDOWS, HostSystem.of("Windows 11"))
        assertEquals(HostSystem.LINUX, HostSystem.of("Linux"))

        val linux = EngineDiscovery.standard(HostSystem.LINUX, env = { if (it == "XDG_RUNTIME_DIR") "/run/user/1000" else null }, home = "/home/reader")
        assertEquals(EngineDiscovery.candidates(Path.of("/run/user/1000")), linux)
        assertTrue(linux.none { it.virtualMachine || it.namedPipe })

        val macos = EngineDiscovery.standard(HostSystem.MACOS, env = { if (it == "TMPDIR") "$tmp/" else null }, home = home.toString())
        assertEquals(listOf(podman5Socket, home.resolve(".local/share/containers/podman/machine/podman.sock"),
            home.resolve(".local/share/containers/podman/machine/applehv/podman.sock"),
            home.resolve(".local/share/containers/podman/machine/qemu/podman.sock"), dockerDesktopSocket), macos.map { it.path })
        assertTrue(macos.all { it.virtualMachine && !it.namedPipe && !it.rootless })
        // The shared link in /var/run may lead to another user's engine, so it is never a candidate.
        assertTrue(macos.none { it.path.startsWith("/var/run") || it.path.startsWith("/run") })

        val windows = EngineDiscovery.standard(HostSystem.WINDOWS, env = { null }, home = "C:\\Users\\reader")
        assertEquals(listOf("podman-machine-default", "dockerDesktopLinuxEngine", "docker_engine").map { EngineDiscovery.PIPE_PREFIX + it },
            windows.map { it.path.toString() })
        assertTrue(windows.all { it.virtualMachine && it.namedPipe })
    }

    @Test
    fun relativeOrMissingFoldersAreNeverResolvedAgainstTheWorkingFolder() {
        assertTrue(EngineDiscovery.standard(HostSystem.MACOS, env = { if (it == "TMPDIR") "tmp" else null }, home = "reader").isEmpty())
        assertTrue(EngineDiscovery.standard(HostSystem.MACOS, env = { null }, home = null).isEmpty())
        assertTrue(EngineDiscovery.standard(HostSystem.LINUX, env = { if (it == "XDG_RUNTIME_DIR") "run" else null }, home = null).none { it.rootless })
    }

    @Test
    fun dockerDesktopOnMacIsReadyWithoutTheRootfulWarning() {
        val status = detect(mac, mapOf(dockerDesktopSocket to FakePipe.dockerDesktop()))
        assertIs<EngineStatus.Ready>(status)
        assertEquals(EngineFacts(EngineKind.DOCKER, "29.3.1", "1.41", rootless = false, virtualMachine = true, architecture = "arm64"), status.facts)
        // Root in Docker Desktop's machine is not root on this Mac, so this is not the rootful case and needs no consent.
        assertNull(status.warning)
    }

    @Test
    fun podmanMachineIsPreferredOverDockerDesktop() {
        val status = detect(mac, mapOf(dockerDesktopSocket to FakePipe.dockerDesktop(), podman5Socket to FakePipe.podmanMachine()))
        assertIs<EngineStatus.Ready>(status)
        assertEquals(EngineFacts(EngineKind.PODMAN, "5.6.0", "1.41", rootless = true, virtualMachine = true, architecture = "arm64"), status.facts)
    }

    @Test
    fun aMacSocketOfAnotherUserIsSkipped() {
        val engine = FakePipe.dockerDesktop()
        assertEquals(EngineStatus.Unavailable(EngineDiscovery.NONE), detect(mac, mapOf(dockerDesktopSocket to engine), owner = 502))
        assertTrue(engine.requests.isEmpty(), "nothing is sent to another user's engine")
    }

    @Test
    fun anEngineThatIsInstalledButNotRunningSaysSoAndNothingStarts() {
        val status = detect(mac, mapOf(dockerDesktopSocket to FakePipe.silent()))
        assertEquals(EngineStatus.Unavailable(EngineDiscovery.NOT_RUNNING), status)
        val runtime = AgentRuntime(status, ByteArray(32))
        val refused = assertFailsWith<SandboxRefused> {
            runtime.start(SandboxRun(SandboxRole.AGENT, "sha256:" + "a".repeat(64), listOf("/bin/true"), provider = "test"))
        }
        assertEquals(EngineDiscovery.NOT_RUNNING, refused.message)
        // With nothing installed at all, the reason stays the general one.
        assertEquals(EngineStatus.Unavailable(EngineDiscovery.NONE), detect(mac, emptyMap()))
    }

    @Test
    fun windowsPipesNeedNoOwnerAndPodmanAnsweringForDockerIsNamedPodman() {
        val pipes = EngineDiscovery.windowsCandidates()
        val dockerEngine = pipes.last().path
        val status = detect(pipes, mapOf(dockerEngine to FakePipe.podmanMachine()))
        assertIs<EngineStatus.Ready>(status)
        assertEquals(EngineKind.PODMAN, status.facts.kind)
        assertTrue(status.facts.virtualMachine)
        assertNull(status.warning)

        val desktop = detect(pipes, mapOf(pipes[1].path to FakePipe.dockerDesktop(), dockerEngine to FakePipe.dockerDesktop()))
        assertIs<EngineStatus.Ready>(desktop)
        assertEquals(EngineKind.DOCKER, desktop.facts.kind)
    }

    @Test
    fun aLinuxEngineIsNeverTreatedAsAVirtualMachine() {
        val socket = EngineSocket(EngineKind.DOCKER, Path.of("/run/docker.sock"), rootless = false)
        val refused = detect(listOf(socket), mapOf(socket.path to FakePipe.dockerDesktop()))
        assertIs<EngineStatus.Unavailable>(refused)
        assertTrue("rootful" in refused.reason)
        val allowed = detect(listOf(socket), mapOf(socket.path to FakePipe.dockerDesktop()), allowRootful = true)
        assertIs<EngineStatus.Ready>(allowed)
        assertFalse(allowed.facts.virtualMachine)
        assertEquals(EngineDiscovery.ROOTFUL_WARNING, allowed.warning)
    }

    @Test
    fun theUserIdIsFoundWithoutProc() {
        assertTrue(EngineDiscovery.currentUid() >= 0)
    }
}

class NamedPipeTransportTest {
    @Test
    fun aRequestIsOneHttpExchangeOverItsOwnConnection() {
        val pipe = FakePipe { method, path -> if (method == "GET" && path == "/version") 200 to """{"Version":"1"}""" else 404 to "" }
        val api = EngineApi(pipe.transport())
        assertEquals("1", api.json("GET", "/version").toString().substringAfter(":\"").substringBefore('"'))
        assertEquals(listOf("GET /v1.41/version HTTP/1.1"), pipe.requests)
        assertEquals(1, pipe.closed)
        assertFailsWith<EngineFailure> { api.call("GET", "/missing") }
    }

    @Test
    fun aChunkedReplyIsJoined() {
        val connection = object : PipeConnection {
            override val input = ByteArrayInputStream("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\n{\"a\r\n4\r\n\":1}\r\n0\r\n\r\n".encodeToByteArray())
            override val output = ByteArrayOutputStream()
            override fun endInput() = Unit
            override fun close() = Unit
        }
        val reply = NamedPipeTransport(EngineDiscovery.PIPE_PREFIX + "x") { connection }.exchange("GET", "/v1.41/info")
        assertEquals("""{"a":1}""", reply.text())
    }

    @Test
    fun attachingSwitchesTheConnectionAndEndsInputWithoutClosingIt() {
        val pipe = FakePipe { _, _ -> 101 to "output" }
        val stream = pipe.transport().upgrade("/v1.41/containers/c0/attach?stream=1")
        assertEquals("output", stream.input.readAllBytes().decodeToString())
        stream.endInput()
        assertTrue(pipe.inputEnded)
        assertEquals(0, pipe.closed)
        stream.close()
        assertEquals(1, pipe.closed)
    }

    @Test
    fun onlyAPipeNameIsAcceptedAndAFailedConnectionIsAnEngineFailure() {
        assertFailsWith<IllegalArgumentException> { NamedPipeTransport("/run/docker.sock") }
        val transport = NamedPipeTransport(EngineDiscovery.PIPE_PREFIX + "absent") { throw java.io.FileNotFoundException("no pipe") }
        assertFailsWith<EngineFailure> { transport.exchange("GET", "/v1.41/version") }
        assertFailsWith<EngineFailure> { transport.upgrade("/v1.41/containers/c0/attach") }
    }
}
