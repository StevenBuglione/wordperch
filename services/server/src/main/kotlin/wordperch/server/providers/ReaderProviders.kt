package wordperch.server.providers

import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.async
import kotlinx.coroutines.coroutineScope
import wordperch.plugin.api.Grounding
import wordperch.plugin.api.AccountStatus
import wordperch.plugin.api.Disconnection
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.Modality
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.SignIn
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.server.install.secretToken
import wordperch.server.install.verifier
import wordperch.server.library.ReaderFailure
import wordperch.study.providers.Capability
import wordperch.study.providers.IntelligenceTask
import wordperch.study.providers.Modalities
import wordperch.study.providers.Provider
import wordperch.study.providers.ReaderConnection
import wordperch.study.providers.SignInStep
import wordperch.study.providers.SignInSurface
import wordperch.study.providers.Modality as SharedModality

/**
 * Core's side of one provider whose readers each have their own account (#96). The provider runs tasks and its own
 * sign-in; this class holds everything that is policy:
 *
 * - every call acts for the signed-in reader only, and no method names another reader;
 * - the TV only shows a single-use QR reference, which the same reader's phone redeems ([SignInStep]);
 * - sign-in flows and handoffs are held here, by digest or secret id, and expire;
 * - one task per reader at a time, cancellable by that reader;
 * - a task runs only when the reader's connection permits it on its inference path;
 * - provider failures become `<provider id>_<problem>` reasons that carry no content.
 */
