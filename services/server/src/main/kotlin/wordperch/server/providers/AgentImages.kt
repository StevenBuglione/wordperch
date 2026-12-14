package wordperch.server.providers

import wordperch.intelligence.claude.ClaudeAccount
import wordperch.intelligence.claude.ClaudeBinaries
import wordperch.intelligence.claude.ClaudeContainers
import wordperch.intelligence.claude.ClaudeInstall
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.FileImageLedger
import wordperch.intelligence.sandbox.HarnessPlan
import wordperch.intelligence.sandbox.ImageLayout
import wordperch.intelligence.sandbox.ImageUpdates
import wordperch.intelligence.sandbox.ProgramImages
import wordperch.intelligence.sandbox.ProgramSource
import wordperch.intelligence.sandbox.RecipeImages
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.intelligence.sandbox.SandboxRole
import wordperch.intelligence.sandbox.SmokeTest
import wordperch.intelligence.sandbox.UpdateRecord
import java.nio.file.Path
import java.security.SecureRandom
import java.util.UUID
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit

/**
 * The agent images the server keeps (#154): the owner's update schedule and its last result for each program.
 * [schedule] is `daily` (the default: a check once a day, applied only while the program is idle) or `manual`
 * (only when the owner asks).
 */
internal interface AgentImages {
    val schedule: String
    /** The last check of each program, by program id. */
    fun last(): Map<String, UpdateRecord>
    /** The owner's manual update: queued, so the request returns at once. False when no recipe has that id. */
    fun request(program: String): Boolean
    /** Each program's current and previous image with what it was built from (#177). */
    fun images(): Map<String, ProgramImages> = emptyMap()
    /**
     * The owner's rollback to [program]'s previous image, checked before it is used (#177). Null when no recipe has
     * that id; throws [SandboxRefused] when there is nothing usable to go back to.
     */
    fun rollback(program: String): String? = null

    companion object {
        const val DAILY = "daily"
        const val MANUAL = "manual"

        /** No engine or no recipes: nothing to update. */
        fun none(schedule: String = DAILY) = object : AgentImages {
            override val schedule = schedule
            override fun last() = emptyMap<String, UpdateRecord>()
            override fun request(program: String) = false
        }

        /** Base images a recipe may build from, each pinned by digest. None is approved yet: every image is built from scratch. */
        val APPROVED_BASES: Set<String> = emptySet()

        /** The schedule the operator chose, `WORDPERCH_AGENT_UPDATES=daily|manual`. Anything else is refused. */
        fun schedule(env: Map<String, String>): String = when (val value = env["WORDPERCH_AGENT_UPDATES"]?.trim().orEmpty()) {
            "", DAILY -> DAILY
            MANUAL -> MANUAL
            else -> throw IllegalArgumentException("WORDPERCH_AGENT_UPDATES must be daily or manual, not $value")
        }

        /**
         * The server's own service: the engine at its standard place, the ledger in [state], and the recipes from
         * [plans]. Without a rootless engine there is nothing to update.
         */
        fun system(env: Map<String, String>, state: Path, plans: (AgentRuntime) -> List<HarnessPlan> = ::builtInPlans): AgentImages {
            val schedule = schedule(env)
            val status = runCatching { EngineDiscovery.detect(EngineDiscovery.standard(env = { env[it]?.takeIf(String::isNotBlank) }), allowRootful = false) }
                .getOrNull() as? EngineStatus.Ready ?: return none(schedule)
            // Only temporary smoke-test volumes are named with this key; readers' volumes use the server's own.
            val runtime = AgentRuntime(status, ByteArray(32).also(SecureRandom()::nextBytes))
            return Managed(runtime, RecipeImages(runtime, FileImageLedger(state.resolve("agent-images.json")), APPROVED_BASES), { plans(runtime) }, schedule)
        }

        /** The recipes WordPerch supplies (#88). Claude's needs the vendor download, which is not enabled yet. */
        fun builtInPlans(runtime: AgentRuntime): List<HarnessPlan> = listOfNotNull(ClaudeProvider.DECLARATION.recipe?.let { recipe ->
            HarnessPlan(recipe.imageRecipe(), VendorDownload.PENDING, refusedLayout(VendorDownload.WAITING),
                SmokeTest { listOf(VendorDownload.WAITING) })
        })
    }

