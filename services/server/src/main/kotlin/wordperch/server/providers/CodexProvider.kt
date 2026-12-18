package wordperch.server.providers

import java.util.concurrent.ConcurrentHashMap
import wordperch.intelligence.sandbox.CredentialsOutcome
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import wordperch.intelligence.codex.CodexContainers
import wordperch.intelligence.codex.CodexFailure
import wordperch.intelligence.codex.CodexProblem
import wordperch.intelligence.codex.CodexProcess
import wordperch.intelligence.codex.CodexRealtime
import wordperch.intelligence.codex.CodexRealtimeProcess
import wordperch.intelligence.codex.RealtimeEvent
import wordperch.intelligence.codex.CodexRelease
import wordperch.intelligence.codex.CodexSignIn
import wordperch.intelligence.codex.CodexStream
import wordperch.intelligence.codex.DevicePrompt
import wordperch.plugin.api.AccountModel
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Branding
import wordperch.plugin.api.Destination
import wordperch.plugin.api.Disclosure
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.Draft
import wordperch.plugin.api.Execution
import wordperch.plugin.api.HarnessRecipe
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.LaunchMode
import wordperch.plugin.api.Modality
import wordperch.plugin.api.ModelDiscovery
import wordperch.plugin.api.ModelInfo
import wordperch.plugin.api.ModelSource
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
import wordperch.server.library.ReaderFailure
import wordperch.server.vault.CredentialVault
import wordperch.server.vault.VaultSlot

/**
 * Each reader's own ChatGPT plan through OpenAI's unmodified Codex CLI, run only in the agent runtime's sandbox (#170,
 * #154). Off until its inference path qualifies: `ReaderConnection` refuses it, and the terms reading in
 * `docs/v2.0/intelligence/providers.md#chatgpt-and-codex-on-the-household-server` says what qualification needs.
 *
 * Sign-in is Codex's own `codex login --device-auth`: the reader opens OpenAI's page on their own device and types the
 * code shown, and pastes nothing back. The tokens Codex leaves live only in that reader's vault slot. Every step uses a
 * new volume: the sign-in goes in, Codex runs once, the file Codex may have refreshed is written back to the vault, and
 * the volume is removed. One step per reader at a time, as OpenAI's CI guide asks, so a refresh is never lost.
 */

