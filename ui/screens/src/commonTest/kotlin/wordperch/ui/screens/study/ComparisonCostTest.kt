package wordperch.ui.screens.study

import wordperch.study.ModelReceipt
import wordperch.study.PreparedStudy
import wordperch.study.StudyCost
import wordperch.ui.screens.settings.comparisonLink
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** #67: a comparison names its account and what the reader pays before anything is sent, in their terms. */
class ComparisonCostTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private val paid = PreparedStudy("op", "ticket", 0, "explain", "OpenRouter", "Muse", "openrouter", "personal-credits",
        modelId = "account:openrouter", cost = StudyCost("USD", estimate = 2_000, ceiling = 20_000), confirmation = "token")

    @Test fun theButtonSaysWhatTheReaderPays() {
        assertEquals("Compare for ~$0.0020", comparisonConfirm(paid))
        assertEquals("Compare for up to $0.02", comparisonConfirm(paid.copy(cost = StudyCost("USD", ceiling = 20_000))))
        assertEquals("Compare for under $0.0001", comparisonConfirm(paid.copy(cost = StudyCost("USD", estimate = 24, ceiling = 20_000))))
        assertEquals("Uses your Claude plan", comparisonConfirm(paid.copy(recipient = "Claude", billing = "claude-plan", cost = null)))
        assertEquals("Compare on your OpenAI account", comparisonConfirm(paid.copy(recipient = "OpenAI", cost = StudyCost())))
    }

    @Test fun theDetailNamesWhoGetsThePassagesAndWhoPays() {
        val detail = comparisonDetail(paid)
        assertTrue("OpenRouter on your account" in detail && "never more than $0.02 with your first answer" in detail, detail)
        assertTrue("isn’t asked again" in detail)
        assertTrue("Claude plan’s limits" in comparisonDetail(paid.copy(recipient = "Claude", billing = "claude-plan", cost = null)))
    }

    @Test fun aRunAnswerNamesItsAccount() {
        assertEquals("OpenRouter · Your credits", accountUsage(paid))
        assertEquals("OpenRouter · Free model", accountUsage(paid.copy(cost = StudyCost(free = true), confirmation = null)))
        assertEquals("Claude · Your plan", accountUsage(paid.copy(recipient = "Claude", billing = "claude-plan")))
    }

    @Test fun aBlockedComparisonSaysWhyAndKeepsTheFirstAnswer() {
        for (code in listOf("intelligence_confirmation_required", "intelligence_comparison_used", "intelligence_comparison_limit",
            "intelligence_limit_spend", "remote_provider_consent_required", null)) {
            assertTrue(comparisonFailure(code).endsWith("Your original is still here."), "$code")
        }
        assertTrue("per-request spending limit" in comparisonFailure("intelligence_comparison_limit"))
        assertTrue("already compared" in comparisonFailure("intelligence_comparison_used"))
    }

    @Test fun bothReceiptsPointAtEachOther() {
        val first = ModelReceipt("a", "explain", "Gemma 3", "local", "completed", 1)
        val second = ModelReceipt("b", "explain", "Muse", "openrouter", "completed", 2, provider = "openrouter", compares = "a")
        val all = listOf(second, first)
        assertEquals("Compared with the Gemma 3 answer", comparisonLink(second, all))
        assertEquals("Compared with Muse", comparisonLink(first, all))
        assertEquals("Compared with an earlier answer", comparisonLink(second, listOf(second)))
        assertNull(comparisonLink(first, listOf(first)))
    }
}
