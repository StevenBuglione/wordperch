package wordperch.server.providers

import wordperch.intelligence.claude.ClaudeAccount
import wordperch.intelligence.claude.AnthropicBuilds
import wordperch.intelligence.claude.ClaudeBinaries
import wordperch.intelligence.claude.ClaudeBinaryRefused
import wordperch.intelligence.claude.ClaudeImage
import wordperch.intelligence.claude.ClaudeContainers
import wordperch.intelligence.claude.ClaudeInstall
import wordperch.intelligence.codex.CodexContainers
import wordperch.intelligence.codex.CodexImage
import wordperch.intelligence.codex.CodexRelease
import wordperch.intelligence.opencode.OpenCodeContainers
import wordperch.intelligence.opencode.OpenCodeImage
import wordperch.intelligence.opencode.OpenCodeRelease
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.FileImageLedger
import wordperch.intelligence.sandbox.HarnessPlan
import wordperch.intelligence.sandbox.ImageFacts
import wordperch.intelligence.sandbox.LocalProgram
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
    /**
     * What [program]'s current image was built from, checked just before use (#177): the image must still be on the
     * engine under the recorded ID and labels. Throws [SandboxRefused] with the reason when it can't be used.
     */
    fun verified(program: String): ImageFacts = throw SandboxRefused(AgentClaude.NO_ENGINE)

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
        fun system(env: Map<String, String>, state: Path, plans: (AgentRuntime) -> List<HarnessPlan>): AgentImages {
            val schedule = schedule(env)
            val status = runCatching { EngineDiscovery.detect(EngineDiscovery.standard(env = { env[it]?.takeIf(String::isNotBlank) }), allowRootful = false) }
                .getOrNull() as? EngineStatus.Ready ?: return none(schedule)
            // Only temporary smoke-test volumes are named with this key; readers' volumes use the server's own.
            val runtime = AgentRuntime(status, ByteArray(32).also(SecureRandom()::nextBytes))
            return Managed(runtime, RecipeImages(runtime, FileImageLedger(state.resolve("agent-images.json")), APPROVED_BASES), { plans(runtime) }, schedule)
        }

        /**
         * The recipes WordPerch supplies (#88). Claude's vendor download is not enabled yet, so its image is built
         * only from an installation the owner chose ([claudePlan]); without one, its updates wait.
         */
        fun builtInPlans(runtime: AgentRuntime, env: Map<String, String>, prepare: () -> String, proxy: (program: String) -> String): List<HarnessPlan> =
            listOfNotNull(claudePlan(runtime, env, prepare, { proxy(ClaudeContainers.PROVIDER) }),
                codexPlan(runtime, env, prepare, { proxy(CodexContainers.PROVIDER) }),
                openCodePlan(runtime, env))

        /** Why OpenCode's image waits until the owner places its archive on the server. */
        const val OPENCODE_WAITING = "Place OpenCode's ${OpenCodeRelease.VERSION} archive on your server and set " +
            "WORDPERCH_OPENCODE_ARCHIVE to it"

        /**
         * OpenCode's image (#157) from the release archive the owner placed at `WORDPERCH_OPENCODE_ARCHIVE`: nothing is
         * downloaded. The archive must match the recipe's pinned SHA-256 before anything is unpacked, and hold exactly
         * the one program, which goes into the image unmodified. Beside it go the C library from
         * `WORDPERCH_OPENCODE_GLIBC` (by default Claude's, `WORDPERCH_CLAUDE_GLIBC`) and the trust store at
         * `WORDPERCH_OPENCODE_TRUST_STORE` (by default the system's). The new image must report the recipe's version,
         * with no network, before it replaces the working one.
         */
        fun openCodePlan(runtime: AgentRuntime, env: Map<String, String>): HarnessPlan {
            val recipe = requireNotNull(OpenCodeProvider.DECLARATION.recipe).imageRecipe()
            fun setting(name: String) = env[name]?.trim()?.takeIf(String::isNotEmpty)
            fun waiting(reason: String) = HarnessPlan(recipe, ProgramSource { throw SandboxRefused(reason) }, refusedLayout(reason),
                SmokeTest { listOf(reason) })
            val archive = setting("WORDPERCH_OPENCODE_ARCHIVE") ?: return waiting(OPENCODE_WAITING)
            val glibc = setting("WORDPERCH_OPENCODE_GLIBC") ?: setting("WORDPERCH_CLAUDE_GLIBC")
                ?: return waiting("Set WORDPERCH_OPENCODE_GLIBC to the C library OpenCode links")
            val trust = setting("WORDPERCH_OPENCODE_TRUST_STORE") ?: "/etc/ssl/certs/ca-certificates.crt"
            return HarnessPlan(recipe, LocalProgram(Path.of(archive)), OpenCodeImage.archiveLayout(Path.of(glibc), Path.of(trust)),
                openCodeQualification(runtime))
        }

        /** Why Codex's image waits until the owner places its archive on the server. */
        const val CODEX_WAITING = "Place OpenAI's Codex ${CodexRelease.VERSION} archive on your server and set " +
            "WORDPERCH_CODEX_ARCHIVE to it"

        /**
         * Codex's image (#170) from OpenAI's release archive the owner placed at `WORDPERCH_CODEX_ARCHIVE`: the server
         * downloads nothing. The archive must match the recipe's pinned SHA-256 before anything is unpacked; its one
         * program goes into the image unmodified, with the trust store at `WORDPERCH_CODEX_TRUST_STORE` (by default the
         * system's). The new image must report the recipe's version before it replaces the working one.
         */
        fun codexPlan(runtime: AgentRuntime, env: Map<String, String>, prepare: () -> String, proxy: () -> String): HarnessPlan {
            val recipe = requireNotNull(CodexProvider.DECLARATION.recipe).imageRecipe()
            val archive = env["WORDPERCH_CODEX_ARCHIVE"]?.trim()?.takeIf(String::isNotEmpty)
                ?: return HarnessPlan(recipe, ProgramSource { throw SandboxRefused(CODEX_WAITING) }, refusedLayout(CODEX_WAITING),
                    SmokeTest { listOf(CODEX_WAITING) })
            val trust = env["WORDPERCH_CODEX_TRUST_STORE"]?.trim()?.takeIf(String::isNotEmpty) ?: "/etc/ssl/certs/ca-certificates.crt"
            return HarnessPlan(recipe, LocalProgram(Path.of(archive)), CodexImage.archiveLayout(Path.of(trust)),
                codexQualification(runtime, prepare, proxy))
        }

        /**
         * Claude's image from the installation the owner chose with `WORDPERCH_CLAUDE_PROGRAM` (#175): nothing is
         * downloaded. The program must be one of Anthropic's published builds, unwrapped and unpatched. Its image
         * holds the C library from `WORDPERCH_CLAUDE_GLIBC` (a folder with the loader and libraries) and the trust
         * store at `WORDPERCH_CLAUDE_TRUST_STORE` (by default the system's). WordPerch checks, sandboxes and
         * qualifies it, but the owner updates it ("Unmanaged"). A refused choice leaves Claude's image as it is.
         */
        fun claudePlan(runtime: AgentRuntime, env: Map<String, String>, prepare: () -> String, proxy: () -> String,
                       published: Map<String, String> = AnthropicBuilds.linuxX64): HarnessPlan? {
            val declared = ClaudeProvider.DECLARATION.recipe ?: return null
            fun waiting(reason: String) = HarnessPlan(declared.imageRecipe(), ProgramSource { throw SandboxRefused(reason) },
                refusedLayout(reason), SmokeTest { listOf(reason) })
            val chosen = env["WORDPERCH_CLAUDE_PROGRAM"]?.trim()?.takeIf(String::isNotEmpty) ?: return waiting(VendorDownload.WAITING)
            val glibc = env["WORDPERCH_CLAUDE_GLIBC"]?.trim()?.takeIf(String::isNotEmpty)
                ?: return waiting("Set WORDPERCH_CLAUDE_GLIBC to the folder holding the C library Claude needs")
            val trust = env["WORDPERCH_CLAUDE_TRUST_STORE"]?.trim()?.takeIf(String::isNotEmpty) ?: "/etc/ssl/certs/ca-certificates.crt"
            val install = try { ClaudeBinaries(managed = null, chosen = Path.of(chosen), published = published).resolve() } catch (refused: ClaudeBinaryRefused) {
                return waiting("The chosen Claude program is refused: ${refused.refusal.reason}")
            }
            val recipe = declared.copy(version = install.version, sha256 = install.sha256, source = "local").imageRecipe()
            return HarnessPlan(recipe, LocalProgram(install.binary), ClaudeImage.layout(Path.of(glibc), Path.of(trust)) { ClaudeImage.bundledLauncher(runtime) },
                claudeQualification(runtime, install, prepare, proxy), unmanaged = true)
        }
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
        private val images = images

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

        override fun verified(program: String): ImageFacts {
            val image = images.verified(program)
            return images.describe(program).current?.facts?.takeIf { it.image == image }
                ?: throw SandboxRefused("The image of $program has no build record. Update it from Admin")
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
/**
 * Codex's check before a new image goes live (#170): in an empty scratch volume, behind its proxy, the image must
 * report the recipe's version. It needs no account, so it never touches a reader's sign-in.
 */
internal fun codexQualification(runtime: AgentRuntime, prepareImage: () -> String, proxy: () -> String): SmokeTest = SmokeTest { image ->
    val reader = "qualification-" + UUID.randomUUID()
    val containers = try { CodexContainers(runtime, image, prepareImage(), proxy) } catch (failure: Exception) {
        return@SmokeTest listOf("Codex did not start: ${failure.message ?: failure.javaClass.simpleName}")
    }
    try {
        val volume = containers.freshVolume(reader)
        val process = runtime.start(containers.sandboxRun(volume, listOf("--version")))
        process.outputStream.close()
        val version = process.inputStream.readNBytes(4096).decodeToString()
        if (!process.waitFor(60, TimeUnit.SECONDS)) process.destroyForcibly()
        if (CodexRelease.VERSION !in version) listOf("Codex reported another version") else emptyList()
    } catch (failure: Exception) {
        listOf("Codex did not start: ${failure.message ?: failure.javaClass.simpleName}")
    } finally {
        runCatching { containers.removeVolume(reader) }
    }
}

/**
 * OpenCode's check before a new image goes live (#157): with no network, no volume and no key, the image must report
 * the recipe's version.
 */
internal fun openCodeQualification(runtime: AgentRuntime): SmokeTest = SmokeTest { image ->
    try {
        val run = OpenCodeContainers(runtime, image, image, { throw SandboxRefused("no network") }).versionRun()
        val process = runtime.start(run)
        process.outputStream.close()
        val version = process.inputStream.readNBytes(4096).decodeToString()
        if (!process.waitFor(60, TimeUnit.SECONDS)) process.destroyForcibly()
        if (OpenCodeRelease.VERSION !in version) listOf("OpenCode reported another version") else emptyList()
    } catch (failure: Exception) {
        listOf("OpenCode did not start: ${failure.message ?: failure.javaClass.simpleName}")
    }
}

internal fun claudeQualification(
    runtime: AgentRuntime,
    install: ClaudeInstall,
    prepareImage: () -> String,
    proxy: () -> String,
    checks: List<SmokeTest> = emptyList(),
): SmokeTest = SmokeTest { image ->
    val containers = try { ClaudeContainers(runtime, image, prepareImage(), proxy = proxy) } catch (failure: Exception) {
        return@SmokeTest listOf("Claude did not start: ${failure.message ?: failure.javaClass.simpleName}")
    }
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
