package wordperch.connector

import java.util.concurrent.atomic.AtomicBoolean
import kotlinx.serialization.json.Json
import wordperch.intelligence.*

/** One pairing and one session. A real highlight also requires the calling reader's
 * saved slot, exact preferred model, operation and credential revision. */
internal class ReaderTrial(
    private val runtime: Runtime,
    private val kind: String,
    private val vault: Vault,
    private val account: Account,
    private val visible: () -> List<Choice>,
    private val selection: PersonalSelection? = null,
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
        require(PlanTrial.origin(runtime.link.origin) && account.route == Route.CHATGPT)
        if (kind == PassagePlan.kind) {
            require(selection != null && account.personal && account.slot == selection.slot &&
                credential == selection.revision && account.link == personalScope(runtime.link.origin, selection.reader) &&
                runtime.link.reader == digest("reader", runtime.link.installation, selection.reader))
        } else require(selection == null && (PlanTrial.supported(kind) || NoteTrial.supported(kind)) &&
            account.link == runtime.link)
    }

    fun announce() {
        require(models.isEmpty())
        val catalog = visible()
        require(current() == credential && catalog.distinctBy { it.slug }.size == catalog.size)
        val offered = catalog.filter { it.supportsPlanExplain(true) && (selection == null ||
            it.slug == selection.model.slug && it.title == selection.model.title) }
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
        if (kind == PassagePlan.kind) {
            require(task.id == selection?.operation && task.expires <= now() + 70 &&
                PassagePlan.accepts(task, revision, models.keys))
        } else if (NoteTrial.supported(kind)) {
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
            val action = PlanExplain.prepare(vault, account, selected, now(), task.takeIf { kind == PassagePlan.kind })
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
