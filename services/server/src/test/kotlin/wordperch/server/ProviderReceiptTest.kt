package wordperch.server

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import wordperch.plugin.api.Draft
import wordperch.plugin.api.IntelligenceProvider
import wordperch.plugin.api.ProviderFailure
import wordperch.plugin.api.ProviderProblem
import wordperch.plugin.api.TaskRequest
import wordperch.plugin.api.TaskResult
import wordperch.plugin.api.Usage
import wordperch.plugin.testing.provider.FakeProvider
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.ReaderProviders
import wordperch.server.providers.TaskReceipt
import wordperch.study.providers.Provider
import wordperch.study.providers.SignInSurface
import kotlin.test.*

/** Core writes a provider task's receipt just before the call and settles it however the task ends (#52). */
class ProviderReceiptTest {
    private val fake = FakeProvider()
    private var next: (suspend (TaskRequest) -> TaskResult)? = null
    /** What the stand-in provider's own records hold, by reference, and what it was asked. */
    private val records = java.util.concurrent.ConcurrentHashMap<String, Usage>()
    private val lookups = java.util.concurrent.CopyOnWriteArrayList<String>()
    private val scripted = object : IntelligenceProvider by fake {
        override suspend fun run(request: TaskRequest): TaskResult = next?.also { next = null }?.invoke(request) ?: fake.run(request)
        override suspend fun usage(reader: String, reference: String): Usage? { lookups += "$reader:$reference"; return records[reference] }
    }
    private val readers = ReaderProviders(scripted, Provider.CLAUDE) { 1_000L }

    /** Records what core told it, in order. */
    private class Recording(val gate: CompletableDeferred<Unit>? = null, val limit: Boolean = false,
                            override val ceiling: Long? = null) : TaskReceipt {
        val events = java.util.concurrent.CopyOnWriteArrayList<String>()
        override fun reference(id: String) { events += "reference:$id" }
        override suspend fun sending() {
            gate?.await()
            if (limit) throw ReaderFailure("intelligence_limit_daily")
            events += "sending"
        }
        override suspend fun settle(outcome: TaskReceipt.Outcome) {
            events += when (outcome) {
                is TaskReceipt.Outcome.Finished -> "finished:${outcome.usage.model}:${outcome.usage.cost}"
                is TaskReceipt.Outcome.Rejected -> "rejected:${outcome.usage.model}:${outcome.usage.cost}"
                is TaskReceipt.Outcome.Reconciled -> "reconciled:${outcome.usage.reference}:${outcome.usage.cost}"
                TaskReceipt.Outcome.REFUSED -> "refused"
                TaskReceipt.Outcome.UNSENT -> "unsent"
                TaskReceipt.Outcome.UNKNOWN -> "unknown"
            }
        }
    }

    private fun request() = TaskRequest("reader-a", "explain", listOf(FakeProvider.PASSAGE))
    private fun signIn() = runBlocking {
        val pending = readers.begin("reader-a", SignInSurface.PHONE)
        readers.complete("reader-a", SignInSurface.PHONE, pending.id, FakeProvider.GOOD_CODE)
    }

    @Test fun aFinishedTaskCarriesTheProvidersUsage() = runBlocking {
        signIn()
        next = { TaskResult(fake.run(it).draft, Usage(model = "fake-2", inputUnits = 120, outputUnits = 40, cost = 900, currency = "USD")) }
        val receipt = Recording()
        readers.run("reader-a", request(), receipt)
        // The fake reports its reference as soon as it has one, as a provider that bills later does (#17).
        assertEquals(listOf("sending", "reference:fake-1", "finished:fake-2:900"), receipt.events)
    }

    @Test fun aLimitStopsTheTaskBeforeTheProviderIsCalled() {
        signIn()
        val receipt = Recording(limit = true)
        val failure = assertFailsWith<ReaderFailure> { runBlocking { readers.run("reader-a", request(), receipt) } }
        assertEquals("intelligence_limit_daily", failure.reason)
        assertTrue(receipt.events.isEmpty())
        assertTrue(fake.ran.isEmpty())
    }

    @Test fun cancellingBeforeTheCallLeavesNothingToCharge() = runBlocking {
        signIn()
        val gate = CompletableDeferred<Unit>()
        val receipt = Recording(gate)
        val task = async(Dispatchers.Default) { runCatching { readers.run("reader-a", request(), receipt) } }
        delay(200)
        readers.cancel("reader-a")
        gate.complete(Unit)
        assertEquals("fake_cancelled", (task.await().exceptionOrNull() as ReaderFailure).reason)
        // The receipt was written, then withdrawn: the provider never ran.
        assertEquals(listOf("sending", "unsent"), receipt.events)
        assertTrue(fake.ran.isEmpty())
    }

