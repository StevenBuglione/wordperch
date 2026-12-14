package wordperch.server

import java.time.Duration
import java.util.UUID
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Rule
import org.junit.rules.TemporaryFolder
import wordperch.plugin.api.AccountStatus
import wordperch.server.library.ReaderFailure
import wordperch.server.providers.AccountRoutes
import wordperch.server.providers.Intelligence
import wordperch.server.providers.OpenRouterProvider
import wordperch.server.providers.Reconciliation
import wordperch.server.providers.SpendConsents
import wordperch.server.providers.VaultKeys
import wordperch.server.vault.CredentialVault
import wordperch.study.*
import kotlin.test.*

/**
 * Comparing an answer with one from the reader's own account (#67), against a stand-in OpenRouter only. The second
 * request names its account and cost before it is sent, and goes only with the token the reader's confirmation
 * returns; the first answer is reused, never asked again; one comparison per request; spend bounds count both answers;
 * both receipts appear in activity, linked.
 */
class PaidComparisonTest {
    @get:Rule val directory = TemporaryFolder()

    private class Bench(val f: IntelligenceFixture, model: String) : AutoCloseable {
        val router = StandInRouter()
        val vault = CredentialVault(f.store, { f.library.vaultKey })
        val provider = OpenRouterProvider(VaultKeys(vault), StandInRouter.ROUTE, router.base, Reconciliation(4, Duration.ofMillis(20)))
        val route = AccountRoutes.openRouter(provider, model)
        val both get() = f.models + f.alternate

        init { f.library.accounts = AccountRoutes(listOf(route)) }

        suspend fun connect() {
            val signIn = provider.beginSignIn("one")
            assertEquals(AccountStatus.CONNECTED, signIn.submit(signIn.prepare(router.good)))
        }

        /** The reader's consent to their key, with a per-request and a daily bound in millionths of a dollar. */
        fun allow(perTask: Long = 20_000, daily: Long = 200_000) = f.store.transaction { db ->
            SpendConsents.accept(db, "one", "openrouter", ConsentChange(perTask, daily), 1_700_000_000)
        }

        suspend fun prepare(input: StudyRequest) = f.library.prepareStudy(f.reader, false, "book", input, both)
        suspend fun finish(plan: PreparedStudy, token: String? = null) =
            f.library.runStudy(f.reader, false, "book", StudyRun(plan.operationId, plan.preparationId, token), both).complete()

        /** A first answer from this server's model, then the comparison request for the reader's account. */
        suspend fun answered(request: StudyRequest = explain()): Triple<PreparedStudy, StudyPage, StudyRequest> {
            val first = prepare(request)
            assertTrue(first.comparisonAllowed)
            val page = finish(first)
            assertTrue(page.blocks.any { it.ai })
            return Triple(first, page, request.copy(operationId = id(), choice = CHOICE, compareTo = first.operationId))
        }

        suspend fun option() = f.library.intelligence(f.reader, false, both).models.single { it.id == CHOICE }

        suspend fun paidReceipts() = f.library.modelUsage(f.reader).filter { it.provider == "openrouter" }

        override fun close() = router.close()
    }

    private fun scenario(model: String = StandInRouter.MODEL, test: suspend Bench.() -> Unit) = runBlocking {
        IntelligenceFixture(directory.root.toPath(), comparisons = true).use { f ->
            f.allow(true, f.alternate)
            Bench(f, model).use { bench ->
                bench.connect()
                withTimeout(20_000) { bench.test() }
            }
        }
    }