internal class ReaderProviders(
    private val provider: IntelligenceProvider,
    /** The shared provider identity whose inference path this route takes. */
    private val identity: Provider,
    /**
     * Whether [reader] operates this server, from the owner's switch (#170). Only ChatGPT's route asks: it serves the
     * operator alone, so nobody else can sign in to it or run a task on it.
     */
    private val operator: (String) -> Boolean = { false },
    /**
     * Why [reader]'s task can't run now, as a reader failure reason, or null when it can: checked before anything is
     * recorded or sent, such as OpenRouter's free models' terms through OpenCode (#207, #157).
     */
    private val precheck: (reader: String) -> String? = { null },
    /** The reason [reader] is told for a failed task, from the usual `<provider id>_<problem>` one. */
    private val explain: (reader: String, reason: String) -> String = { _, reason -> reason },
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    /** What the provider declared: its tasks and the plain sentences consent screens show. */
    val declaration = provider.declaration
    private val accounts = requireNotNull(provider.accounts) { "${declaration.id} has no reader accounts" }
    private val id = declaration.id

    /** What a reader's model picker shows for this route (#191): the provider, who receives the text and who pays. */
    val label get() = declaration.label
    val recipient get() = declaration.recipient
    val payer get() = declaration.payer
    /** The tasks this provider declares, by [IntelligenceTask] id. */
    val tasks: Set<String> get() = declaration.tasks.map { it.task }.toSet()

    init {
        require(declaration.problems().isEmpty()) { "${declaration.id}: ${declaration.problems()}" }
        require(declaration.account.perReader)
    }

    private val flows = ConcurrentHashMap<String, Flow>()
    private val handoffs = ConcurrentHashMap<String, Handoff>()
    private val running = ConcurrentHashMap<String, Deferred<TaskResult>>()

    private class Flow(val owner: String, val id: String, val signIn: SignIn, val expires: Long)
    private class Handoff(val owner: String, val digest: ByteArray, val expires: Long)

    /** What a reader's device may show. The address is the provider's own page, never a WordPerch URL with a secret. */
    data class Pending(
        val id: String, val authorizeUrl: String, val domain: String, val expiresAt: Long,
        /** For a device-code sign-in, the code the reader types on the provider's page. */
        val userCode: String? = null,
    ) {
        override fun toString() = "Pending(redacted)"
    }

    data class QrReference(val reference: String, val expiresAt: Long) {
        override fun toString() = "QrReference(redacted)"
    }

    private fun connection(reader: String) = ReaderConnection(identity, reader, identity == Provider.CHATGPT && operator(reader))

    /** A route that serves only the operator refuses everyone else before anything starts (#170). */
    private fun signInAllowed(reader: String) {
        if (identity == Provider.CHATGPT && !operator(reader)) throw ReaderFailure("${id}_operator_only")
    }

    private fun reason(problem: ProviderProblem) =
        if (problem == ProviderProblem.UNSUPPORTED) "intelligence_conflict" else "${id}_${problem.wire}"

    /** Runs [action], turning a provider failure into a reader failure whose cause is safe for an operator. */
    private suspend fun <T> guarded(action: suspend () -> T): T = try {
        action()
    } catch (failure: ProviderFailure) {
        throw ReaderFailure(reason(failure.problem)).apply { initCause(failure.cause ?: failure) }
    }

    private fun prune() {
        val time = now()
        flows.values.filter { it.expires <= time }.forEach { flows.remove(it.id)?.signIn?.cancel() }
        handoffs.entries.removeIf { it.value.expires <= time }
    }

    suspend fun status(reader: String): AccountStatus {
        connection(reader)
        return guarded { accounts.status(reader) }
    }

    /**
     * For a screen that can't open the provider's page itself, the TV included: a single-use reference for a QR code.
     * It carries no token, code or personal data and is bound to this reader. Showing it is the only step a TV takes.
     */
    fun handoff(reader: String, surface: SignInSurface): QrReference {
        check(SignInStep.SHOW_HANDOFF.allowedOn(surface))
        connection(reader)
        signInAllowed(reader)
        prune()
        if (handoffs.values.count { it.owner == reader } >= 3) throw ReaderFailure("${id}_sign_in_busy")
        val reference = secretToken()
        val expires = now() + HANDOFF_SECONDS
        handoffs[reference.take(8)] = Handoff(reader, verifier(reference), expires)
        return QrReference(reference, expires)
    }

    /** The phone that scanned the QR code. A different signed-in reader, a reused or expired reference, or a TV fails. */
    suspend fun redeem(reader: String, surface: SignInSurface, reference: String): Pending {
        if (!SignInStep.OPEN_PROVIDER.allowedOn(surface)) throw ReaderFailure("${id}_sign_in_on_tv")
        prune()
        val key = reference.take(8)
        val held = handoffs[key]
        if (held == null || !MessageDigest.isEqual(held.digest, verifier(reference)) || !handoffs.remove(key, held))
            throw ReaderFailure("${id}_handoff_invalid")
        if (held.owner != reader) throw ReaderFailure("${id}_handoff_other_reader")
        return begin(reader, surface)
    }

    /** Starts the provider's own sign-in for this reader. One pending sign-in per reader at a time. */
    suspend fun begin(reader: String, surface: SignInSurface): Pending {
        if (!SignInStep.OPEN_PROVIDER.allowedOn(surface)) throw ReaderFailure("${id}_sign_in_on_tv")
        connection(reader)
        signInAllowed(reader)
        prune()
        flows.values.filter { it.owner == reader }.forEach { flows.remove(it.id)?.signIn?.cancel() }
        val signIn = guarded { accounts.beginSignIn(reader) }
        val flowId = secretToken()
        val expires = now() + SIGN_IN_SECONDS
        flows[flowId] = Flow(reader, flowId, signIn, expires)
        return Pending(flowId, signIn.authorizeUrl, signIn.domain, expires, signIn.userCode)
    }

    /** Passes the reader's one-time code once to their own sign-in. Returns only the account category. */
    suspend fun complete(reader: String, surface: SignInSurface, flowId: String, code: String): AccountStatus {
        if (!SignInStep.RELAY_CODE.allowedOn(surface)) throw ReaderFailure("${id}_sign_in_on_tv")
        prune()
        val flow = flows[flowId]
        if (flow == null || flow.owner != reader) throw ReaderFailure("${id}_sign_in_invalid")
        // A code in the wrong shape never reaches the provider and keeps the sign-in open, so the reader can paste again.
        val prepared = guarded { flow.signIn.prepare(code) }
        if (!flows.remove(flowId, flow)) throw ReaderFailure("${id}_sign_in_invalid")
        return guarded { flow.signIn.submit(prepared) }
    }

    /**
     * Where this reader's device-code sign-in stands: `waiting`, `connected`, `refused`, `expired`, or `cancelled` once
     * the flow is gone (cancelled on another device or replaced by a newer sign-in). A finished flow is let go.
     */
    fun progress(reader: String, flowId: String): String {
        val flow = flows[flowId]?.takeIf { it.owner == reader } ?: return "cancelled"
        if (flow.expires <= now()) {
            if (flows.remove(flowId, flow)) flow.signIn.cancel()
            return "expired"
        }
        return when (flow.signIn.finished) {
            null -> "waiting"
            true -> { flows.remove(flowId, flow); "connected" }
            false -> { flows.remove(flowId, flow); "refused" }
        }
    }

    fun cancelSignIn(reader: String, flowId: String) {
        val flow = flows[flowId] ?: return
        if (flow.owner == reader && flows.remove(flowId, flow)) flow.signIn.cancel()
    }

    /**
     * The provider's own sign-out for this reader, after ending their sign-ins and their running task. Returns false
     * when sign-out is unconfirmed, so the reader can finish at the provider.
     */
    suspend fun disconnect(reader: String): Boolean {
        connection(reader)
        flows.values.filter { it.owner == reader }.forEach { flows.remove(it.id)?.signIn?.cancel() }
        running[reader]?.cancel()
        return guarded { accounts.disconnect(reader) } == Disconnection.REMOVED
    }

    /**
     * One task for this reader with their own account only. The passages must already be fenced and approved.
     * One task per reader at a time; [cancel] from the same reader stops it. [receipt] is written just before the
     * provider is called and settled however the task ends; a task stopped before that leaves no receipt.
     */
    suspend fun run(reader: String, request: TaskRequest, receipt: TaskReceipt = TaskReceipt.NONE): TaskResult {
        require(request.reader == reader)
        val connection = connection(reader)
        val task = IntelligenceTask.from(request.task) ?: throw ReaderFailure("intelligence_conflict")
        // Text in and text out: a request carries passages only. Each declared combination stays separate.
        val declared = declaration.tasks.flatMap { c ->
            val declaredTask = IntelligenceTask.from(c.task) ?: return@flatMap emptyList()
            c.input.flatMap { input -> c.output.map { output -> Capability(declaredTask, shared(input), shared(output), c.live) } }
        }.toSet()
        val modalities = Modalities(declaration.tasks.flatMap { it.input }.map(::shared).toSet(),
            declaration.tasks.flatMap { it.output }.map(::shared).toSet(), declaration.tasks.any { it.live })
        val requested = Capability(task)
        if (!connection.permits(reader, requested, modalities, declared)) throw ReaderFailure("intelligence_conflict")
        precheck(reader)?.let { throw ReaderFailure(it) }
        return coroutineScope {
            // Every draft passes core's one grounding check before the caller's own checks (#183).
            var recorded = false
            var called = false
            var settled = false
            // The provider's own reference for the request, once it names one: how a cancelled task is billed (#17).
            val reference = java.util.concurrent.atomic.AtomicReference<String?>()
            val work = async(start = CoroutineStart.LAZY) {
                // Finish writing the receipt even if cancelled meanwhile, so it is settled below rather than left open.
                withContext(NonCancellable) { receipt.sending() }
                recorded = true
                ensureActive()
                called = true
                val bounded = request.bounded(receipt.ceiling ?: request.maxCost) { id ->
                    if (reference.compareAndSet(null, id)) {
                        receipt.reference(id)
                        request.onReference(id)
                    }
                }
                val result = try {
                    provider.run(bounded)
                } catch (failure: ProviderFailure) {
                    // The provider says it never ran the task, so nothing can have been charged.
                    if (failure.problem in refusals) withContext(NonCancellable) {
                        receipt.settle(TaskReceipt.Outcome.REFUSED)
                        settled = true
                    }
                    throw ReaderFailure(explain(reader, reason(failure.problem))).apply { initCause(failure.cause ?: failure) }
                }
                guarded {
                    try {
                        TaskResult(Grounding.check(request, result.draft), result.usage)
                    } catch (failure: ProviderFailure) {
                        // The provider ran and reported its usage; only the draft is unusable. Keep what it charged.
                        withContext(NonCancellable) {
                            receipt.settle(TaskReceipt.Outcome.Rejected(result.usage))
                            settled = true
                        }
                        throw failure
                    }
                }
            }
            if (running.putIfAbsent(reader, work) != null) {
                work.cancel()
                throw ReaderFailure("${id}_busy")
            }
            try {
                work.start()
                val result = work.await()
                withContext(NonCancellable) { receipt.settle(TaskReceipt.Outcome.Finished(result.usage)) }
                settled = true
                result
            } catch (stopped: CancellationException) {
                // Cancelled by the reader through [cancel], not by the caller going away.
                if (work.isCancelled && running[reader] === work) throw ReaderFailure("${id}_cancelled")
                throw stopped
            } finally {
                running.remove(reader, work)
                if (recorded && !settled) withContext(NonCancellable) {
                    // Before the call nothing was sent. After it, a cancelled or failed task may still have run: bill it
                    // as the provider's own record says if it has one yet, otherwise leave it unknown. Never send again.
                    val billed = reference.get()?.takeIf { called }?.let { usage(reader, it) }
                    receipt.settle(when {
                        billed != null -> TaskReceipt.Outcome.Reconciled(billed)
                        called -> TaskReceipt.Outcome.UNKNOWN
                        else -> TaskReceipt.Outcome.UNSENT
                    })
                }
            }
        }
    }

    fun cancel(reader: String) { running[reader]?.cancel() }

    /**
     * The provider's own record of a request it already sent for [reader], read without sending anything (#17). Null
     * when it has none yet, keeps none, or can't be asked now: the receipt then stays unknown.
     */
    suspend fun usage(reader: String, reference: String): wordperch.plugin.api.Usage? {
        connection(reader)
        return try {
            kotlinx.coroutines.withTimeoutOrNull(RECONCILE_MILLIS) { provider.usage(reader, reference) }
        } catch (_: ProviderFailure) { null }
    }

    private fun shared(modality: Modality) = SharedModality.valueOf(modality.name)

    companion object {
        /** Problems that mean the provider did not run the task. */
        val refusals = setOf(ProviderProblem.SIGNED_OUT, ProviderProblem.ACCOUNT, ProviderProblem.UNSUPPORTED,
            ProviderProblem.CREDIT, ProviderProblem.QUOTA)
        const val SIGN_IN_SECONDS = 600L
        /** One read of a provider's record. Reading it again later is the receipt's "Check again". */
        const val RECONCILE_MILLIS = 15_000L
        const val HANDOFF_SECONDS = 300L
    }
}

