package wordperch.server.providers

import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.Path
import java.nio.file.attribute.PosixFilePermissions
import java.security.MessageDigest
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import wordperch.intelligence.claude.*
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.HarnessRecipe
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.LaunchMode
import wordperch.plugin.api.ProviderDeclaration
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.ReaderAccounts
import wordperch.plugin.api.SignIn
import wordperch.plugin.api.SignInMethod
import wordperch.plugin.api.TaskCapability
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.api.Usage
import wordperch.study.providers.*

/**
 * Each reader's own Claude plan, hosted on the household server (#69), as a built-in [IntelligenceProvider] (#96).
 * The server runs Anthropic's unmodified Claude binary with a separate `0700` profile per reader. Every method acts
 * only on the named reader's profile; [ReaderProviders] makes sure that reader is the one asking. There is no
 * pooling, borrowing or fallback.
 *
 * Sign-in is Claude's own `claude auth login`: the reader opens Claude's page on their own device, and the one-time
 * code it shows is passed once to that reader's login process. Nothing here stores, logs or returns a credential or
 * code. Where each reader's profile lives and how Claude starts is [ClaudeHosting]: profile directories on this
 * machine today ([LocalClaudeProfiles], each run in a [ClaudeSandbox] container), one volume per reader under #154.
 */