internal class CodexProvider(
    /** Codex's containers on the image verified just before each step (#177), or a refusal saying why it can't run. */
    private val host: () -> CodexContainers,
    private val vault: CredentialVault,
    /** The qualified model, or null for Codex's own default. A request naming any other model is refused. */
    private val model: String? = null,
    private val promptSeconds: Long = 30,
    private val signInSeconds: Long = 900,
    private val runSeconds: Long = 120,
    /**
     * What became of each sign-in a run handed back (#175's rules): only the outcome and a reason safe to show, for
     * the owner's run log. Never the file, a token or an account.
     */
    private val credentials: (CredentialsOutcome, String?) -> Unit = { _, _ -> },
) : IntelligenceProvider, ReaderAccounts {
    /** One step's containers: the image verified now, kept for the whole step. A refusal says why Codex can't run. */
    private fun pinned(): CodexContainers = try { host() } catch (problem: CodexFailure) { throw failure(problem) }
    override val declaration = DECLARATION

    /** The route's own model, then every model Codex listed for this reader's plan (#241). */
    override suspend fun models(reader: String) =
        listOf(ModelInfo(routeModel, routeModel.take(60))) + choices(reader).map { ModelInfo(it.slug, it.label) }

    /**
     * The models Codex last listed for [reader]'s plan (#241), read from its own model list after each step, before the
     * step's volume goes. Empty until the reader's first step; they hold no token or account.
     */
    fun choices(reader: String): List<wordperch.intelligence.codex.CodexModel> = listed[reader].orEmpty()
    private val listed = ConcurrentHashMap<String, List<wordperch.intelligence.codex.CodexModel>>()

    /** Keeps what Codex listed in [reader]'s volume, if it listed anything. */
    private fun remember(containers: CodexContainers, reader: String) {
        runCatching { containers.readModels(reader) }.getOrNull()
            ?.let(wordperch.intelligence.codex.CodexModels::parse)?.takeIf { it.isNotEmpty() }?.let { listed[reader] = it }
    }

    /** The model a route names in its requests: the qualified one, or [DEFAULT_MODEL] for Codex's own choice. */
    val routeModel: String get() = model ?: DEFAULT_MODEL
    override val accounts: ReaderAccounts get() = this
    override fun toString() = "CodexProvider"

    private val steps = ConcurrentHashMap<String, Mutex>()
    /** Where sign-ins finish on their own once Codex exits. */
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    /** Holds [reader]'s single step, or fails at once when one is already running. */
    private fun claim(reader: String): Mutex {
        val step = steps.computeIfAbsent(reader) { Mutex() }
        if (!step.tryLock()) throw ProviderFailure(ProviderProblem.UNAVAILABLE, "another Codex step is running for this reader")
        return step
    }

    private fun failure(problem: CodexFailure) = ProviderFailure(when (problem.problem) {
        CodexProblem.SANDBOX, CodexProblem.TIMEOUT -> ProviderProblem.UNAVAILABLE
        CodexProblem.SIGNED_OUT -> ProviderProblem.SIGNED_OUT
        CodexProblem.ACCOUNT -> ProviderProblem.ACCOUNT
        CodexProblem.SIGN_IN -> ProviderProblem.SIGN_IN_FAILED
        CodexProblem.SIGN_IN_SETTING -> ProviderProblem.SIGN_IN_SETTING
        CodexProblem.CANCELLED -> ProviderProblem.CANCELLED
        CodexProblem.TOOL, CodexProblem.EVIDENCE, CodexProblem.FAILED -> ProviderProblem.FAILED
    }, problem.detail, problem)

    /** Codex's file in a fixed one-line form, so the vault can keep it and a refresh can be told apart. */
    private fun compact(auth: ByteArray): String? =
        if (CodexSignIn.refusal(auth) != null) null
        else Json.encodeToString(JsonElement.serializer(), Json.parseToJsonElement(auth.decodeToString()))

    override suspend fun status(reader: String): AccountStatus = withContext(Dispatchers.IO) {
        if (vault.state(reader, VaultSlot.CODEX) == "linked") AccountStatus.CONNECTED else AccountStatus.SIGNED_OUT
    }

    override suspend fun beginSignIn(reader: String): SignIn {
        val containers = withContext(Dispatchers.IO) { pinned() }
        val step = claim(reader)
        val ended = AtomicBoolean()
        val released = java.util.concurrent.CountDownLatch(1)
        var process: Process? = null
        // Cancelling and the finishing sign-in both end it: whichever comes second waits until the reader is free, so a
        // reader who cancels can start again at once.
        fun end() {
            if (!ended.compareAndSet(false, true)) {
                released.await(30, TimeUnit.SECONDS)
                return
            }
            try {
                process?.destroy()
                runCatching { containers.removeVolume(reader) }
            } finally {
                step.unlock()
                released.countDown()
            }
        }
        val output = StringBuffer()
        val readers = java.util.concurrent.CopyOnWriteArrayList<Thread>()
        val prompt: DevicePrompt = try {
            withContext(Dispatchers.IO) {
                val volume = containers.freshVolume(reader)
                val started = containers.start(volume, CodexProcess.loginArguments).also { process = it }
                started.outputStream.close()
                for (stream in listOf(started.inputStream, started.errorStream)) readers += thread(isDaemon = true, name = "codex-sign-in") {
                    runCatching { stream.bufferedReader().forEachLine { if (output.length < 65536) output.append(it).append('\n') } }
                }
                val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(promptSeconds)
                var found = CodexSignIn.prompt(output.toString())
                while (found == null) {
                    val exited = !started.isAlive
                    // Codex can exit before its last lines are read: read them before deciding why it stopped.
                    if (exited) {
                        readers.forEach { it.join(2_000) }
                        found = CodexSignIn.prompt(output.toString())
                        if (found != null) break
                    }
                    if (exited || System.nanoTime() > deadline) {
                        if (CodexSignIn.settingOff(output.toString())) throw CodexFailure(CodexProblem.SIGN_IN_SETTING, SETTING_OFF)
                        throw CodexFailure(CodexProblem.SIGN_IN, "Codex showed no device sign-in (exit ${if (started.isAlive) "none" else started.exitValue()})")
                    }
                    delay(50)
                    found = CodexSignIn.prompt(output.toString())
                }
                checkNotNull(found)
            }
        } catch (problem: CodexFailure) {
            end()
            throw ProviderFailure(when (problem.problem) {
                CodexProblem.SANDBOX -> ProviderProblem.UNAVAILABLE
                CodexProblem.SIGN_IN_SETTING -> ProviderProblem.SIGN_IN_SETTING
                else -> ProviderProblem.SIGN_IN_FAILED
            }, problem.detail, problem)
        } catch (stopped: Throwable) {
            end()
            throw stopped
        }

        // The sign-in finishes by itself when Codex exits, so the reader's phone sees it through [SignIn.finished]
        // without confirming anything; [SignIn.submit] only waits for the same result.
        val completion: Deferred<AccountStatus> = scope.async {
            try {
                val running = process ?: throw CodexFailure(CodexProblem.SIGN_IN, "the sign-in ended")
                val deadline = System.nanoTime() + TimeUnit.SECONDS.toNanos(signInSeconds)
                while (running.isAlive) {
                    if (System.nanoTime() > deadline) throw CodexFailure(CodexProblem.SIGN_IN, "the device code expired")
                    delay(100)
                }
                if (running.exitValue() != 0) {
                    readers.forEach { it.join(2_000) }
                    if (CodexSignIn.settingOff(output.toString())) throw CodexFailure(CodexProblem.SIGN_IN_SETTING, SETTING_OFF)
                    throw CodexFailure(CodexProblem.SIGN_IN, "Codex reported the sign-in failed (exit ${running.exitValue()})")
                }
                val auth = containers.readAuth(reader) ?: throw CodexFailure(CodexProblem.SIGN_IN, "Codex left no sign-in")
                CodexSignIn.refusal(auth)?.let { throw CodexFailure(CodexProblem.SIGN_IN, it) }
                try { vault.link(reader, VaultSlot.CODEX, compact(auth)!!) } catch (refused: ReaderFailure) {
                    throw CodexFailure(CodexProblem.SIGN_IN, refused.reason)
                }
                AccountStatus.CONNECTED
            } catch (problem: CodexFailure) {
                throw ProviderFailure(when (problem.problem) {
                    CodexProblem.SANDBOX -> ProviderProblem.UNAVAILABLE
                    CodexProblem.SIGN_IN_SETTING -> ProviderProblem.SIGN_IN_SETTING
                    else -> ProviderProblem.SIGN_IN_FAILED
                }, problem.detail, problem)
            } finally {
                withContext(NonCancellable) { end() }
            }
        }

        return object : SignIn {
            override val authorizeUrl = prompt.url
            override val domain = prompt.host
            override val userCode = prompt.code
            override fun toString() = "SignIn(redacted)"

            override val finished: Boolean?
                @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class) get() = when {
                    // Cancelled reads as ended at once, while the container is still being stopped.
                    completion.isCancelled -> false
                    !completion.isCompleted -> null
                    else -> completion.getCompletionExceptionOrNull() == null
                }

            /** The reader typed the code at OpenAI; nothing pasted is ever passed on. */
            override fun prepare(pasted: String): String {
                if (pasted.isNotBlank()) throw ProviderFailure(ProviderProblem.SIGN_IN_CODE_FORMAT,
                    "nothing is pasted for this sign-in: type the code on OpenAI's page")
                return ""
            }

            override suspend fun submit(code: String): AccountStatus = completion.await()

            override fun cancel() {
                completion.cancel()
                end()
            }
        }
    }

    /** Removes the vault copy and any volume. Ending the session at OpenAI is the reader's step in ChatGPT's settings. */
    override suspend fun disconnect(reader: String): Disconnection = withContext(Dispatchers.IO) {
        val step = steps.computeIfAbsent(reader) { Mutex() }
        withTimeout(30_000) { step.lock() }
        try {
            vault.removeSlot(reader, VaultSlot.CODEX)
            runCatching { host().removeVolume(reader) }
        } finally {
            step.unlock()
        }
        Disconnection.REMOVED
    }

    override suspend fun run(request: TaskRequest): TaskResult {
        val reader = request.reader
        // A model the reader picked (#241) must be one Codex listed for their plan; the route's own runs as before.
        val picked = request.model?.takeIf { it != routeModel }
        if (picked != null && choices(reader).none { it.slug == picked }) throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val runModel = picked ?: model
        if (request.task != "explain" || request.study != null || request.passages.size != 1)
            throw ProviderFailure(ProviderProblem.UNSUPPORTED)
        val passage = request.passages.single()
        val stored = withContext(Dispatchers.IO) {
            try { vault.use(reader, VaultSlot.CODEX) { it.reveal() } } catch (missing: ReaderFailure) {
                throw ProviderFailure(ProviderProblem.SIGNED_OUT, missing.reason)
            }
        }
        val containers = withContext(Dispatchers.IO) { pinned() }
        val step = claim(reader)
        var process: Process? = null
        try {
            val output = try {
                withTimeout(TimeUnit.SECONDS.toMillis(runSeconds)) {
                    coroutineScope {
                        val started = withContext(Dispatchers.IO) {
                            val volume = containers.volumeWith(reader, stored.encodeToByteArray())
                            containers.start(volume, CodexProcess.explainArguments(runModel))
                        }.also { process = it }
                        val collected = async(Dispatchers.IO) {
                            started.outputStream.use { it.write(CodexProcess.prompt(passage).encodeToByteArray()) }
                            thread(isDaemon = true, name = "codex-stderr") { runCatching { started.errorStream.readAllBytes() } }
                            started.inputStream.readNBytes(MAX_OUTPUT).decodeToString()
                        }
                        try { collected.await() } catch (stopped: CancellationException) {
                            // Stopping the container ends the read, so nothing is left running upstream.
                            started.destroy()
                            throw stopped
                        }
                    }
                }
            } catch (late: TimeoutCancellationException) {
                throw CodexFailure(CodexProblem.TIMEOUT, "Codex did not answer within $runSeconds seconds")
            }
            val answer = try { CodexStream.answer(output, passage) } catch (problem: CodexFailure) {
                if (problem.problem == CodexProblem.SIGNED_OUT) withContext(Dispatchers.IO) { runCatching { vault.needsRelink(reader, VaultSlot.CODEX) } }
                throw problem
            }
            return TaskResult(Draft.Explanation(answer.answer.meaning, answer.answer.evidence),
                Usage(model = runModel, inputUnits = answer.inputTokens, outputUnits = answer.outputTokens, reference = answer.thread))
        } catch (problem: CodexFailure) {
            throw failure(problem)
        } finally {
            withContext(NonCancellable + Dispatchers.IO) {
                process?.let { if (!it.waitFor(10, TimeUnit.SECONDS)) it.destroy() }
                // Codex may have refreshed its tokens, even in a run that failed or was cancelled. Keep the newest.
                writeBack(containers, reader, stored)
                remember(containers, reader)
                runCatching { containers.removeVolume(reader) }
                step.unlock()
            }
        }
    }

    /**
     * Opens the operator's live voice for one passage (#170): App Server in a new volume holding [reader]'s sign-in, as
     * one Codex step that lasts until [CodexVoiceSession.close]. While it is open, Explain and sign-in wait for it, so a
     * refreshed sign-in is never lost. Closing writes any refresh back by #175's rules and removes the volume.
     * [events] may arrive on App Server's reading thread until the session closes. A refused sign-in marks the slot.
     */
    suspend fun voice(reader: String, title: String, passage: String, events: (RealtimeEvent) -> Unit): CodexVoiceSession =
        withContext(Dispatchers.IO) {
            val stored = try { vault.use(reader, VaultSlot.CODEX) { it.reveal() } } catch (missing: ReaderFailure) {
                throw ProviderFailure(ProviderProblem.SIGNED_OUT, missing.reason)
            }
            val containers = pinned()
            val step = claim(reader)
            var process: Process? = null
            val closed = AtomicBoolean()
            fun close() {
                if (!closed.compareAndSet(false, true)) return
                process?.let { started ->
                    runCatching { started.outputStream.close() }
                    if (!started.waitFor(10, TimeUnit.SECONDS)) started.destroy()
                }
                writeBack(containers, reader, stored)
                remember(containers, reader)
                runCatching { containers.removeVolume(reader) }
                step.unlock()
            }
            val watched: (RealtimeEvent) -> Unit = { event ->
                if (event is RealtimeEvent.Failed && event.problem == CodexProblem.SIGNED_OUT)
                    runCatching { vault.needsRelink(reader, VaultSlot.CODEX) }
                events(event)
            }
            try {
                val volume = containers.volumeWith(reader, stored.encodeToByteArray())
                val started = containers.start(volume, CodexRealtimeProcess.arguments).also { process = it }
                thread(isDaemon = true, name = "codex-voice-stderr") { runCatching { started.errorStream.readAllBytes() } }
                val realtime = CodexRealtime(started.inputStream, started.outputStream, watched)
                realtime.open(title, passage)
                CodexVoiceSession(realtime) { withContext(NonCancellable + Dispatchers.IO) { realtime.stop(); close() } }
            } catch (problem: CodexFailure) {
                if (problem.problem == CodexProblem.SIGNED_OUT) runCatching { vault.needsRelink(reader, VaultSlot.CODEX) }
                close()
                throw failure(problem)
            } catch (other: Throwable) {
                close()
                throw other
            }
        }

    /**
     * Hands back the sign-in a run may have refreshed, by #175's rules. The run's volume is a scratch copy that only
     * this server reads back; the vault copy is the one that counts. The new file must be a ChatGPT sign-in for the
     * same account, and it replaces the vault copy only if that is still exactly the one the run started from, in one
     * transaction: a sign-in, a disconnect or the reader's own removal since then wins. Nothing about the file is logged.
     */
    private fun writeBack(containers: CodexContainers, reader: String, stored: String) {
        val read = try { containers.readAuth(reader) } catch (_: Exception) {
            return credentials(CredentialsOutcome.FAILED, "The run's sign-in could not be read back")
        } ?: return
        val shape = CodexSignIn.refusal(read)
        val now = if (shape == null) compact(read) else null
        if (now == stored) return
        if (now == null) return credentials(CredentialsOutcome.REJECTED, "Not a ChatGPT sign-in")
        if (CodexSignIn.account(now.encodeToByteArray()) != CodexSignIn.account(stored.encodeToByteArray()))
            return credentials(CredentialsOutcome.REJECTED, "Another ChatGPT account")
        val outcome = try {
            if (vault.replaceIf(reader, VaultSlot.CODEX, stored, now)) CredentialsOutcome.REFRESHED else CredentialsOutcome.DISCARDED
        } catch (_: Exception) { CredentialsOutcome.FAILED }
        credentials(outcome, if (outcome == CredentialsOutcome.FAILED) "The refreshed sign-in could not be saved" else null)
    }

    companion object {
        private const val MAX_OUTPUT = 1 shl 20

        /** What a route calls Codex's own default model: no `-m` is passed, and the receipt keeps what Codex reports. */
        const val DEFAULT_MODEL = "Codex"

        /** Where an account or workspace turns device code sign-in on, as OpenAI's Codex sign-in page names it. */
        const val SETTING_OFF = "Device code sign-in is off for this ChatGPT account. Turn on device code login in " +
            "ChatGPT's security settings, or for a workspace account ask its admin to allow it in the workspace's " +
            "permissions, then try again."

        val DECLARATION = ProviderDeclaration(
            id = "codex",
            label = "ChatGPT plan with Codex",
            execution = Execution.HARNESS,
            destination = Destination.REMOTE,
            recipient = "openai",
            payer = "chatgpt-plan",
            account = AccountModel.READER_SIGN_IN,
            tasks = listOf(TaskCapability("explain")),
            disclosure = Disclosure(
                cost = "Uses your own ChatGPT plan's Codex allowance. WordPerch and your household pay nothing.",
                dataHandling = "The passage goes to OpenAI through Codex under your ChatGPT account's data settings.",
                licensing = "OpenAI's Terms of Use apply to your ChatGPT account. Codex runs unmodified.",
                signIn = "Open OpenAI's page on your phone or computer and type the code shown. Your sign-in is kept only in your vault on this server.",
            ),
            // RecipeImages builds the image once a program source unpacks the verified archive (CodexImage.layout).
            recipe = HarnessRecipe(
                program = "codex",
                version = CodexRelease.VERSION,
                source = CodexRelease.SOURCE,
                sha256 = CodexRelease.SHA256,
                launch = LaunchMode.STREAM_JSON,
                egress = CodexContainers.EGRESS.hosts,
                signIn = SignInMethod.DEVICE_CODE,
                memoryMiB = 1024,
            ),
            branding = Branding(monogram = "CG", site = "chatgpt.com"),
            // The qualified model this route pins, or Codex's own choice by name (#202).
            models = ModelDiscovery(ModelSource.CONFIGURED),
        )

        /**
         * The operator's ChatGPT voice (#170) as a live voice declaration (#202): the conversation alone, voice both ways,
         * through App Server in the same sandbox, with no action. [CodexVoice] offers Talk only while it is valid.
         */
        val VOICE_DECLARATION = DECLARATION.copy(
            id = "codex-voice",
            label = CodexVoice.MODEL,
            tasks = listOf(TaskCapability(TaskCapability.CONVERSATION, listOf(Modality.VOICE), listOf(Modality.VOICE), live = true)),
            disclosure = DECLARATION.disclosure.copy(
                cost = "Uses your own ChatGPT plan's Codex allowance, counted by the minute. WordPerch and your household pay nothing.",
                dataHandling = "Your speech and the passage go to OpenAI through Codex only after you press Talk. Nothing is " +
                    "recorded: your history keeps when the session started and ended.",
            ),
            recipe = DECLARATION.recipe!!.copy(launch = LaunchMode.APP_SERVER),
            models = ModelDiscovery(ModelSource.DECLARED, listOf(ModelInfo("chatgpt-voice", CodexVoice.MODEL))),
        )
    }
}

/** One open voice session: the reader's speech and typed questions go in; [close] ends it and frees the reader's step. */
internal class CodexVoiceSession(private val realtime: CodexRealtime, private val ending: suspend () -> Unit) {
    fun audio(pcm: ByteArray) = realtime.audio(pcm)
    fun text(question: String) = realtime.text(question)
    suspend fun close() = ending()
}