/**
 * Where core writes one provider task's receipt. The caller knows the book and the route's charge. [sending] runs
 * just before the provider is called and may throw to stop the task, at a limit for example; [settle] runs once,
 * however the task ends, and only after [sending] succeeded.
 */
internal interface TaskReceipt {
    suspend fun sending()
    suspend fun settle(outcome: Outcome)

    /** The most this request may cost, reserved by [sending] from the reader's spend bound (#17), or null. */
    val ceiling: Long? get() = null

    /**
     * The provider's reference for the request, kept as soon as it is known so a crash or restart mid-task still leaves
     * it behind to reconcile later. Called at most once, after [sending], on the provider's thread.
     */
    fun reference(id: String) = Unit

    sealed interface Outcome {
        class Finished(val usage: wordperch.plugin.api.Usage) : Outcome
        /** The provider ran and reported [usage], but core rejected its draft. */
        class Rejected(val usage: wordperch.plugin.api.Usage) : Outcome
        /** The provider said it did not run the task. */
        data object REFUSED : Outcome
        /** Cancelled or unclear after the call, and billed as the provider's own record reports [usage] (#17). */
        class Reconciled(val usage: wordperch.plugin.api.Usage) : Outcome
        /** Stopped before the provider was called. */
        data object UNSENT : Outcome
        /** Stopped or failed after the call: it may have run and may have been charged. */
        data object UNKNOWN : Outcome
    }

    companion object {
        val NONE = object : TaskReceipt {
            override suspend fun sending() = Unit
            override suspend fun settle(outcome: Outcome) = Unit
        }
    }
}
