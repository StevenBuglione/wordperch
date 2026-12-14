package wordperch.intelligence.sandbox

import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.StandardCopyOption
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

/**
 * What one agent program's image is built from (#177): the program, its version, the vendor's published SHA-256 of
 * the unmodified program, a [revision] that changes whenever the recipe does, and an optional base image pinned by
 * digest. The caller derives it from the provider's `HarnessRecipe`.
 */
data class ImageRecipe(
    val program: String,
    val version: String,
    val sha256: String,
    val revision: String,
    val baseImage: String? = null,
) {
    init {
        require(Regex("[a-z][a-z0-9-]{0,39}").matches(program)) { "program must be a lowercase word" }
        require(Regex("[0-9A-Za-z][0-9A-Za-z.+-]{0,39}").matches(version) && '+' !in version) { "version is invalid" }
        require(Regex("[0-9a-f]{64}").matches(sha256)) { "sha256 must be 64 lowercase hex digits" }
        require(Regex("[a-z0-9]{1,16}").matches(revision)) { "revision must be 1 to 16 lowercase letters or digits" }
        require(baseImage == null || Regex("[a-z0-9][a-z0-9._/-]{0,200}@sha256:[0-9a-f]{64}").matches(baseImage)) {
            "a base image must be pinned by digest"
        }
    }

    /** One tag per program, version and recipe revision. */
    val tag get() = "localhost/wordperch-$program:$version-$revision"
}

/**
 * Where a program's bytes come from: the vendor's official download, or a program already installed and verified
 * on this server. Whatever the source, the bytes must match the recipe's SHA-256 before anything is built.
 */
fun interface ProgramSource {
    fun fetch(recipe: ImageRecipe): ByteArray
}

/** A program already on this server, such as one Anthropic's own installer placed. Nothing is downloaded. */
class LocalProgram(private val path: Path) : ProgramSource {
    override fun fetch(recipe: ImageRecipe): ByteArray = Files.readAllBytes(path.toRealPath())
}

/** The files around the program, how to start it and any labels of the program's own. */
data class ImageLayout(
    val files: List<TarEntry>,
    val entrypoint: List<String>,
    val labels: Map<String, String> = emptyMap(),
    val user: String = SandboxRun.AGENT_USER,
)

/**
 * The qualification smoke test a candidate image must pass before it replaces the working one: for a provider,
 * a synthetic Explain, the canary files, a refused tool and the sign-in status. It returns what failed; an empty
 * list passes. A test that throws fails.
 */
fun interface SmokeTest {
    fun failures(image: String): List<String>
}

/** Which image each program runs, and the one before it for rollback. */
interface ImageLedger {
    @Serializable
    data class Entry(val current: String, val previous: String? = null)

    fun get(program: String): Entry?
    fun put(program: String, entry: Entry)
}

class MemoryImageLedger : ImageLedger {
    private val entries = mutableMapOf<String, ImageLedger.Entry>()
    @Synchronized override fun get(program: String) = entries[program]
    @Synchronized override fun put(program: String, entry: ImageLedger.Entry) { entries[program] = entry }
}

/** The ledger as one private JSON file, replaced atomically on every change. */
class FileImageLedger(private val file: Path) : ImageLedger {
    private val json = Json { ignoreUnknownKeys = true }

    @Synchronized private fun read(): Map<String, ImageLedger.Entry> {
        if (!Files.exists(file, LinkOption.NOFOLLOW_LINKS)) return emptyMap()
        require(Files.isRegularFile(file, LinkOption.NOFOLLOW_LINKS)) { "the image ledger must be a regular file" }
        return json.decodeFromString(Files.readString(file))
    }

    override fun get(program: String) = read()[program]

