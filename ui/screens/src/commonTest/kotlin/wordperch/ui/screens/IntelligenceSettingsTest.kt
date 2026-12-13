package wordperch.ui.screens

import kotlin.test.*
import wordperch.study.*
import wordperch.study.providers.AccountState.*
import wordperch.ui.screens.settings.accountSummary
import wordperch.ui.screens.settings.defaultSummary

class IntelligenceSettingsTest {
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