    @Test fun aPaidComparisonIsNamedAndPricedFirstAndSentOnlyOnceConfirmed() = scenario {
        allow()
        val (first, original, input) = answered()
        val second = prepare(input.copy(operationId = id()))

        // Before anything is sent: the reader's account, its model, who pays and what it may cost.
        assertEquals("OpenRouter" to "openrouter", second.recipient to second.destination)
        assertEquals("personal-credits" to StandInRouter.MODEL, second.billing to second.model)
        assertEquals(StudyCost("USD", estimate = null, ceiling = 20_000), second.cost)
        assertTrue(second.paid)
        assertNotNull(second.confirmation)
        assertTrue(second.approvedComparison(input.copy(operationId = second.operationId), first, original, option()))
        assertTrue(router.sent.isEmpty())

        // Without the token, or with another one, nothing is sent and nothing is billed.
        assertEquals("intelligence_confirmation_required", assertFailsWith<ReaderFailure> { finish(second) }.reason)
        val wrong = prepare(input.copy(operationId = id()))
        assertFailsWith<ReaderFailure> { finish(wrong, second.confirmation) }
        assertTrue(router.sent.isEmpty())
        assertTrue(paidReceipts().isEmpty())

        // Confirmed: one request to the reader's route, the first answer reused, not asked again.
        val confirmed = prepare(input.copy(operationId = id()))
        val answer = finish(confirmed, confirmed.confirmation)
        assertTrue(answer.blocks.any { it.ai })
        assertEquals(original.sources, answer.sources)
        assertEquals(1, router.sent.size)
        assertEquals(1, f.calls.size, "the first answer was reused")
        assertFalse(router.sent.single().toString().contains(original.blocks.first { it.ai }.text), "answers never cross")

        // Both receipts are in activity, the comparison's linked to the first.
        val receipts = f.library.modelUsage(f.reader)
        val paid = receipts.single { it.provider == "openrouter" }
        assertEquals(confirmed.operationId to first.operationId, paid.id to paid.compares)
        assertEquals("completed" to 24L, paid.state to paid.cost)
        assertEquals(null, receipts.single { it.id == first.operationId }.compares)

        // The same comparison again is reused, with nothing to pay or confirm.
        val (_, _, same) = answered()
        val reused = prepare(same)
        assertTrue(reused.cost == null && reused.confirmation == null)
        assertTrue(finish(reused).cached)
        // A new one is priced from the reader's own history: their average cost for this task on this route.
        val (_, _, deeper) = answered(explain().copy(depth = "deep"))
        assertEquals(StudyCost("USD", estimate = 24, ceiling = 20_000), prepare(deeper).cost)
        assertEquals(1, router.sent.size)
    }

    @Test fun noPathSendsAPaidComparisonWithoutItsToken() = scenario {
        allow()
        val (first, original, input) = answered()
        val second = prepare(input)
        val run = StudyRun(second.operationId, second.preparationId)
        // The single-step route, the TV, a restore and a run without the token: none of them reach the account.
        assertFailsWith<ReaderFailure> { f.library.study(f.reader, false, "book", input, both).complete() }
        assertFailsWith<ReaderFailure> { f.library.prepareStudy(f.tv, true, "book", input.copy(operationId = id()), both) }
        assertFailsWith<ReaderFailure> { f.library.runStudy(f.tv, true, "book", run.copy(confirmation = second.confirmation), both).complete() }
        assertFailsWith<ReaderFailure> { f.library.restoreStudy(f.reader, false, "book", run, both) }
        assertFailsWith<ReaderFailure> { f.library.runStudy(f.reader, false, "book", run, both).complete() }
        // Another reader can't use the token either.
        assertFailsWith<ReaderFailure> { f.library.runStudy(f.other, false, "book", run.copy(confirmation = second.confirmation), both).complete() }
        assertTrue(router.sent.isEmpty())
        assertTrue(paidReceipts().isEmpty())
        // The reader can still compare once, with its own token.
        val confirmed = prepare(input.copy(operationId = id()))
        assertTrue(finish(confirmed, confirmed.confirmation).blocks.any { it.ai })
        assertEquals(1, router.sent.size)
        assertEquals(original.sources, f.library.restoreStudy(f.reader, false, "book",
            StudyRun(confirmed.operationId, confirmed.preparationId), both).sources)
        assertEquals(1, router.sent.size, "a restore sends nothing")
        assertEquals(first.operationId, paidReceipts().single().compares)
    }

    @Test fun oneComparisonPerRequest() = scenario {
        allow()
        val (first, _, input) = answered()
        val confirmed = prepare(input)
        finish(confirmed, confirmed.confirmation)
        // A second comparison of the same answer, even on this server's free model, is refused before it is prepared.
        val local = input.copy(operationId = id(), choice = f.alternate.choiceId)
        assertEquals("intelligence_comparison_used", assertFailsWith<ReaderFailure> { prepare(local) }.reason)
        // The same comparison again is reused: it sends nothing, so it isn't a second one.
        val replay = prepare(input.copy(operationId = id()))
        assertNull(replay.confirmation)
        assertTrue(finish(replay).cached)
        assertEquals(1, router.sent.size)
        assertEquals(1, f.calls.size)
        assertEquals(listOf(first.operationId), paidReceipts().map { it.compares })
    }

