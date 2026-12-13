package wordperch.connector

import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlinx.serialization.Serializable
import wordperch.intelligence.*

/** Sent over a private local channel only. Never derived from browser text, prompts or navigation. */
@Serializable
internal data class LocalReview(
    val id: String, val model: String, val passage: String, val live: Boolean, val expires: Long,
    val requester: String? = null,
) {
    override fun toString() = "LocalReview(redacted)"
}

/** One pending approval. Only the launcher may answer. There is deliberately no HTTP endpoint. */
internal class LocalDecision(private val now: () -> Long = { System.currentTimeMillis() / 1000 }) {
    private class Pending(val review: LocalReview, val answer: CompletableFuture<Boolean> = CompletableFuture())
    private var pending: Pending? = null
    private var closed = false

    fun request(model: Choice, task: PendingTask, present: (LocalReview) -> Unit): Boolean {
        require(PlanTrial.validLabel(model.title) && PlanTrial.accepts(task, task.context, task.revision, setOf(task.model)))
        return review(model, task, task.context == PlanTrial.live, present)
    }

    fun note(kind: String, model: Choice, task: PendingTask, present: (LocalReview) -> Unit): Boolean {
        require(PlanTrial.validLabel(model.title) && NoteTrial.accepts(task, kind, task.revision, setOf(task.model)))
        return review(model, task, kind == NoteTrial.live, present)
    }

    fun highlight(task: PendingTask, present: (LocalReview) -> Unit): Boolean {
        require(HighlightPractice.accepts(task))
        return review(Choice(task.model, HighlightPractice.label), task, false, present)
    }

    private fun review(model: Choice, task: PendingTask, live: Boolean, present: (LocalReview) -> Unit): Boolean {
        val seconds = task.expires - now()
        if (seconds !in 1..90) return false
        val request = LocalReview(digest("review", task.fingerprint(), model.slug, model.title, nonce()),
            model.title, task.passage, live, task.expires, task.initiator.takeIf(PlanTrial::companion))
        val active = Pending(request)
        synchronized(this) {
            if (closed || pending != null) return false
            pending = active
        }
        return try {
            present(request)
            active.answer.get(seconds, TimeUnit.SECONDS) && now() < task.expires && synchronized(this) { !closed }
        } catch (_: TimeoutException) {
            false
        } finally {
            synchronized(this) { pending = null; closed = true }
        }
    }

    @Synchronized fun answer(id: String, approved: Boolean): Boolean {
        val active = pending ?: return false
        if (closed || active.review.id != id || now() >= active.review.expires) return false
        return active.answer.complete(approved)
    }

    @Synchronized fun close() {
        closed = true
        pending?.answer?.complete(false)
    }
}