    @Synchronized override fun put(program: String, entry: ImageLedger.Entry) {
        val next = read() + (program to entry)
        Files.createDirectories(file.parent)
        val temporary = Files.createTempFile(file.parent, ".images", ".json",
            PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")))
        Files.writeString(temporary, json.encodeToString(next))
        Files.move(temporary, file, StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
    }
}

/** What an update did. A failed update never touches the working image; [reasons] are for the owner. */
sealed interface ImageUpdate {
    data class Updated(val image: String, val previous: String?) : ImageUpdate
    data class Unchanged(val image: String) : ImageUpdate
    data class Failed(val reasons: List<String>, val kept: String?) : ImageUpdate
}

/**
 * Builds, verifies, updates and rolls back agent images from recipes (#177). Every image is built locally through
 * [AgentRuntime.buildImage], `FROM scratch` or from a pinned base already on the engine; nothing is pulled. A
 * candidate replaces the working image only after its bytes match the recipe and it passes the smoke test. The
 * previous image is kept for [rollback]; older images of the program are removed.
 */
class RecipeImages(private val runtime: AgentRuntime, private val ledger: ImageLedger) {
    /** The image [program] runs now, if it is still on the engine and still labelled as that program. */
    fun current(program: String): String? {
        val image = ledger.get(program)?.current ?: return null
        return image.takeIf { present(it, program) }
    }

    fun update(recipe: ImageRecipe, source: ProgramSource, layout: (ByteArray) -> ImageLayout, smoke: SmokeTest): ImageUpdate {
        val entry = ledger.get(recipe.program)
        val working = entry?.current?.takeIf { present(it, recipe.program) }
        fun failed(vararg reasons: String) = ImageUpdate.Failed(reasons.toList(), working)
        val program = try { source.fetch(recipe) } catch (failure: Exception) {
            return failed("The program could not be fetched: ${failure.message?.take(200) ?: failure::class.simpleName}")
        }
        if (sha256(program) != recipe.sha256) return failed("The program does not match the recipe's SHA-256")
        val plan = layout(program)
        val labels = plan.labels + mapOf(
            RuntimeStatus.PROGRAM_LABEL to recipe.program,
            RuntimeStatus.VERSION_LABEL to recipe.version,
            REVISION_LABEL to recipe.revision,
            SHA256_LABEL to recipe.sha256,
        )
        val candidate = try {
            runtime.buildImage(recipe.tag, plan.files, plan.user, plan.entrypoint, labels, recipe.baseImage ?: "scratch")
        } catch (failure: Exception) {
            return failed("The image could not be built: ${failure.message?.take(200) ?: failure::class.simpleName}")
        }
        if (candidate == working) return ImageUpdate.Unchanged(candidate)
        val problems = try { smoke.failures(candidate) } catch (failure: Exception) {
            listOf("The smoke test stopped: ${failure.message?.take(200) ?: failure::class.simpleName}")
        }
        if (problems.isNotEmpty()) {
            if (candidate != entry?.previous) runCatching { runtime.removeImage(candidate) }
            return ImageUpdate.Failed(problems, working)
        }
        ledger.put(recipe.program, ImageLedger.Entry(candidate, working))
        prune(recipe.program, setOfNotNull(candidate, working))
        return ImageUpdate.Updated(candidate, working)
    }

    /** Switches [program] back to its previous image; the image it ran becomes the previous one. */
    fun rollback(program: String): String {
        val entry = ledger.get(program) ?: throw SandboxRefused("There is no image of $program to roll back")
        val previous = entry.previous?.takeIf { present(it, program) }
            ?: throw SandboxRefused("The previous image of $program is no longer on this server")
        ledger.put(program, ImageLedger.Entry(previous, entry.current))
        return previous
    }

    private fun present(image: String, program: String) =
        runCatching { runtime.labels(image)[RuntimeStatus.PROGRAM_LABEL] == program }.getOrDefault(false)

    /** Removes the program's other images. One still used by a container stays until the next update. */
    private fun prune(program: String, keep: Set<String>) {
        for (image in runCatching { runtime.images(RuntimeStatus.PROGRAM_LABEL, program) }.getOrDefault(emptyList())) {
            if (image !in keep) runCatching { runtime.removeImage(image) }
        }
    }

    companion object {
        const val REVISION_LABEL = "dev.wordperch.harness.revision"
        const val SHA256_LABEL = "dev.wordperch.harness.sha256"

        private fun sha256(bytes: ByteArray) = MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }
    }
}