internal class ClaudeProvider(
    private val hosting: ClaudeHosting,
    /** Developer lab only: the raw Explain stream for canary checks. Never set by the server. */
    private val transcript: ((String) -> Unit)? = null,
) : IntelligenceProvider, ReaderAccounts {
    override val declaration = DECLARATION
    override val accounts: ReaderAccounts get() = this

    /** This reader's session, or null when the reader has no profile and [create] is false. */
    private fun session(reader: String, create: Boolean): ClaudeSession? {
        ReaderConnection(Provider.CLAUDE, reader)
        if (!create && !hosting.has(reader)) return null
        return try { ClaudeSession(hosting.runtime(reader)) } catch (refused: ClaudeBinaryRefused) {
            throw ProviderFailure(ProviderProblem.UNAVAILABLE, refused.refusal.reason, refused)
        }
    }

    private fun failure(failure: ClaudeFailure, otherwise: ProviderProblem) = ProviderFailure(when (failure.problem) {
        ClaudeProblem.SANDBOX -> ProviderProblem.UNAVAILABLE
        ClaudeProblem.SIGNED_OUT -> ProviderProblem.SIGNED_OUT
        ClaudeProblem.ACCOUNT -> ProviderProblem.ACCOUNT
        ClaudeProblem.CANCELLED -> ProviderProblem.CANCELLED
        else -> otherwise
    }, failure.detail, failure)

    private fun account(value: ClaudeAccount) = when (value) {
        ClaudeAccount.SIGNED_OUT -> AccountStatus.SIGNED_OUT
        ClaudeAccount.PLAN -> AccountStatus.CONNECTED
        ClaudeAccount.OTHER -> AccountStatus.OTHER_ACCOUNT
    }

    override suspend fun status(reader: String): AccountStatus = withContext(Dispatchers.IO) {
        val session = session(reader, create = false) ?: return@withContext AccountStatus.SIGNED_OUT
        try { account(session.account()) } catch (problem: ClaudeFailure) { throw failure(problem, ProviderProblem.FAILED) }
    }

    override suspend fun beginSignIn(reader: String): SignIn = withContext(Dispatchers.IO) {
        val session = session(reader, create = true)!!
        val flow = try { session.beginSignIn() } catch (problem: ClaudeFailure) {
            throw ProviderFailure(if (problem.problem == ClaudeProblem.SANDBOX) ProviderProblem.UNAVAILABLE else ProviderProblem.SIGN_IN_FAILED,
                problem.detail, problem)
        }
        object : SignIn {
            override val authorizeUrl = flow.authorizeUrl
            override val domain = "claude.ai"
            override fun toString() = "SignIn(redacted)"

            override fun prepare(pasted: String): String {
                val code = ClaudeSignIn.cleanCode(pasted)
                if (!ClaudeSignIn.validCode(code)) {
                    val detail = ClaudeSignIn.describeCode(code)
                    throw ProviderFailure(ProviderProblem.SIGN_IN_CODE_FORMAT, detail, ClaudeFailure(ClaudeProblem.SIGN_IN, detail))
                }
                return code
            }

            // The cause carries a redacted reason for the operator. It never holds the code.
            override suspend fun submit(code: String): AccountStatus = withContext(Dispatchers.IO) {
                try { account(flow.submit(code)) } catch (problem: ClaudeFailure) {
                    throw ProviderFailure(ProviderProblem.SIGN_IN_FAILED, problem.detail, problem)
                }
            }

            override fun cancel() = flow.cancel()
        }
    }

    /**
     * Claude's own sign-out in this reader's profile, then a status check. The profile is removed only when Claude
     * reports signed out.
     */
    override suspend fun disconnect(reader: String): Disconnection = withContext(Dispatchers.IO) {
        val session = session(reader, create = false) ?: return@withContext Disconnection.REMOVED
        val after = runCatching { session.signOut() }.getOrNull()
        if (after != ClaudeAccount.SIGNED_OUT) return@withContext Disconnection.UNCONFIRMED
        hosting.remove(reader)
        Disconnection.REMOVED
    }

    /** One approved passage for this reader, in this reader's profile only. Cancelling stops the whole process tree. */
    override suspend fun run(request: TaskRequest): TaskResult {
        if (request.task != "explain" || request.passages.size != 1 || request.model != null)
            throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val explain = withContext(Dispatchers.IO) {
            val session = session(request.reader, create = false) ?: throw ProviderFailure(ProviderProblem.SIGNED_OUT)
            session.explain(transcript = transcript)
        }
        val answer = coroutineScope {
            val work = async(Dispatchers.IO) {
                try { explain.run(request.passages.single()) } catch (problem: ClaudeFailure) {
                    // Stopped because the caller cancelled: report the cancellation, not Claude's own failure.
                    ensureActive()
                    throw failure(problem, ProviderProblem.FAILED)
                }
            }
            try { work.await() } catch (stopped: CancellationException) {
                explain.cancel()
                throw stopped
            }
        }
        // Claude reports neither tokens nor hosts here; the receipt says so rather than guessing (#154 adds proxy logs).
        return TaskResult(Draft.Explanation(answer.meaning, answer.evidence), Usage())
    }

    companion object {
        /** What approval and consent screens show. The wording follows [ClaudeRoute] and [ClaudeCopy]. */
        val DECLARATION = ProviderDeclaration(
            id = "claude",
            label = ClaudeRoute.provider,
            execution = Execution.HARNESS,
            destination = Destination.REMOTE,
            recipient = ClaudeRoute.destination,
            payer = ClaudeRoute.payer,
            account = AccountModel.READER_SIGN_IN,
            tasks = ClaudeRoute.tasks.map { TaskCapability(it) },
            disclosure = Disclosure(ClaudeRoute.cost, ClaudeRoute.dataHandling, ClaudeRoute.licensing, ClaudeRoute.signIn),
            // The interim runtime image is built from scratch around the verified binary. #154 builds it from this.
            recipe = AnthropicBuilds.linuxX64.entries.last().let { (version, sha256) ->
                HarnessRecipe(
                    program = "claude",
                    version = version,
                    // Anthropic's release folder; its manifest.json publishes the checksum below.
                    source = "https://downloads.claude.ai/claude-code-releases/$version/",
                    sha256 = sha256,
                    launch = LaunchMode.STREAM_JSON,
                    egress = listOf("anthropic.com", "*.anthropic.com", "claude.ai", "*.claude.ai", "claude.com", "*.claude.com"),
                    signIn = SignInMethod.PASTE_CODE,
                )
            },
        )
    }
}

/**
 * Claude for each reader through core's [ReaderProviders]. A blocking view kept for the lab and tests; routes use
 * [connections] directly.
 */
