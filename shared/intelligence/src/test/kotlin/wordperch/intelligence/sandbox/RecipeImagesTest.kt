package wordperch.intelligence.sandbox

import java.nio.file.Files
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Recipe images on the in-memory engine, with a synthetic program (#177). Nothing is downloaded. */
class RecipeImagesTest {
    private val engine = FakeEngine()
    private val runtime = AgentRuntime(EngineStatus.Ready(EngineFacts(EngineKind.PODMAN, "5", "1.41", true), EngineApi(engine), null), ByteArray(32))
    private val ledger = MemoryImageLedger()
    private val images = RecipeImages(runtime, ledger)
    private val program = "#!synthetic agent program\n".encodeToByteArray()
    private val digest = MessageDigest.getInstance("SHA-256").digest(program).joinToString("") { "%02x".format(it) }
    private val source = ProgramSource { program }
    private val layout: (ByteArray) -> ImageLayout = { bytes ->
        ImageLayout(listOf(TarEntry("opt", null, 0x1ed), TarEntry("opt/agent", bytes, 0x1ed)), listOf("/opt/agent"), mapOf("dev.example.extra" to "yes"))
    }
    private val passes = SmokeTest { emptyList() }
    private fun recipe(revision: String, sha256: String = digest, base: String? = null) = ImageRecipe("agent", "1.2.3", sha256, revision, base)

    @Test
    fun aRecipeBuildsALabelledImageFromScratchAndBecomesCurrent() {
        val update = assertIs<ImageUpdate.Updated>(images.update(recipe("r1"), source, layout, passes))
        assertNull(update.previous)
        assertEquals(update.image, images.current("agent"))
        val (tag, containerfile) = engine.builds.single()
        assertEquals("localhost/wordperch-agent:1.2.3-r1", tag)
        assertTrue(containerfile.startsWith("FROM scratch\n"))
        assertEquals(mapOf("dev.wordperch.agent" to "image", "dev.example.extra" to "yes", RuntimeStatus.PROGRAM_LABEL to "agent",
            RuntimeStatus.VERSION_LABEL to "1.2.3", RecipeImages.REVISION_LABEL to "r1", RecipeImages.SHA256_LABEL to digest), runtime.labels(update.image))
        // The same recipe again changes nothing.
        assertEquals(ImageUpdate.Unchanged(update.image), images.update(recipe("r1"), source, layout, passes))
    }

    @Test
    fun aProgramThatDoesNotMatchTheRecipeIsNeverBuilt() {
        val failed = assertIs<ImageUpdate.Failed>(images.update(recipe("r1", "0".repeat(64)), source, layout, passes))
        assertEquals(listOf("The program does not match the recipe's SHA-256"), failed.reasons)
        assertTrue(engine.builds.isEmpty())
        val unreachable = assertIs<ImageUpdate.Failed>(images.update(recipe("r1"), { error("no network") }, layout, passes))
        assertTrue(unreachable.reasons.single().startsWith("The program could not be fetched"))
        assertNull(images.current("agent"))
    }

    @Test
    fun aFailedUpdateKeepsTheWorkingImageAndRemovesTheCandidate() {
        val working = assertIs<ImageUpdate.Updated>(images.update(recipe("r1"), source, layout, passes)).image
        val failed = assertIs<ImageUpdate.Failed>(images.update(recipe("r2"), source, layout) { listOf("Explain did not answer") })
        assertEquals(listOf("Explain did not answer"), failed.reasons)
        assertEquals(working, failed.kept)
        assertEquals(working, images.current("agent"))
        assertEquals(listOf(working), runtime.images(RuntimeStatus.PROGRAM_LABEL, "agent"))
        // A smoke test that stops, or a build the engine refuses, fails the same way.
        val stopped = assertIs<ImageUpdate.Failed>(images.update(recipe("r3"), source, layout) { error("container exited") })
        assertTrue(stopped.reasons.single().startsWith("The smoke test stopped"))
        engine.buildError = "no space left on device"
        val refused = assertIs<ImageUpdate.Failed>(images.update(recipe("r4"), source, layout, passes))
        assertTrue(refused.reasons.single().startsWith("The image could not be built"))
        assertEquals(working, images.current("agent"))
    }

    @Test
    fun theImageBeforeIsKeptForRollbackAndOlderOnesAreRemoved() {
        val first = assertIs<ImageUpdate.Updated>(images.update(recipe("r1"), source, layout, passes)).image
        val second = assertIs<ImageUpdate.Updated>(images.update(recipe("r2"), source, layout, passes))
        assertEquals(first, second.previous)
        val third = assertIs<ImageUpdate.Updated>(images.update(recipe("r3"), source, layout, passes))
        assertEquals(setOf(second.image, third.image), runtime.images(RuntimeStatus.PROGRAM_LABEL, "agent").toSet())
        assertEquals(second.image, images.rollback("agent"))
        assertEquals(second.image, images.current("agent"))
        // Rolling back again returns to the newer image.
        assertEquals(third.image, images.rollback("agent"))
        assertFailsWith<SandboxRefused> { images.rollback("other") }
    }

    @Test
    fun rollbackNeedsThePreviousImageStillPresent() {
        val first = assertIs<ImageUpdate.Updated>(images.update(recipe("r1"), source, layout, passes)).image
        assertFailsWith<SandboxRefused> { images.rollback("agent") }
        images.update(recipe("r2"), source, layout, passes)
        engine.images.entries.removeIf { it.value == first }
        assertFailsWith<SandboxRefused> { images.rollback("agent") }
    }

    @Test
    fun aBaseImageMustBePinnedAndAlreadyLocal() {
        val base = "localhost/base@sha256:" + "e".repeat(64)
        val missing = assertIs<ImageUpdate.Failed>(images.update(recipe("r1", base = base), source, layout, passes))
        assertTrue("not on this server" in missing.reasons.single())
        engine.images[base] = "sha256:" + "e".repeat(64)
        assertIs<ImageUpdate.Updated>(images.update(recipe("r1", base = base), source, layout, passes))
        assertTrue(engine.builds.last().second.startsWith("FROM $base\n"))
        assertFailsWith<IllegalArgumentException> { recipe("r1", base = "debian:stable") }
        assertFailsWith<SandboxRefused> { runtime.buildImage("localhost/x:1", emptyList(), "1000:1000", listOf("/x"), from = "debian:stable") }
    }

    @Test
    fun onlyImagesWordPerchBuiltAreEverRemoved() {
        assertFailsWith<SandboxRefused> { runtime.removeImage("localhost/agent:1") }
        for (bad in listOf("Agent", "a b", "")) assertFailsWith<IllegalArgumentException> { ImageRecipe(bad, "1", digest, "r1") }
        assertFailsWith<IllegalArgumentException> { ImageRecipe("agent", "1", digest, "R-1") }
    }

    @Test
    fun theLedgerIsAPrivateFileThatSurvivesARestart() {
        val folder = Files.createTempDirectory("ledger")
        try {
            val file = folder.resolve("images.json")
            FileImageLedger(file).put("agent", ImageLedger.Entry("sha256:" + "1".repeat(64), "sha256:" + "2".repeat(64)))
            FileImageLedger(file).put("other", ImageLedger.Entry("sha256:" + "3".repeat(64)))
            assertEquals(ImageLedger.Entry("sha256:" + "1".repeat(64), "sha256:" + "2".repeat(64)), FileImageLedger(file).get("agent"))
            assertEquals("rw-------", PosixFilePermissions.toString(Files.getPosixFilePermissions(file)))
        } finally {
            folder.toFile().deleteRecursively()
        }
    }
}
