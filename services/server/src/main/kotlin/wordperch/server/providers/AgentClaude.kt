package wordperch.server.providers

import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.StandardOpenOption
import java.nio.file.attribute.PosixFilePermissions
import java.security.SecureRandom
import java.time.Clock
import java.time.Duration
import java.time.Instant
import wordperch.intelligence.claude.ClaudeContainers
import wordperch.intelligence.claude.ClaudeFailure
import wordperch.intelligence.claude.ClaudeProblem
import wordperch.intelligence.claude.ClaudeProcess
import wordperch.intelligence.claude.ClaudeRun
import wordperch.intelligence.claude.ClaudeRuntime
import wordperch.intelligence.claude.CredentialsOutcome
import wordperch.intelligence.sandbox.AgentRuntime
import wordperch.intelligence.sandbox.EngineDiscovery
import wordperch.intelligence.sandbox.EngineFailure
import wordperch.intelligence.sandbox.EngineStatus
import wordperch.intelligence.sandbox.PrepareImage
import wordperch.intelligence.sandbox.SandboxRefused
import wordperch.study.providers.Provider
import wordperch.study.providers.ReaderConnection

/**
 * One agent program run, for the owner (#175): what it was for, when it started, how long it took and how it ended.
 * [kind] is `status`, `sign_in`, `sign_out`, `explain`, `other`, or `credentials` for a sign-in that a run refreshed
 * and the server wrote back. [outcome] is `running`, `completed`, `failed`, `stopped`, `refused`, or `discarded` for
 * a refreshed sign-in that lost to a newer one; [reason] says why, in words safe to show. Never a reader, a passage,
 * a sign-in or anything Claude printed.
 */
internal data class AgentRun(
    val kind: String, val startedAt: Instant, val seconds: Long?, val outcome: String, val reason: String? = null,
)

/** The last runs of each agent program, newest first, kept in memory only. */
internal class AgentRuns(private val clock: Clock = Clock.systemUTC(), private val keep: Int = 20) {
    private val runs = HashMap<String, ArrayDeque<Entry>>()

    private class Entry(val kind: String, val started: Instant) {
        @Volatile var ended: Instant? = null
        @Volatile var outcome = "running"
        @Volatile var reason: String? = null
    }

    /** The newest first. */
    @Synchronized fun last(program: String): List<AgentRun> = runs[program].orEmpty().map {
        AgentRun(it.kind, it.started, it.ended?.let { end -> Duration.between(it.started, end).seconds }, it.outcome, it.reason)
    }

    /** A run that never started, and why. */
    fun refused(program: String, kind: String, reason: String) {
        val entry = add(program, kind)
        finish(entry, "refused", reason)
    }

    /** What became of a refreshed sign-in (#175): only the outcome and when, never the file. */
    fun credentials(program: String, outcome: CredentialsOutcome, reason: String?) {
        val entry = add(program, "credentials")
        when (outcome) {
            CredentialsOutcome.REFRESHED -> finish(entry, "completed", null)
            CredentialsOutcome.DISCARDED -> finish(entry, "discarded", null)
            CredentialsOutcome.REJECTED -> finish(entry, "refused", reason ?: "Not a sign-in")
            CredentialsOutcome.FAILED -> finish(entry, "failed", "The refreshed sign-in could not be saved")
        }
    }

    /** Records [run] from now until its process ends. */
    fun started(program: String, kind: String, run: ClaudeRun) {
        val entry = add(program, kind)
        run.process.onExit().whenComplete { process, _ ->
            val code = runCatching { process.exitValue() }.getOrNull()
            when (code) {
                0 -> finish(entry, "completed", null)
                // Killed: cancelled by the reader, or past its deadline.
                137, 143, null -> finish(entry, "stopped", null)
                else -> finish(entry, "failed", "Exited with code $code")
            }
        }
    }

    @Synchronized private fun add(program: String, kind: String): Entry {
        val list = runs.getOrPut(program) { ArrayDeque() }
        return Entry(kind, clock.instant()).also {
            list.addFirst(it)
            while (list.size > keep) list.removeLast()
        }
    }

    private fun finish(entry: Entry, outcome: String, reason: String?) {
        entry.reason = reason?.take(200)
        entry.ended = clock.instant()
        entry.outcome = outcome
    }

    companion object {
        /** What a run of Claude's was for, from Claude's own fixed arguments. */
        fun claudeKind(arguments: List<String>) = when (arguments) {
            ClaudeProcess.statusArguments -> "status"
            ClaudeProcess.signInArguments -> "sign_in"
            ClaudeProcess.signOutArguments -> "sign_out"
            else -> if (arguments.firstOrNull() == "--print") "explain" else "other"
        }
    }
}

/**
 * Where readers' Claude runs on this server (#175): the agent runtime (#154), from the image of Claude that
 * [images] verified just before use (#177), behind Claude's egress proxy (#176), with one volume per reader. There
 * is no other way to run Claude: when the engine, the image or the proxy is missing, every request is refused with
 * the reason, and nothing falls back to a host process.
 */
