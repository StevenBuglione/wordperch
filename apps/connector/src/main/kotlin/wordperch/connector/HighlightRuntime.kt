package wordperch.connector

import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.serialization.json.Json
import wordperch.intelligence.*

/** One read-only Explain request, executed without any account or provider client.
 * The independent decision window is the only source of approval. */
internal class HighlightRuntime(
    private val runtime: Runtime, private val decision: LocalDecision,
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    private val model = nonce()
    private val revision = nonce()
    private val announced = AtomicBoolean()
    private val used = AtomicBoolean()
    private val closed = AtomicBoolean()

    fun announce() {
        require(PlanTrial.origin(runtime.link.origin) && !closed.get() && announced.compareAndSet(false, true))
        val catalog = Json.encodeToString(mapOf(model to HighlightPractice.label))
        check(runtime.send("catalog", revision, catalog).status == "listed")
    }

    fun poll(present: (LocalReview) -> Unit): Boolean {
        check(announced.get() && !used.get() && !closed.get())
        val task = runtime.send("poll").task ?: return false
        require(HighlightPractice.accepts(task) && task.model == model && task.revision == revision &&
            task.binding == runtime.link.fingerprint() && task.expires in (now() + 1)..(now() + 70))
        check(used.compareAndSet(false, true))
        val proof = task.fingerprint()
        fun live() = check(!closed.get() && now() < task.expires)
        if (!decision.highlight(task, present)) {
            check(runtime.send("decline", proof).status == "declined")
            return true
        }
        live()
        val claim = runtime.send("claim", proof)
        check(claim.status == "claimed" && claim.dispatch == proof)
        live()
        val grant = runtime.send("dispatch", proof)
        check(grant.status == "dispatch" && grant.dispatch == proof)
        live()
        val answer = HighlightPractice.answer(task.passage)
        live()
        check(runtime.send("complete", proof, answer).status == "completed")
        return true
    }

    fun close() {
        if (!closed.compareAndSet(false, true)) return
        decision.close()
        runCatching { runtime.disconnect() }
    }
}