internal class ClaudeReaders(
    hosting: ClaudeHosting,
    now: () -> Long = { System.currentTimeMillis() / 1000 },
    transcript: ((String) -> Unit)? = null,
) {
    val connections = ReaderProviders(ClaudeProvider(hosting, transcript), Provider.CLAUDE, now)

    private fun claude(status: AccountStatus) = when (status) {
        AccountStatus.SIGNED_OUT -> ClaudeAccount.SIGNED_OUT
        AccountStatus.CONNECTED -> ClaudeAccount.PLAN
        AccountStatus.OTHER_ACCOUNT -> ClaudeAccount.OTHER
    }

    fun status(reader: String): ClaudeAccount = claude(runBlocking { connections.status(reader) })
    fun handoff(reader: String, surface: SignInSurface) = connections.handoff(reader, surface)
    fun redeem(reader: String, surface: SignInSurface, reference: String) = runBlocking { connections.redeem(reader, surface, reference) }
    fun begin(reader: String, surface: SignInSurface) = runBlocking { connections.begin(reader, surface) }
    fun complete(reader: String, surface: SignInSurface, id: String, code: String): ClaudeAccount =
        claude(runBlocking { connections.complete(reader, surface, id, code) })
    fun cancelSignIn(reader: String, id: String) = connections.cancelSignIn(reader, id)
    fun disconnect(reader: String): Boolean = runBlocking { connections.disconnect(reader) }
    fun cancel(reader: String) = connections.cancel(reader)

    fun explain(reader: String, passage: String): wordperch.intelligence.PassagePlan.Answer {
        val draft = runBlocking { connections.run(reader, TaskRequest(reader, "explain", listOf(passage))) }.draft as Draft.Explanation
        return wordperch.intelligence.PassagePlan.Answer(draft.meaning, draft.evidence)
    }

    companion object {
        const val SIGN_IN_SECONDS = ReaderProviders.SIGN_IN_SECONDS
        const val HANDOFF_SECONDS = ReaderProviders.HANDOFF_SECONDS
    }
}

/**
 * Where each reader's Claude profile lives and how Claude starts in it. Every runtime is made for exactly one reader
 * and can reach only that reader's profile. A managed container (#154) implements this with one volume per reader.
 */
internal interface ClaudeHosting {
    /** Whether this reader has a profile. */
    fun has(reader: String): Boolean
    /** This reader's runtime, creating the profile if needed. Throws [ClaudeBinaryRefused] when the program is not qualified. */
    fun runtime(reader: String): ClaudeRuntime
    /** Deletes this reader's profile. Called only after Claude reports signed out. */
    fun remove(reader: String)
}

/**
 * Profile directories on this machine, `0700` under [root]. Claude runs only inside [sandbox], with only that
 * reader's profile mounted. There is no way to run it as a host process.
 */
internal class LocalClaudeProfiles(
    root: Path,
    private val binaries: ClaudeBinaries,
    private val sandbox: ClaudeSandbox,
) : ClaudeHosting {
    private val root: Path = root.toAbsolutePath().normalize()

    init {
        Files.createDirectories(this.root, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")))
        require(!Files.isSymbolicLink(this.root))
        Files.setPosixFilePermissions(this.root, PosixFilePermissions.fromString("rwx------"))
    }

    /** One profile per reader, named by a digest so no reader identifier becomes a path. */
    private fun directory(reader: String): Path {
        ReaderConnection(Provider.CLAUDE, reader)
        val digest = MessageDigest.getInstance("SHA-256").digest("wordperch-claude-profile\u0000$reader".encodeToByteArray())
        return root.resolve(digest.joinToString("") { "%02x".format(it) }.take(32))
    }

    override fun has(reader: String) = Files.exists(directory(reader), LinkOption.NOFOLLOW_LINKS)

    override fun runtime(reader: String): ClaudeRuntime {
        val path = directory(reader)
        if (!Files.exists(path, LinkOption.NOFOLLOW_LINKS))
            Files.createDirectory(path, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")))
        return ContainerClaude(binaries.resolve(), ClaudeProfile(path), sandbox)
    }

    override fun remove(reader: String) { directory(reader).toFile().deleteRecursively() }
}