    /** [RecipeImages] on its schedule. A manual request runs on the same single thread as the schedule. */
    class Managed(
        private val runtime: AgentRuntime,
        images: RecipeImages,
        plans: () -> List<HarnessPlan>,
        override val schedule: String,
    ) : AgentImages, AutoCloseable {
        private val updates = ImageUpdates(images, plans, busy = { runtime.count(it, SandboxRole.AGENT) > 0 })
        private val worker = Executors.newSingleThreadExecutor { Thread(it, "agent-image-requests").apply { isDaemon = true } }
        private val programs = plans

        init {
            if (schedule == DAILY) updates.start()
        }

        override fun last() = updates.last

        override fun request(program: String): Boolean {
            if (programs().none { it.recipe.program == program }) return false
            worker.execute { runCatching { updates.checkNow(program) } }
            return true
        }

        override fun images() = updates.images()

        override fun rollback(program: String): String? {
            if (programs().none { it.recipe.program == program }) return null
            return updates.rollback(program)
        }

        /** Waits for queued requests. Tests only. */
        fun settle() { worker.submit {}.get(5, TimeUnit.MINUTES) }

        override fun close() {
            updates.close()
            worker.shutdownNow()
        }
    }
}

/**
 * Where a managed program's bytes come from: the vendor's official download, checked against its published digest.
 * Downloading Anthropic's releases, and checking their signatures, wait for the owner's approval (#154), so this
 * source refuses for now and the program stays as it is. Tests use stand-in sources.
 */
internal object VendorDownload {
    const val WAITING = "Automatic downloads of this program aren't turned on yet"
    val PENDING = ProgramSource { throw SandboxRefused(WAITING) }
}

/**
 * Claude's qualification before a new image goes live (#154). The base checks need no account: the image reports
 * the recipe's version, and Claude reports signed out in an empty volume. [checks] is the hook for the rest of the
 * qualification, which needs a signed-in reader: a synthetic Explain, the canary files and a refused tool. A check
 * returns what failed, or nothing.
 */
internal fun claudeQualification(
    runtime: AgentRuntime,
    install: ClaudeInstall,
    prepareImage: String,
    proxy: () -> String,
    checks: List<SmokeTest> = emptyList(),
): SmokeTest = SmokeTest { image ->
    val containers = ClaudeContainers(runtime, image, prepareImage, proxy)
    val reader = "qualification-" + UUID.randomUUID()
    val base = try {
        val volume = containers.volume(reader)
        val process = runtime.start(containers.sandboxRun(volume, listOf("--version")).copy(image = image))
        process.outputStream.close()
        val version = process.inputStream.readNBytes(4096).decodeToString()
        if (!process.waitFor(60, TimeUnit.SECONDS)) process.destroyForcibly()
        // The install was verified already; its own digest stands in for the published list.
        val binaries = ClaudeBinaries(managed = install.binary, published = mapOf(install.version to install.sha256))
        val account = ClaudeReaders(ClaudeVolumes(binaries, containers)).status(reader)
        buildList {
            if (install.version !in version) add("Claude reported another version")
            if (account != ClaudeAccount.SIGNED_OUT) add("Claude did not report signed out in an empty volume")
        }
    } catch (failure: Exception) {
        listOf("Claude did not start: ${failure.message ?: failure.javaClass.simpleName}")
    } finally {
        runCatching { containers.removeVolume(reader) }
    }
    base + checks.flatMap { it.failures(image) }
}

/** An [ImageLayout] function that always refuses, for a recipe whose files are not available here. */
internal fun refusedLayout(reason: String): (ByteArray) -> ImageLayout = { throw SandboxRefused(reason) }
