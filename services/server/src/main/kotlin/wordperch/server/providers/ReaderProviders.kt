package wordperch.server.providers

import java.security.MessageDigest
import java.util.concurrent.ConcurrentHashMap
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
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
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    private val declaration = provider.declaration
    private val accounts = requireNotNull(provider.accounts) { "${declaration.id} has no reader accounts" }
    private val id = declaration.id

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

    private fun connection(reader: String) = ReaderConnection(identity, reader)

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
     * One task per reader at a time; [cancel] from the same reader stops it.
     */
    suspend fun run(reader: String, request: TaskRequest): TaskResult {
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
        return coroutineScope {
            // Every draft passes core's one grounding check before the caller's own checks (#183).
            val work = async(start = CoroutineStart.LAZY) {
                guarded { provider.run(request).let { TaskResult(Grounding.check(request, it.draft), it.usage) } }
            }
            if (running.putIfAbsent(reader, work) != null) {
                work.cancel()
                throw ReaderFailure("${id}_busy")
            }
            try {
                work.start()
                work.await()
            } catch (stopped: CancellationException) {
                // Cancelled by the reader through [cancel], not by the caller going away.
                if (work.isCancelled && running[reader] === work) throw ReaderFailure("${id}_cancelled")
                throw stopped
            } finally {
                running.remove(reader, work)
            }
        }
    }

    fun cancel(reader: String) { running[reader]?.cancel() }

    private fun shared(modality: Modality) = SharedModality.valueOf(modality.name)

    companion object {
        const val SIGN_IN_SECONDS = 600L
        const val HANDOFF_SECONDS = 300L
    }
}
