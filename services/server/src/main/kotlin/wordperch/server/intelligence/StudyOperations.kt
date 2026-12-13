package wordperch.server.intelligence

import java.security.SecureRandom
import java.time.Clock
import java.util.Base64
import java.util.UUID
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec
import kotlinx.coroutines.*
import kotlinx.serialization.json.Json
import wordperch.server.assistant.StudyStream
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.LocalChoice
import wordperch.study.*

internal fun staleStudy(): Nothing = throw ReaderFailure("intelligence_conflict")

/** A short-lived server capability. Nothing supplied at run time can replace the recipe,
 * session, grant, model, passages or payer. No reader secret or provider output goes to disk. */
internal class StudyOperations(private val clock: Clock) : AutoCloseable {
    private val key = SecretKeySpec(ByteArray(32).also(SecureRandom()::nextBytes), "HmacSHA256")
    private val entries = mutableMapOf<Pair<String, String>, Ticket>()
    private val cleanup = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun now() = clock.instant().epochSecond

    fun seal(vararg fields: String): String {
        val mac = Mac.getInstance("HmacSHA256").apply { init(key) }
        return Base64.getUrlEncoder().withoutPadding().encodeToString(
            mac.doFinal(Json.encodeToString(fields.toList()).encodeToByteArray()))
    }

    @Synchronized private fun prune() {
        val time = now()
        entries.entries.removeIf { (_, ticket) ->
            (ticket.expires <= time).also { if (it) ticket.expire() }
        }
    }

    @Synchronized fun prepare(
        reader: String, session: String, book: String, request: StudyRequest, plan: StudyPlan,
    ): PreparedStudy {
        prune()
        val id = requireNotNull(request.operationId)
        val key = reader to id
        val previous = entries[key]
        if (previous != null) {
            previous.match(session, book, null)
            if (request != previous.request || plan.proof != previous.proof) staleStudy()
            return previous.describe(plan)
        }
        if (entries.size >= 512 || entries.keys.count { it.first == reader } >= 64)
            throw ReaderFailure("local_provider_busy")
        val ticket = Ticket(session, book, request, plan, now() + 120)
        entries[key] = ticket
        cleanup.launch { delay(120_000); prune() }
        return ticket.describe(plan)
    }

    @Synchronized fun lookup(reader: String, session: String, id: String, book: String? = null,
                             preparation: String? = null): Ticket? {
        prune()
        return entries[reader to id]?.also { it.match(session, book, preparation) }
    }

    /** A finished quiz leaves only aggregate counts on disk. Keep its grades
     * on existing tickets until their original expiry so Back can show feedback.
     * Call after the grading transaction, outside the database lock. */
    @Synchronized fun finishQuiz(reader: String, book: String, edition: String, page: StudyPage) {
        val round = page.session ?: return
        if (page.questions.isEmpty() || page.results.size != page.questions.size) return
        prune()
        entries.forEach { (key, ticket) ->
            if (key.first == reader && ticket.book == book && ticket.edition == edition)
                ticket.finishQuiz(round, page.results)
        }
    }

    /** Release retained results and fence in-flight work before deleting persistent data.
     * Call outside a transaction so a publisher can finish its short write without a lock cycle. */
    @Synchronized fun invalidate(reader: String, book: String? = null, session: String? = null): List<String> {
        val removed = mutableListOf<String>()
        entries.entries.removeIf { (key, ticket) ->
            val matches = key.first == reader && (book == null || book == ticket.book) &&
                (session == null || ticket.belongsTo(session))
            if (matches) {
                ticket.expire()
                removed += key.second
            }
            matches
        }
        return removed
    }

    @Synchronized override fun close() {
        cleanup.cancel()
        entries.values.forEach { it.expire() }
        entries.clear()
    }

