package wordperch.server

import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.Usage
import wordperch.server.assistant.*
import wordperch.server.auth.ReaderPermissionStore
import wordperch.server.auth.ReaderPermissions
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.Intelligence
import wordperch.server.providers.LedgerReceipt
import wordperch.server.providers.TaskReceipt
import wordperch.study.*
import kotlin.test.*

/**
 * Receipts for known, late, mismatched and missing provider usage, the reader's limits and their privacy (#52). All
 * records are deterministic stand-ins; nothing reaches a real provider.
 */
class IntelligenceUsageTest {
    @get:Rule val directory = TemporaryFolder()
    private var clock = 2_000_000_000L

    private fun scenario(test: suspend IntelligenceFixture.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath()).use { withTimeout(15_000) { it.test() } }
    }

    private fun IntelligenceFixture.receipt(charge: String = "unknown", reader: String = "one", model: String = "stand-in-1") =
        LedgerReceipt(store, reader, "book", "explain", model, "claude", charge, { clock })

    private suspend fun LedgerReceipt.run(outcome: TaskReceipt.Outcome) { sending(); settle(outcome) }

    private fun IntelligenceFixture.row(id: String, reader: String = "one") =
        store.dataSource.connection.use { Intelligence.receipt(it, reader, id) }

    private fun IntelligenceFixture.summary(reader: String = "one") =
        store.dataSource.connection.use { Intelligence.summary(it, reader, clock) }

    private fun IntelligenceFixture.limit(daily: Int?, monthly: Int?, reader: String = "one") = store.transaction {
        ReaderPermissionStore.write(it, reader, ReaderPermissions(dailyRequests = daily, monthlyRequests = monthly), clock)
    }

    @Test fun aKnownReceiptKeepsTheProvidersTokensAndCost() = scenario {
        val known = receipt()
        known.run(TaskReceipt.Outcome.Finished(Usage(model = "stand-in-1", inputUnits = 1200, outputUnits = 300,
            cost = 4_200, currency = "USD", reference = "ref-1")))
        val r = assertNotNull(row(known.id))
        assertEquals("completed", r.state)
        assertEquals("confirmed", r.charge)
        assertEquals("claude", r.provider)
        assertEquals(1200L to 300L, r.inputTokens to r.outputTokens)
        assertEquals(4_200L to "USD", r.cost to r.currency)
        assertNull(r.requestedModel)
        assertEquals(listOf(UsageCost("USD", 4_200)), summary().costs)
        assertEquals(0, summary().unpriced)
    }

    @Test fun aMissingCostIsUnknownNeverFree() = scenario {
        val metered = receipt()
        metered.run(TaskReceipt.Outcome.Finished(Usage(model = "stand-in-1", inputUnits = 10)))
        assertEquals("unknown", row(metered.id)!!.charge)
        assertNull(row(metered.id)!!.cost)
        val estimated = receipt()
        estimated.run(TaskReceipt.Outcome.Finished(Usage(cost = 3_000_000, currency = "credits", estimated = true)))
        assertEquals("estimate", row(estimated.id)!!.charge)
        val plan = receipt("allowance")
        plan.run(TaskReceipt.Outcome.Finished(Usage(cost = 99, currency = "USD")))
        // A plan request draws on the allowance; a cost the provider sends doesn't turn it into a charge.
        assertEquals("allowance", row(plan.id)!!.charge)
        val totals = summary()
        assertEquals(3, totals.month)
        assertEquals(1, totals.unpriced)
        assertEquals(listOf(UsageCost("credits", 3_000_000, estimated = true)), totals.costs)
    }

    @Test fun aMismatchedModelShowsWhatTheProviderReported() = scenario {
        val asked = receipt(model = "stand-in-1")
        asked.run(TaskReceipt.Outcome.Finished(Usage(model = "stand-in-2", cost = 10, currency = "USD")))
        val r = row(asked.id)!!
        assertEquals("stand-in-2", r.model)
        assertEquals("stand-in-1", r.requestedModel)
    }

    @Test fun aMissingRecordStaysUncertainUntilALateReceiptOrTheReader() = scenario {
        val lost = receipt()
        lost.sending()
        store.transaction { Intelligence.expireReceipts(it, clock + 15 * 60) }
        val unknown = row(lost.id)!!
        assertEquals("unknown", unknown.state)
        assertTrue(unknown.uncertain)
        assertEquals(1, summary().uncertain)
        assertEquals(listOf(lost.id), store.dataSource.connection.use { Intelligence.usage(it, "one", clock) }.map { it.id })

        // A late receipt settles it without a second request.
        clock += 20 * 60
        lost.settle(TaskReceipt.Outcome.Finished(Usage(cost = 500, currency = "USD")))
        val late = row(lost.id)!!
        assertEquals("completed", late.state)
        assertEquals("confirmed", late.charge)
        assertFalse(late.uncertain)

        // With no receipt at all, only the reader can say it wasn't charged, and can take that back.
        val missing = receipt()
        missing.run(TaskReceipt.Outcome.UNKNOWN)
        assertEquals(2, summary().month)
        val marked = store.transaction { Intelligence.resolve(it, "one", missing.id, true) }
        assertEquals("not_charged", marked.resolution)
        assertFalse(marked.uncertain)
        assertEquals(1, summary().month)
        assertEquals(0, summary().uncertain)
        // A marked request receives no late receipt.
        missing.settle(TaskReceipt.Outcome.Finished(Usage(cost = 1, currency = "USD")))
        assertEquals("unknown", row(missing.id)!!.state)
        store.transaction { Intelligence.resolve(it, "one", missing.id, false) }
        assertEquals(2, summary().month)
        // A settled request can't be marked.
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> {
            store.transaction { Intelligence.resolve(it, "one", lost.id, true) }
        }.reason)
    }

    @Test fun refusedAndUnsentRequestsCostNothingAndDontCount() = scenario {
        val refused = receipt()
        refused.run(TaskReceipt.Outcome.REFUSED)
        assertEquals("refused" to "none", row(refused.id)!!.let { it.state to it.charge })
        val unsent = receipt()
        unsent.run(TaskReceipt.Outcome.UNSENT)
        assertNull(row(unsent.id))
        assertEquals(0, summary().month)
    }

    @Test fun limitsWarnAtEightyPercentAndStopAtTheLimit() = scenario {
        limit(daily = 5, monthly = 6)
        repeat(3) { receipt().run(TaskReceipt.Outcome.Finished(Usage())) }
        assertEquals("ok", summary().level)
        receipt().run(TaskReceipt.Outcome.Finished(Usage()))
        assertEquals("warning", summary().level)
        receipt().run(TaskReceipt.Outcome.Finished(Usage()))
        assertEquals("stopped", summary().level)
        assertEquals("daily", summary().stoppedBy)
        val stopped = receipt()
        assertEquals("intelligence_limit_daily", assertFailsWith<ReaderFailure> { stopped.sending() }.reason)
        assertNull(row(stopped.id))
        // The day passes; the 30 days still hold five of six.
        clock += Intelligence.DAY
        assertEquals(0 to 5, summary().day to summary().month)
        receipt().run(TaskReceipt.Outcome.Finished(Usage()))
        assertEquals("intelligence_limit_monthly", assertFailsWith<ReaderFailure> { receipt().sending() }.reason)
        // The other reader has no limit and none of these requests.
        assertEquals(0, summary("two").month)
        assertEquals("ok", summary("two").level)
    }

    @Test fun aLimitStopsLocalWorkBeforeTheModelIsCalled() = scenario {
        limit(daily = 1, monthly = null)
        val page = library.study(reader, false, "book", StudyRequest("explain", noteId = "none"), models).complete()
        assertTrue(page.blocks.any { it.ai })
        assertEquals(1, calls.size)
        runCatching { library.askForReader(reader, "book", AskRequest("Where did Mara leave the key?"), models) }
        assertEquals(1, calls.size)
        assertEquals("stopped", library.intelligence(reader, false, models).usage!!.level)
    }

    @Test fun usageIsPrivateToEachReaderAndAbsentOnSharedScreens() = scenario {
        val mine = receipt()
        mine.run(TaskReceipt.Outcome.UNKNOWN)
        assertEquals(mine.id, library.modelReceipt(reader, mine.id).id)
        assertEquals("intelligence_receipt_not_found", assertFailsWith<ReaderFailure> { library.modelReceipt(other, mine.id) }.reason)
        assertEquals("intelligence_conflict", assertFailsWith<ReaderFailure> {
            library.resolveReceipt(other, mine.id, ReceiptResolution(true))
        }.reason)
        assertNull(row(mine.id)!!.resolution)
        assertNotNull(library.intelligence(reader, false, models).usage)
        assertNull(library.intelligence(tv, true, models).usage)
        assertTrue(library.intelligence(tv, true, models).recent.isEmpty())
    }

    @Test fun countsSurviveARestart() = scenario {
        limit(daily = 10, monthly = 20)
        receipt().run(TaskReceipt.Outcome.Finished(Usage(cost = 70, currency = "USD")))
        receipt().run(TaskReceipt.Outcome.UNKNOWN)
        val before = summary()
        restartLibrary()
        assertEquals(before, summary())
        assertEquals(UsageSummary(2, 2, UsageLimits(10, 20), 1, listOf(UsageCost("USD", 70)), 1), before)
    }
}
