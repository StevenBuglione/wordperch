package wordperch.intelligence.sandbox

import java.net.URL
import java.net.URLClassLoader
import java.nio.file.Files
import java.security.MessageDigest
import java.time.Duration
import java.time.Instant
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

/** The daily, idle-only update schedule and the proxy that ships with the server, on the in-memory engine (#154). */
class ImageUpdatesTest {
    private val engine = FakeEngine()
    private val runtime = AgentRuntime(EngineStatus.Ready(EngineDiscovery.describe(EngineKind.PODMAN, EngineApi(engine)), EngineApi(engine), null), ByteArray(32))
    private val images = RecipeImages(runtime, MemoryImageLedger())
    private val program = "#!synthetic agent program\n".encodeToByteArray()
    private val digest = MessageDigest.getInstance("SHA-256").digest(program).joinToString("") { "%02x".format(it) }
    private var now = Instant.parse("2026-12-14T03:00:00Z")
    private var running = false
    private var smokeFailures = emptyList<String>()
    private var revision = "r1"
    private val plan get() = HarnessPlan(ImageRecipe("agent", "1.0.0", digest, revision), { program },
        { bytes -> ImageLayout(listOf(TarEntry("agent", bytes, 0x1ed)), listOf("/agent")) }, { smokeFailures })
    private val updates = ImageUpdates(images, { listOf(plan) }, { running }, { now })

    @Test
    fun theFirstCheckBuildsAndLaterChecksWaitADay() {
        assertEquals(UpdateRecord.Outcome.UPDATED, updates.tick().getValue("agent").outcome)
        now += Duration.ofHours(23)
        assertTrue(updates.tick().isEmpty(), "not due yet")
        now += Duration.ofHours(1)
        assertEquals(UpdateRecord.Outcome.UNCHANGED, updates.tick().getValue("agent").outcome)
        // A new recipe revision is built at the next daily check.
        revision = "r2"
        now += Duration.ofDays(1)
        val updated = updates.tick().getValue("agent")
        assertEquals(UpdateRecord.Outcome.UPDATED, updated.outcome)
        assertEquals(updated.image, images.current("agent"))
    }

    @Test
    fun anUpdateWaitsWhileTheProgramIsRunning() {
        running = true
        assertEquals(UpdateRecord.Outcome.WAITING_FOR_IDLE, updates.tick().getValue("agent").outcome)
        assertTrue(engine.builds.isEmpty(), "nothing is built under a running request")
        now += Duration.ofMinutes(10)
        assertTrue(updates.tick().isEmpty(), "retried after the retry interval, not before")
        running = false
        now += Duration.ofMinutes(5)
        assertEquals(UpdateRecord.Outcome.UPDATED, updates.tick().getValue("agent").outcome)
        // The owner's manual update also waits for idle.
        running = true
        assertEquals(UpdateRecord.Outcome.WAITING_FOR_IDLE, updates.checkNow("agent").outcome)
        assertFailsWith<SandboxRefused> { updates.checkNow("other") }
    }

    @Test
    fun aFailedCheckKeepsTheWorkingImageAndTellsTheOwnerWhy() {
        val working = updates.tick().getValue("agent").image
        revision = "r2"
        smokeFailures = listOf("Explain did not answer")
        now += Duration.ofDays(1)
        val failed = updates.tick().getValue("agent")
        assertEquals(UpdateRecord.Outcome.FAILED, failed.outcome)
        assertEquals(listOf("Explain did not answer"), failed.reasons)
        assertEquals(working, failed.image)
        assertEquals(failed, updates.last.getValue("agent"))
        assertEquals(working, images.current("agent"))
    }

    @Test
    fun theProxyShipsForTheEnginesArchitecture() {
        val folder = Files.createTempDirectory("egress-jar")
        try {
            Files.createDirectories(folder.resolve("wordperch/agent"))
            Files.writeString(folder.resolve("wordperch/agent/egress-linux-arm64"), "synthetic arm64 proxy")
            val loader = URLClassLoader(arrayOf<URL>(folder.toUri().toURL()), null)
            // An amd64 engine finds no amd64 build here; an arm64 engine (a Mac's Linux VM) uses the arm64 one.
            assertFailsWith<SandboxRefused> { runtime.buildBundledEgressImage(loader) }
            engine.architecture = "aarch64"
            val arm = AgentRuntime(EngineStatus.Ready(EngineDiscovery.describe(EngineKind.PODMAN, EngineApi(engine)), EngineApi(engine), null), ByteArray(32))
            assertEquals("arm64", arm.ready().facts.architecture)
            val image = arm.buildBundledEgressImage(loader)
            assertEquals("image", arm.labels(image)[Sandbox.LABEL])
            assertTrue(engine.builds.single().first.startsWith("localhost/wordperch-egress:"))
            engine.architecture = "s390x"
            val other = AgentRuntime(EngineStatus.Ready(EngineDiscovery.describe(EngineKind.PODMAN, EngineApi(engine)), EngineApi(engine), null), ByteArray(32))
            assertFailsWith<SandboxRefused> { other.buildBundledEgressImage(loader) }
        } finally {
            folder.toFile().deleteRecursively()
        }
    }
}
