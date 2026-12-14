package wordperch.ui.screens

import kotlinx.coroutines.test.runTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue
import wordperch.client.ApiException
import wordperch.client.AiConnection
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.settings.accountMessage
import wordperch.ui.screens.settings.aiProblem
import wordperch.ui.screens.settings.keyHelp
import wordperch.ui.screens.settings.limitMessage

/**
 * A reader's own OpenRouter key (#207): what OpenRouter's check of a pasted key says, and what a feature says when the
 * account chosen for it can't answer. Each tells the reader what to do, never "Something went wrong".
 */
class ReaderKeyTest {
    /** These words are read outside composition, from the strings loaded for the language shown (#139). */
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    @Test fun aKeyOpenRouterRefusesSaysWhyAndWhatToDo() {
        assertTrue(aiProblem("openrouter_credit")!!.contains("credit limit"))
        assertTrue(aiProblem("openrouter_account")!!.contains("management or organization key"))
        assertTrue(aiProblem("openrouter_sign_in_failed")!!.startsWith("OpenRouter didn’t accept this key"))
        assertTrue(aiProblem("openrouter_sign_in_code_format")!!.contains("sk-or-"))
        assertTrue(aiProblem("openrouter_unavailable")!!.startsWith("Couldn’t reach OpenRouter"))
    }

    @Test fun theKeyStepAsksForAKeyWithACreditLimit() {
        val router = AiConnection("openrouter", "OpenRouter", "openrouter.ai", "signed_out", "api_key")
        assertTrue(keyHelp(router).contains("credit limit"))
        assertTrue(keyHelp(router).contains("OpenRouter checks it"))
        // The free trade-off is said once, as the key is added.
        assertTrue(keyHelp(router).contains("Free models only is on: free models may keep and use what you send"))
        // On the key's own page the trade-off shows under Free models instead, so it's said once.
        assertTrue("Free models" !in keyHelp(router, adding = false))
    }

    @Test fun aFeatureWhoseAccountCantAnswerSaysWhereToFixIt() {
        for (code in listOf("intelligence_account_required", "openrouter_signed_out", "openrouter_credit", "openrouter_account",
            "openrouter_quota", "openrouter_unavailable", "openrouter_free_busy", "openrouter_free_consent_required")) {
            val words = accountMessage(code)!!
            assertTrue("Nothing was sent" in words, code)
            assertEquals(words, limitMessage(code), code)
            assertEquals(words, failure(ApiException(409, code)).message, code)
        }
        assertTrue(accountMessage("openrouter_failed")!!.contains("Usage"))
        assertEquals("Free models are busy right now. Try again shortly. Nothing was sent.", accountMessage("openrouter_free_busy"))
        assertNull(accountMessage("something_else"))
        assertTrue(accountMessage("openrouter_free_consent_required")!!.contains("turn off Free models only"))
        // Consent now lives under Intelligence, where the key is.
        assertTrue(limitMessage("remote_provider_consent_required")!!.contains("under Intelligence"))
    }

    @Test fun freeModelsTermsSayWhatIsKeptAndTheTvHandsThemToThePhone() {
        val terms = wordperch.ui.screens.settings.FREE_TERMS
        assertTrue("may keep and use the text you send, including book passages" in terms)
        assertTrue("zero-retention models, billed to your own key" in terms)
        assertTrue("billed to your own OpenRouter key" in wordperch.ui.screens.settings.ZERO_RETENTION)
        assertEquals("https://home.example/reader/?terms=openrouter", wordperch.ui.screens.settings.freeTermsLink("https://home.example/"))
    }
}
