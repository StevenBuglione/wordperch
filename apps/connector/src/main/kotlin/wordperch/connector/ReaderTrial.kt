package wordperch.connector

import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.serialization.json.Json
import wordperch.intelligence.*

/** One pairing, one session, one explicitly approved fictional sentence. Only opaque
 * per-link choices and display names cross the loopback boundary before approval.
 * Live plan inference is confined to the test source set. */
internal class ReaderTrial(
    private val runtime: Runtime,
    private val kind: String,
    private val vault: Vault,
    private val account: Account,
    private val visible: () -> List<Choice>,
    private val now: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    private val revision = nonce()
    private val used = AtomicBoolean()
    private val models = linkedMapOf<String, Choice>()
    private val credential = current()

    private fun current(): String = vault.exclusive {
        val connection = requireNotNull(vault.connection(account))
        val session = requireNotNull(connection.usableSession)
        require(connection.registration != null && session.plan && session.expires > now() + 90)
        connection.revision
    }

    init {
        require((PlanTrial.supported(kind) || NoteTrial.supported(kind)) && PlanTrial.origin(runtime.link.origin) &&
            account.link == runtime.link && account.route == Route.CHATGPT)
    }

    fun announce() {
        require(models.isEmpty())
        val catalog = visible()
        require(current() == credential && catalog.distinctBy { it.slug }.size == catalog.size)
        val offered = catalog.filter { it.supportsPlanExplain(true) }
        require(offered.size in 1..32 && offered.distinctBy { it.title }.size == offered.size)
        for (model in offered) {
            require(PlanTrial.validLabel(model.title))
            models[nonce()] = model
        }
        val menu = Json.encodeToString(models.mapValues { it.value.title })
        require(runtime.send("catalog", revision, menu).status == "listed")
    }

    /** False means no action yet. Returning true or throwing ends the experiment. */
    fun poll(approve: (Choice) -> Boolean, exchange: (String, String) -> String): Boolean =
        review({ model, _ -> approve(model) }, exchange)

    fun review(approve: (Choice, PendingTask) -> Boolean, exchange: (String, String) -> String): Boolean {
        check(models.isNotEmpty() && !used.get())
        val task = runtime.send("poll").task ?: return false
        require(task.binding == runtime.link.fingerprint() && task.expires in (now() + 1)..(now() + 90))
        if (NoteTrial.supported(kind)) {
            require(task.expires <= now() + 70 && NoteTrial.accepts(task, kind, revision, models.keys))
        } else require(PlanTrial.accepts(task, kind, revision, models.keys))
        check(used.compareAndSet(false, true))
        val plan = task.fingerprint()
        val selected = models.getValue(task.model)
        fun live() {
            if (now() >= task.expires || current() != credential) throw ProviderFailure(Problem.STALE)
        }
        try {
            live()
            val action = PlanExplain.prepare(vault, account, selected, now())
            if (!approve(selected, task)) {
                check(runtime.send("decline", plan).status == "declined")
                return true
            }
            live()
            val grant = runtime.send("claim", plan)
            check(grant.status == "claimed" && grant.dispatch == plan)
            val answer = action.runOnce(vault, account, true, now, visible, release = {
                live()
                val confirmation = runtime.send("dispatch", plan)
                check(confirmation.status == "dispatch" && confirmation.dispatch == plan)
                live()
            }, exchange = exchange)
            live()
            check(runtime.send("complete", plan, answer).status == "completed")
            return true
        } catch (failure: Exception) {
            val reason = when ((failure as? ProviderFailure)?.problem) {
                Problem.LIMIT -> "limit"
                Problem.STALE, Problem.SIGN_IN, Problem.MODEL, Problem.PLAN -> "changed"
                else -> "failed"
            }
            runCatching { runtime.send(reason, plan) }
            throw failure
        }
    }
}