    inner class Ticket(
        private val session: String, val book: String, val request: StudyRequest, plan: StudyPlan, val expires: Long,
    ) {
        val proof = plan.proof
        val companionChoice = plan.companionChoice
        val comparisonAllowed = plan.comparisonAllowed
        val choice = plan.choice
        val edition = plan.edition
        private val dispatch = plan.dispatch
        private val preparation = UUID.randomUUID().toString()
        private val result = CompletableDeferred<StudyPage>()
        private val saves = mutableMapOf<StudySave, String>()
        private var state = "prepared"
        @Volatile var dispatched = false
        private var worker: Job? = null

        private var quizSession: String? = null
        @Volatile var finalGrades: List<Boolean>? = null
            private set

        @Synchronized fun finishQuiz(round: String, grades: List<Boolean>) {
            if (quizSession == round && !invalidated) finalGrades = grades.toList()
        }

        private var invalidated = false
        fun belongsTo(actor: String) = actor == session

        @Synchronized fun match(actor: String, title: String?, token: String?) {
            if (actor != session || title != null && title != book || token != null && token != preparation) staleStudy()
        }

        @Synchronized fun describe(plan: StudyPlan): PreparedStudy {
            ensureLive()
            if (plan.dispatch && !dispatch) staleStudy()
            val preview = plan.preview
            val dispatch = plan.dispatch
            companionChoice?.let {
                if (it != plan.companionChoice || !dispatch) staleStudy()
                val target = HighlightTarget.from(it.id)?.takeIf { target -> target.accepts(it) } ?: staleStudy()
                return PreparedStudy(request.operationId!!, preparation, expires, "explain", target.recipient,
                    it.label, target.destination, target.billing, preview.upTo, excerpts = 1, preview = preview,
                    modelId = it.id, supportsSaving = true)
            }
            return PreparedStudy(
                request.operationId!!, preparation, expires, request.mode,
                if (dispatch) "Ollama" else "WordPerch", choice?.provider?.model?.takeIf { dispatch },
                if (dispatch) "local" else "source", "none", preview.upTo, if (dispatch) request.excerptCount(preview) else 0,
                preview = preview.takeIf { dispatch && it.preparing }, modelId = choice?.provider?.choiceId?.takeIf { dispatch },
                supportsSaving = request.mode in setOf("explain", "recap"),
                cachedModel = choice?.provider?.takeUnless { dispatch }?.let { TrialChoice(it.choiceId, it.model) },
                comparisonAllowed = comparisonAllowed && plan.comparisonAllowed, compareTo = request.compareTo,
            )
        }

        @Synchronized fun ensureLive() {
            if (invalidated || now() >= expires || state == "cancelled" || state == "failed") staleStudy()
        }

        @Synchronized fun status(cancel: Boolean): StudyOperation {
            if (cancel && state in listOf("prepared", "running")) {
                state = "cancelled"
                result.completeExceptionally(ReaderFailure("intelligence_conflict"))
                worker?.cancel()
            }
            return StudyOperation(request.operationId!!, state)
        }

        @Synchronized fun expire() {
            invalidated = true
            finalGrades = null
            status(true)
        }

        /** Serialize the cancellation fence with the short publication transaction, never with inference. */
        @Synchronized fun reserve(write: () -> Unit) {
            ensureLive()
            if (state != "running" || dispatched || companionChoice == null) staleStudy()
            write()
            dispatched = true
        }

        @Synchronized fun publish(commit: () -> StudyPage): StudyPage {
            ensureLive()
            if (state != "running") staleStudy()
            val page = commit()
            if (page.mode == "quiz") quizSession = page.session
            state = "completed"
            worker = null
            result.complete(page)
            return page
        }

        suspend fun completed(): StudyPage {
            ensureLive()
            if (!result.isCompleted) staleStudy()
            return result.await()
        }

        @Synchronized fun save(input: StudySave, write: (String?) -> SavedParagraph): SavedParagraph {
            ensureLive()
            if (state != "completed") staleStudy()
            return write(saves[input]).also { saves[input] = it.noteId }
        }

        @Synchronized fun checkPlan(plan: StudyPlan) {
            ensureLive()
            if ((state == "prepared" || companionChoice != null) &&
                (proof != plan.proof || !dispatch && plan.dispatch || companionChoice != plan.companionChoice)) staleStudy()
        }

        @Synchronized private fun acquire(job: Job, plan: StudyPlan): Boolean {
            ensureLive()
            if (state != "prepared") return false
            if (proof != plan.proof || !dispatch && plan.dispatch) staleStudy()
            state = "running"
            worker = job
            return true
        }

        /** A follower waits for the same terminal frame. Cancelling a wait cannot start new work. */
        suspend fun execute(
            plan: StudyPlan, emit: suspend (StudyPage) -> Unit,
            recheck: suspend (StudyPage) -> Unit, onFailure: suspend (String) -> Unit,
        ): StudyPage = coroutineScope {
            if (!acquire(coroutineContext.job, plan)) {
                val page = result.await()
                recheck(page)
                ensureLive()
                return@coroutineScope page
            }
            try {
                val stream = plan.start(this@Ticket)
                val page = stream.finish?.invoke(emit) ?: stream.first
                if (!result.isCompleted) {
                    recheck(page)
                    publish { page }
                }
                page
            } catch (failure: Throwable) {
                val failureState = synchronized(this@Ticket) {
                    worker = null
                    if (state == "running") state = if (failure is CancellationException) "cancelled" else "failed"
                    result.completeExceptionally(ReaderFailure("intelligence_conflict"))
                    state
                }
                if (failureState != "completed") withContext(NonCancellable) { onFailure(failureState) }
                throw failure
            }
        }
    }
}

/** Held for just this request. The registry never retains a closure over a reader grant. */
internal class StudyPlan(
    val preview: StudyPage, val edition: String, val proof: String, val choice: LocalChoice? = null,
    val dispatch: Boolean = false, val comparisonAllowed: Boolean = false,
    val companionChoice: TrialChoice? = null,
    val start: suspend (StudyOperations.Ticket?) -> StudyStream = { StudyStream(preview) },
)
