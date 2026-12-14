package wordperch.ui.screens

import wordperch.study.SpendBounds
import wordperch.study.UsageSpend
import wordperch.study.UsageSummary
import wordperch.study.spendText
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.settings.DAY_BOUNDS
import wordperch.ui.screens.settings.TASK_BOUNDS
import wordperch.ui.screens.settings.limitMessage
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** The reader's own spend bounds for a key they pay with (#17): what they're offered, and what a stop says. */
class SpendConsentTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun everyOfferedBoundIsValidAndReadsAsMoney() {
        for (task in TASK_BOUNDS) for (day in DAY_BOUNDS) assertTrue(SpendBounds(task, day).valid, "$task a request, $day a day")
        assertEquals(listOf("$0.01", "$0.02", "$0.05", "$0.10"), TASK_BOUNDS.map { spendText(it, "USD") })
        assertEquals("$1", spendText(DAY_BOUNDS.last(), "USD"))
        assertTrue(SpendBounds.DEFAULT.perTask in TASK_BOUNDS && SpendBounds.DEFAULT.daily in DAY_BOUNDS)
    }

    @Test fun aSpendBoundStopsWhenTheNextRequestCouldPassIt() {
        val near = UsageSpend("openrouter", "USD", spent = 170_000, perTask = 20_000, daily = 200_000)
        assertEquals(null, UsageSummary(spend = listOf(near)).stoppedBy)
        assertEquals("warning", UsageSummary(spend = listOf(near)).level)
        val full = near.copy(spent = 180_001)
        assertEquals("spend", UsageSummary(spend = listOf(full)).stoppedBy)
        assertEquals("stopped", UsageSummary(spend = listOf(full)).level)
    }

    @Test fun aStopSaysNothingWasSent() {
        for (code in listOf("intelligence_limit_spend", "remote_provider_consent_required"))
            assertTrue(limitMessage(code)!!.contains("Nothing was sent"), code)
        assertNull(limitMessage("something_else"))
    }
}
