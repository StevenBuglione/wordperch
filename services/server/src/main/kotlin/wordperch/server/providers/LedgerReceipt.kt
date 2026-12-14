package wordperch.server.providers

import java.util.UUID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import wordperch.server.install.Store

/**
 * A provider task's receipt in the reader's own history. [sending] checks the reader's limits and writes the receipt
 * in one transaction, so a reader at a limit sends nothing. [charge] is what the route costs: `allowance` for a plan,
 * `unknown` for a metered account until the provider reports usage, `none` for a route that costs nothing.
 */
internal class LedgerReceipt(
    private val store: Store,
    private val reader: String,
    private val book: String,
    private val task: String,
    private val model: String,
    private val provider: String,
    private val charge: String,
    private val now: () -> Long,
    val id: String = UUID.randomUUID().toString(),
) : TaskReceipt {
    @Volatile override var ceiling: Long? = null
        private set

    override suspend fun sending() = withContext(Dispatchers.IO) {
        ceiling = store.transaction { db ->
            Intelligence.record(db, reader, book, task, model, now(), id, destination = provider, provider = provider, charge = charge)
        }
    }

    override fun reference(id: String) {
        store.transaction { db -> Intelligence.reference(db, reader, this.id, id) }
    }

    override suspend fun settle(outcome: TaskReceipt.Outcome) {
        withContext(Dispatchers.IO) {
            store.transaction { db ->
                when (outcome) {
                    is TaskReceipt.Outcome.Finished -> Intelligence.report(db, reader, id, "completed", now(), outcome.usage.reported())
                    is TaskReceipt.Outcome.Rejected -> Intelligence.report(db, reader, id, "failed", now(), outcome.usage.reported())
                    is TaskReceipt.Outcome.Reconciled -> Intelligence.report(db, reader, id, "failed", now(), outcome.usage.reported())
                    TaskReceipt.Outcome.REFUSED -> Intelligence.refuse(db, reader, id, now())
                    TaskReceipt.Outcome.UNSENT -> Intelligence.withdraw(db, reader, id)
                    TaskReceipt.Outcome.UNKNOWN -> Intelligence.settle(db, reader, id, if (charge == "none") "failed" else "unknown", now())
                }
            }
        }
    }
}

internal fun wordperch.plugin.api.Usage.reported() =
    ReportedUsage(model, inputUnits, outputUnits, cost, currency, estimated, reference)