internal class AgentClaude(
    private val runtime: AgentRuntime,
    private val images: AgentImages,
    private val egress: AgentEgress,
    private val prepare: () -> String,
    private val runs: AgentRuns,
) : ClaudeHosting {
    /** The verified image's containers and the program it holds, or a refusal saying why Claude can't run. */
    private fun verified(kind: String): Pair<ClaudeContainers, wordperch.intelligence.sandbox.ImageFacts> = refusing(kind) {
        val facts = images.verified(PROGRAM)
        ClaudeContainers(runtime, facts.image, prepare(), credentials = { outcome, reason -> runs.credentials(PROGRAM, outcome, reason) }) {
            egress.url(PROGRAM)
        } to facts
    }

    override fun has(reader: String): Boolean {
        ReaderConnection(Provider.CLAUDE, reader)
        return refusing("status") { runtime.hasVolume(PROGRAM, reader) }
    }

    override fun runtime(reader: String): ClaudeRuntime {
        ReaderConnection(Provider.CLAUDE, reader)
        val (containers, facts) = verified("other")
        val volume = refusing("other") { containers.volume(reader) }
        val program = containers.recorded(facts.version, facts.sha256, volume)
        return object : ClaudeRuntime {
            override val version get() = program.version
            override fun toString() = "AgentClaude(redacted)"
            override fun start(arguments: List<String>): ClaudeRun {
                val kind = AgentRuns.claudeKind(arguments)
                val run = try { program.start(arguments) } catch (failure: ClaudeFailure) {
                    runs.refused(PROGRAM, kind, failure.detail ?: "Claude could not start")
                    throw failure
                }
                runs.started(PROGRAM, kind, run)
                return run
            }
        }
    }

    override fun remove(reader: String) {
        ReaderConnection(Provider.CLAUDE, reader)
        refusing("sign_out") { runtime.removeVolume(PROGRAM, reader) }
    }

    private inline fun <T> refusing(kind: String, action: () -> T): T = try {
        action()
    } catch (failure: ClaudeFailure) {
        runs.refused(PROGRAM, kind, failure.detail ?: "Claude could not start")
        throw failure
    } catch (failure: SandboxRefused) {
        runs.refused(PROGRAM, kind, failure.message ?: "Refused")
        throw ClaudeFailure(ClaudeProblem.SANDBOX, failure.message)
    } catch (failure: EngineFailure) {
        runs.refused(PROGRAM, kind, failure.message ?: "The container engine did not answer")
        throw ClaudeFailure(ClaudeProblem.SANDBOX, failure.message)
    }

    companion object {
        const val PROGRAM = ClaudeContainers.PROVIDER
        const val NO_ENGINE = "Claude runs only in a rootless Docker or Podman on your server, and none is ready"

        /** Claude refused with [reason] for every reader, recorded each time it is asked for. */
        fun unavailable(reason: String, runs: AgentRuns) = object : ClaudeHosting {
            private fun refuse(kind: String): Nothing {
                runs.refused(PROGRAM, kind, reason)
                throw ClaudeFailure(ClaudeProblem.SANDBOX, reason)
            }
            override fun has(reader: String): Boolean = refuse("status")
            override fun runtime(reader: String): ClaudeRuntime = refuse("other")
            override fun remove(reader: String) = refuse("sign_out")
        }

        /**
         * The server's own: the rootless engine at its standard place, readers' volumes named with the key kept in
         * [state], and the volume helper that ships with the server.
         */
        fun system(env: Map<String, String>, state: Path, images: AgentImages, egress: AgentEgress, runs: AgentRuns): ClaudeHosting {
            val status = runCatching { EngineDiscovery.detect(EngineDiscovery.standard(env = { env[it]?.takeIf(String::isNotBlank) }), allowRootful = false) }
                .getOrNull() as? EngineStatus.Ready ?: return unavailable(NO_ENGINE, runs)
            val runtime = AgentRuntime(status, volumeKey(state))
            return AgentClaude(runtime, images, egress, AgentEgress.lazyImage { PrepareImage.bundled(runtime) }, runs)
        }

        /** The key that names readers' volumes, kept so a restart finds the same volumes. Owner-only. */
        fun volumeKey(state: Path): ByteArray {
            val file = state.resolve("agent-volume.key")
            if (!Files.exists(file, LinkOption.NOFOLLOW_LINKS)) {
                Files.createDirectories(state)
                val key = ByteArray(32).also(SecureRandom()::nextBytes)
                runCatching {
                    Files.write(file, key, StandardOpenOption.CREATE_NEW)
                    Files.setPosixFilePermissions(file, PosixFilePermissions.fromString("rw-------"))
                }
            }
            require(!Files.isSymbolicLink(file) && Files.size(file) == 32L) { "The agent volume key in the state folder is damaged" }
            return Files.readAllBytes(file)
        }
    }
}
