package wordperch.ui.screens

import kotlin.test.*
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.test.runTest
import wordperch.study.*
import wordperch.study.providers.*
import wordperch.study.providers.AccountState.*
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.settings.*

class IntelligenceSettingsTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private class ExitAccounts(
        override val sampleOnly: Boolean = false,
        override val supported: Set<Provider> = Provider.entries.toSet(),
        val read: suspend (Provider, Int) -> AccountResult,
    ) : PersonalAccounts {
        val calls = mutableListOf<Pair<Provider, Int>>()
        override suspend fun perform(provider: Provider, action: AccountAction, slot: Int): AccountResult {
            assertEquals(AccountAction.STATUS, action)
            calls += provider to slot
            return read(provider, slot)
        }
    }

    @Test fun exitReadsEachSupportedSlotAndKeepsRemindersAfterLocalRemoval() = runTest {
        val accounts = ExitAccounts { provider, slot ->
            when {
                provider == Provider.OPENROUTER -> AccountResult(SIGNED_OUT, Notice.LOCAL_ONLY)
                slot == 1 -> AccountResult(PLAN, preferredModel = "Private")
                slot == 2 -> AccountResult(EXPIRED, Notice.CHECK_CHATGPT)
                else -> AccountResult(SIGNED_OUT)
            }
        }
        val items = accounts.reviewBeforeLeaving()
        assertEquals(listOf(Provider.CHATGPT to 0, Provider.CHATGPT to 1, Provider.CHATGPT to 2,
            Provider.OPENROUTER to 0), accounts.calls)
        assertEquals(listOf("ChatGPT · Account 2", "ChatGPT · Account 3", "OpenRouter"), items.map { it.title })
        assertEquals(listOf("Plan connected", "Finish sign-out", "Review keys"), items.map { it.summary.label })
        assertFalse("Private" in items.toString())
    }

    @Test fun exitSkipsSamplesUnavailableProvidersAndEmptySlots() = runTest {
        val sample = ExitAccounts(sampleOnly = true) { _, _ -> error("Unexpected status read") }
        assertTrue(sample.reviewBeforeLeaving().isEmpty())
        assertTrue(sample.calls.isEmpty())
        val accounts = ExitAccounts(supported = setOf(Provider.OPENROUTER)) { _, _ -> AccountResult(SIGNED_OUT) }
        assertTrue(accounts.reviewBeforeLeaving().isEmpty())
        assertEquals(listOf(Provider.OPENROUTER to 0), accounts.calls)
    }

    @Test fun timeoutBoundsTheWholeReviewAndRetainsKnownAndUncheckedAccounts() = runTest {
        val accounts = ExitAccounts { _, slot ->
            when (slot) {
                0 -> AccountResult(SIGNED_OUT, Notice.CHECK_CHATGPT)
                1 -> error("private error")
                else -> awaitCancellation()
            }
        }
        val rows = accounts.reviewBeforeLeaving()
        assertEquals(3, accounts.calls.size)
        assertEquals(4, rows.size)
        assertEquals("Review access", rows.first().summary.label)
        assertTrue(rows.drop(1).all { it.summary.needsReview && !it.summary.connected })
        assertFalse("private error" in rows.toString())
        assertEquals(Provider.OPENROUTER, rows.last().provider)
    }

    @Test fun exitNeverReportsBusyOrUnavailableStorageAsSignedOutAndPropagatesCancellation() = runTest {
        for (notice in listOf(Notice.BUSY, Notice.UNAVAILABLE, Notice.FAILED)) {
            val accounts = ExitAccounts { _, _ -> AccountResult(SIGNED_OUT, notice) }
            assertEquals(4, accounts.reviewBeforeLeaving().count { it.summary.needsReview })
        }
        val cancelled = ExitAccounts { _, _ -> throw CancellationException() }
        assertFailsWith<CancellationException> { cancelled.reviewBeforeLeaving() }
        assertEquals(1, cancelled.calls.size)
    }

    @Test fun onlyUnconfirmedPlanRequestsRaiseThePlanWarning() {
        val receipt = ModelReceipt("id", "explain", "Fixture", "openai", "unknown", 0)
        assertTrue(receipt.needsPlanReview)
        assertEquals("1970-01-01 00:00 UTC", receipt.planTime())
        assertEquals("2024-02-29 23:59 UTC", receipt.copy(time = 1709251199L).planTime())
        assertEquals("Outcome unknown", receipt.outcome())
        assertFalse(receipt.copy(state = "completed").needsPlanReview)
        assertFalse(receipt.copy(state = "started").needsPlanReview)
        for (destination in listOf("notes-sample", "companion-practice", "local", "future")) {
            assertFalse(receipt.copy(destination = destination).needsPlanReview)
        }
        assertEquals("Practice", receipt.copy(destination = "notes-sample").processingLabel())
        assertEquals("Service unverified", receipt.copy(destination = "future").processingLabel())
        assertEquals("Incomplete", receipt.copy(state = "future").outcome())
    }

    @Test fun removingAKeyAndLosingAnExchangeBothRequireReviewInsteadOfOfferingSignIn() = runTest {
        val actions = mutableListOf<AccountAction>()
        for (notice in listOf(Notice.CHECK_KEYS, Notice.LOCAL_ONLY)) {
            val accounts = object : PersonalAccounts {
                override val supported = setOf(Provider.OPENROUTER)
                override suspend fun perform(provider: Provider, action: AccountAction, slot: Int): AccountResult {
                    actions += action
                    return AccountResult(SIGNED_OUT, if (action == AccountAction.ACKNOWLEDGE) Notice.NONE else notice)
                }
            }
            assertEquals(AccountSummary("Review keys", needsReview = true), accounts.overview(Provider.OPENROUTER))
            assertEquals(AccountResult(SIGNED_OUT), accounts.acknowledgeRevocationWarning(Provider.OPENROUTER, 0))
        }
        assertEquals(List(2) { listOf(AccountAction.STATUS, AccountAction.ACKNOWLEDGE) }.flatten(), actions)
    }

    @Test fun unresolvedLogoutInSecondarySlotTakesPriorityUntilExplicitDismissal() = runTest {
        val provider = Provider.CHATGPT
        var warning = true
        val accounts = object : PersonalAccounts {
            override val supported = setOf(provider)
            override suspend fun perform(provider: Provider, action: AccountAction, slot: Int): AccountResult {
                assertEquals(AccountAction.STATUS, action)
                return when {
                    slot == 0 -> AccountResult(PLAN)
                    slot == 2 && warning -> AccountResult(SIGNED_OUT, Notice.CHECK_CHATGPT)
                    else -> AccountResult(SIGNED_OUT)
                }
            }
            override suspend fun acknowledgeRevocationWarning(provider: Provider, slot: Int): AccountResult {
                assertEquals(2, slot)
                warning = false
                return perform(provider, AccountAction.STATUS, slot)
            }
        }
        repeat(2) { assertEquals(AccountSummary("Review access", 2, needsReview = true), accounts.overview(provider)) }
        assertEquals(AccountResult(SIGNED_OUT), accounts.acknowledgeRevocationWarning(provider, 2))
        assertEquals(AccountSummary("Plan connected", 0, true), accounts.overview(provider))
        assertEquals(AccountSummary("Finish sign-out", 2, needsReview = true), accountOverview(listOf(
            AccountResult(EXPIRED), AccountResult(PLAN), AccountResult(EXPIRED, Notice.CHECK_CHATGPT))))
    }

    @Test fun preferenceBelongsOnlyToOneUnambiguousPersonalConnection() {
        val plan = AccountResult(PLAN, preferredModel = "Birch")
        val summary = accountOverview(listOf(AccountResult(SIGNED_OUT), plan))
        assertEquals(1, summary.slot)
        assertEquals("Birch", summary.preferredModel)
        assertFalse("Birch" in summary.toString())
        for (other in listOf(AccountResult(PLAN), AccountResult(IDENTITY), AccountResult(EXPIRED),
            AccountResult(UNKNOWN), AccountResult(SIGNED_OUT, Notice.CHECK_CHATGPT))) {
            assertNull(accountOverview(listOf(plan, other)).preferredModel)
        }
        assertNull(accountOverview(listOf(plan.copy(notice = Notice.CHECK_CHATGPT))).preferredModel)
    }

    private val first = ModelOption("local:a", "First", "Ollama", "local", readingTasks)
    private val second = first.copy(id = "local:b", label = "Second")
    private val ready = IntelligenceState(models = listOf(first, second), automaticModelId = second.id)

    @Test fun summaryFollowsPinnedSelectionAndDoesNotSuggestAnotherModelOnFailure() {
        assertEquals("Second", ready.defaultSummary().name)
        assertEquals("First", ready.copy(automaticModelId = null).defaultSummary().name)
        val unavailable = ready.copy(models = listOf(first, second.copy(status = "offline")))
        assertFalse(unavailable.defaultSummary().ready)
        assertEquals("Model unavailable", unavailable.defaultSummary().name)
        val forced = unavailable.copy(settings = IntelligencePreferences(defaultModel = first.id))
        assertEquals("First", forced.defaultSummary().name)
        assertFalse(forced.copy(models = listOf(first.copy(billing = "chatgpt-plan"))).defaultSummary().ready)
        assertFalse(ready.copy(settings = IntelligencePreferences(defaultModel = "source")).defaultSummary().ready)
    }

    @Test fun oneTimeAndTaskChoicesStayIndependentWhenADefaultChangesOrAFavoriteDisappears() {
        val prefs = IntelligencePreferences(favorites = listOf(first.id), rankFavorites = true)
            .selectModel("explain", first.id).selectModel(null, second.id)
        val saved = ready.copy(settings = prefs)
        assertEquals(first.id, saved.resolvedId("explain", null))
        assertEquals("source", saved.resolvedId("explain", "source"))
        assertEquals(second.id, saved.resolvedId("quiz", null))
        val gone = saved.copy(models = listOf(second.copy(label = first.label)))
        assertEquals(listOf(first.id), gone.missingFavorites())
        assertEquals(first.id, gone.resolvedId("explain", null))
        assertEquals("Unavailable", gone.nameOf(first.id))
        assertFalse(gone.taskChoices("explain").any { it.first == first.id })
        assertTrue(saved.missingFavorites().isEmpty())
        assertEquals(second.id, prefs.selectModel("explain", "inherit").selection("explain"))
        assertFalse(sourceSettings.rankFavorites)
        assertTrue(sourceSettings.favorites.isEmpty())
        for (task in readingTasks) assertEquals("source", sourceSettings.selection(task))
    }

    @Test fun guideRejectsUnknownMeasurementsAndCannotOverrideTheActiveGrant() {
        val a = ModelReview(first.id, "explain", ExplainPack.id, "a".repeat(64), 16, 17, 7, 1600, 300)
        val b = a.copy(modelId = second.id, useful = 17, warmP95Ms = 900)
        val rated = ready.copy(reviews = listOf(a, b))
        fun IntelligenceState.winner() = suggestion("explain", ModelPriority.QUALITY)?.model
        assertEquals(second, rated.winner())
        for (invalid in listOf(a.copy(pack = "unknown"), a.copy(cohort = "bad"), a.copy(answerable = 16),
            a.copy(abstained = 8), a.copy(useful = 15), a.copy(warmP95Ms = 0), a.copy(modelId = second.id),
            a.copy(useful = 17))) assertNull(rated.copy(reviews = listOf(invalid, b)).winner())
        for (invalid in listOf(second.copy(status = "offline"), second.copy(tasks = listOf("quiz")),
            second.copy(billing = "chatgpt-plan"), second.copy(id = "local:new"))) {
            val stale = rated.copy(models = listOf(first, invalid))
            assertNull(stale.winner())
            assertFalse(stale.taskChoices("explain").any { it.first == second.id })
        }
        for (malformed in listOf(rated.reviews.map { it.copy(cohort = "same") },
            rated.reviews.map { it.copy(pack = "unknown") })) assertNull(rated.copy(reviews = malformed).winner())
        assertNull(rated.copy(reviews = rated.reviews.map { it.copy(task = "ask") }).suggestion("ask", ModelPriority.FAST))
        assertEquals(second.id, rated.resolvedId("explain", null))
        assertEquals(first, rated.suggestion("explain", ModelPriority.FAST)?.model)
    }

    @Test fun secondaryWorkspaceOpensOnTheCorrectSlotWithoutClaimingPlanPermission() {
        val identity = accountSummary(listOf(SIGNED_OUT, IDENTITY, SIGNED_OUT))
        assertEquals(1, identity.slot)
        assertEquals("Identity only", identity.label)
        assertTrue(identity.connected)
        assertEquals("2 connected", accountSummary(listOf(PLAN, SIGNED_OUT, IDENTITY)).label)
        assertEquals("Key saved", accountSummary(listOf(KEY)).label)
        assertFalse(accountSummary(listOf(SIGNED_OUT)).connected)
    }

    @Test fun accountRecoveryTakesPrecedenceOverAnOtherwiseUsableWorkspace() {
        val expired = accountSummary(listOf(PLAN, SIGNED_OUT, EXPIRED))
        assertEquals(2, expired.slot)
        assertFalse(expired.connected)
        val lost = accountSummary(listOf(SIGNED_OUT, UNKNOWN, PLAN))
        assertEquals(1, lost.slot)
        assertFalse(lost.connected)
    }
}