    @Test fun cancellingAfterTheCallLeavesTheChargeUnknown() = runBlocking {
        signIn()
        fake.stallNextRun()
        val receipt = Recording()
        val task = async(Dispatchers.Default) { runCatching { readers.run("reader-a", request(), receipt) } }
        delay(300)
        readers.cancel("reader-a")
        assertEquals("fake_cancelled", (task.await().exceptionOrNull() as ReaderFailure).reason)
        assertEquals(listOf("sending", "unknown"), receipt.events)
    }

    @Test fun aProviderOutOfQuotaRefusesWithoutACharge() {
        signIn()
        next = { throw ProviderFailure(ProviderProblem.QUOTA) }
        val receipt = Recording()
        assertEquals("fake_quota", assertFailsWith<ReaderFailure> { runBlocking { readers.run("reader-a", request(), receipt) } }.reason)
        assertEquals(listOf("sending", "refused"), receipt.events)
    }

    @Test fun anUngroundedDraftKeepsWhatTheProviderCharged() {
        signIn()
        // The provider ran and billed, but its evidence quotes nothing in the passage, so core rejects the draft.
        next = { TaskResult(Draft.Explanation("A guess.", "words found nowhere in the passage"), Usage(model = "fake-2", cost = 700, currency = "USD")) }
        val receipt = Recording()
        assertEquals("fake_failed", assertFailsWith<ReaderFailure> { runBlocking { readers.run("reader-a", request(), receipt) } }.reason)
        assertEquals(listOf("sending", "rejected:fake-2:700"), receipt.events)
    }

    @Test fun aFailureAfterTheCallLeavesTheChargeUnknown() {
        signIn()
        next = { throw ProviderFailure(ProviderProblem.UNAVAILABLE) }
        val receipt = Recording()
        assertEquals("fake_unavailable", assertFailsWith<ReaderFailure> { runBlocking { readers.run("reader-a", request(), receipt) } }.reason)
        assertEquals(listOf("sending", "unknown"), receipt.events)
    }

    /** #17: the provider names its request first; a cancelled task is then billed as the provider recorded it. */
    @Test fun aCancelledTaskIsBilledAsTheProviderRecordedIt() = runBlocking {
        signIn()
        val named = CompletableDeferred<Unit>()
        next = { request ->
            request.onReference("gen-17")
            request.onReference("gen-other")
            named.complete(Unit)
            kotlinx.coroutines.awaitCancellation()
        }
        records["gen-17"] = Usage(model = "fake-2", inputUnits = 97, outputUnits = 25, cost = 0, currency = "USD", reference = "gen-17")
        val receipt = Recording()
        val task = async(Dispatchers.Default) { runCatching { readers.run("reader-a", request(), receipt) } }
        named.await()
        readers.cancel("reader-a")
        assertEquals("fake_cancelled", (task.await().exceptionOrNull() as ReaderFailure).reason)
        // Only the first reference counts; the record is read once, and nothing is sent again.
        assertEquals(listOf("sending", "reference:gen-17", "reconciled:gen-17:0"), receipt.events)
        assertEquals(listOf("reader-a:gen-17"), lookups)
    }

    @Test fun aCancelledTaskWithoutARecordYetStaysUnknown() = runBlocking {
        signIn()
        val named = CompletableDeferred<Unit>()
        next = { request -> request.onReference("gen-late"); named.complete(Unit); kotlinx.coroutines.awaitCancellation() }
        val receipt = Recording()
        val task = async(Dispatchers.Default) { runCatching { readers.run("reader-a", request(), receipt) } }
        named.await()
        readers.cancel("reader-a")
        task.await()
        assertEquals(listOf("sending", "reference:gen-late", "unknown"), receipt.events)
    }

    /** #17: the reader's per-request bound, reserved by the receipt, reaches the provider as its price limit. */
    @Test fun theReservedCeilingReachesTheProvider() {
        signIn()
        var bound: Long? = -1
        next = { request -> bound = request.maxCost; fake.run(request) }
        runBlocking { readers.run("reader-a", request(), Recording(ceiling = 20_000)) }
        assertEquals(20_000L, bound)
        next = { request -> bound = request.maxCost; fake.run(request) }
        runBlocking { readers.run("reader-a", request(), Recording()) }
        assertEquals(null, bound)
    }

    @Test fun aBusyReaderWritesNoSecondReceipt() = runBlocking {
        signIn()
        fake.stallNextRun()
        val first = Recording()
        val task = async(Dispatchers.Default) { runCatching { readers.run("reader-a", request(), first) } }
        delay(300)
        val second = Recording()
        assertEquals("fake_busy", assertFailsWith<ReaderFailure> { readers.run("reader-a", request(), second) }.reason)
        assertTrue(second.events.isEmpty())
        readers.cancel("reader-a")
        task.await()
        assertEquals(listOf("sending", "unknown"), first.events)
    }
}