    @Test fun aComparisonCancelledBeforeSendingFreesTheRequest() = scenario {
        allow()
        val (_, _, input) = answered()
        val declined = prepare(input)
        // The reader dismissed the cost: the client cancels, and nothing was sent.
        f.library.studyOperation(f.reader, false, declined.operationId, true)
        val local = prepare(input.copy(operationId = id(), choice = f.alternate.choiceId))
        assertNull(local.confirmation, "this server's model needs no confirmation")
        assertTrue(finish(local).blocks.any { it.ai })
        assertTrue(router.sent.isEmpty())
        assertEquals(2, f.calls.size)
    }

    @Test fun aFreeRouteIsNamedButNeedsNoConfirmation() = scenario(model = StandInRouter.MODEL + ":free") {
        allow()
        val (first, original, input) = answered()
        val second = prepare(input)
        assertEquals("OpenRouter", second.recipient)
        assertEquals(StudyCost(free = true), second.cost)
        assertFalse(second.paid)
        assertNull(second.confirmation)
        assertTrue(second.approvedComparison(input, first, original, option()))
        assertTrue(finish(second).blocks.any { it.ai })
        assertEquals(1, router.sent.size)
    }

    @Test fun spendBoundsCountBothAnswersAndABlockedComparisonSaysWhy() = scenario {
        // Today's spend leaves less than one request's bound: refused when prepared, before anything is sent.
        allow(perTask = 20_000, daily = 20_000)
        f.store.transaction { db ->
            Intelligence.record(db, "one", "book", "ask", StandInRouter.MODEL, f.now(), id(),
                destination = "openrouter", provider = "openrouter", charge = "unknown")
        }
        val (_, _, input) = answered()
        assertEquals("intelligence_limit_spend", assertFailsWith<ReaderFailure> { prepare(input) }.reason)
        assertTrue(router.sent.isEmpty())

        // A comparison is held, with the first answer, to the reader's per-request bound.
        f.store.transaction { db -> db.createStatement().use { it.execute("DELETE FROM ai_operation") } }
        val firstId = id()
        f.store.transaction { db ->
            Intelligence.record(db, "one", "book", "explain", StandInRouter.MODEL, f.now(), firstId,
                destination = "openrouter", provider = "openrouter", charge = "unknown")
            db.prepareStatement("UPDATE ai_operation SET charge='confirmed',cost=?,currency='USD' WHERE id=?").use {
                it.setLong(1, 15_000); it.setString(2, firstId); it.executeUpdate()
            }
            assertEquals(5_000, SpendConsents.reserve(db, "one", "openrouter", 0, compares = firstId))
            db.prepareStatement("UPDATE ai_operation SET cost=20000 WHERE id=?").use { it.setString(1, firstId); it.executeUpdate() }
            assertEquals("intelligence_comparison_limit",
                assertFailsWith<ReaderFailure> { SpendConsents.reserve(db, "one", "openrouter", 0, compares = firstId) }.reason)
        }
        assertTrue(router.sent.isEmpty())
    }

    @Test fun nothingIsSentWithoutConsentAndAPrivateBookIsNeverCompared() = scenario {
        val (_, _, input) = answered()
        assertEquals("remote_provider_consent_required", assertFailsWith<ReaderFailure> { prepare(input) }.reason)
        allow()
        f.library.bookPrivacy(f.reader, "book", BookPrivacy(0, true))
        assertFailsWith<ReaderFailure> { prepare(input.copy(operationId = id())) }
        assertTrue(router.sent.isEmpty())
    }

    private companion object {
        const val CHOICE = "account:openrouter"
        fun id() = UUID.randomUUID().toString()
        fun explain() = StudyRequest("explain", noteId = "none", operationId = id())
        fun IntelligenceFixture.now() = java.time.Instant.now().epochSecond
    }
}
