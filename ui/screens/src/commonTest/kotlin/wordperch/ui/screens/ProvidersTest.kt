package wordperch.ui.screens

import wordperch.client.AiConnection
import wordperch.ui.screens.ai.ProviderFamily
import wordperch.ui.screens.ai.byFamily
import wordperch.ui.screens.ai.FREE_COST
import wordperch.ui.screens.ai.PAID_ROUTER_COST
import wordperch.ui.screens.ai.chatLines
import wordperch.ui.screens.ai.pickerAction
import wordperch.ui.screens.ai.sendRefusal
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class ProvidersTest {
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private fun conn(provider: String, state: String = "signed_out", method: String = "device_code", harness: String? = null) =
        AiConnection(provider, provider, "$provider.example", state, method, harness = harness)

    @Test fun thePickerOffersOnlyClaudeChatGptAndOpenRouterInThatOrder() {
        val families = listOf(conn("openrouter"), conn("local-ollama"), conn("codex"), conn("claude"), conn("openai"), conn("something-else"))
            .byFamily()
        assertEquals(listOf(ProviderFamily.CLAUDE, ProviderFamily.CHATGPT, ProviderFamily.OPENROUTER), families.map { it.first })
        assertEquals(listOf("codex", "openai"), families[1].second.map { it.provider })
        assertTrue(families.flatMap { it.second }.none { it.provider == "local-ollama" || it.provider == "something-else" })
    }

    @Test fun eachRowSaysWhatItNeeds() {
        assertEquals("Sign in", conn("claude").pickerAction())
        assertEquals("Add key", conn("openrouter", method = "api_key").pickerAction())
        assertEquals("Replace key", conn("openrouter", "needs_sign_in", "api_key").pickerAction())
        assertEquals("Sign in again", conn("claude", "needs_sign_in", "paste_code").pickerAction())
        assertNull(conn("chatgpt", "connected").pickerAction())
        assertNull(conn("codex", "not_for_you").pickerAction())
    }

    @Test fun openRouterSaysWhatItCostsByFreeModelsOnly() {
        val router = conn("openrouter", method = "api_key", harness = "opencode").copy(cost = "Paid from your own OpenRouter credits.")
        assertEquals(FREE_COST, router.chatLines(freeOnly = true).first)
        assertEquals(PAID_ROUTER_COST, router.chatLines(freeOnly = false).first)
    }

    @Test fun chatGptSaysWhatAQuestionSendsNotWhatTalkSends() {
        val chatgpt = conn("chatgpt").copy(dataHandling = "Sends what you say to OpenAI while you talk.")
        assertEquals("Sends the passage you choose and your question to OpenAI.", chatgpt.chatLines(true).second)
        val claude = conn("claude").copy(cost = "Uses your Claude plan's allowance.", dataHandling = "Sends the passage to Anthropic.")
        assertEquals("Uses your Claude plan's allowance." to "Sends the passage to Anthropic.", claude.chatLines(true))
    }

    @Test fun aRefusedQuestionSaysWhyAndThatNothingWasSent() {
        assertEquals("Connect an AI account to ask. Nothing was sent.", sendRefusal("ai_model_required"))
        assertEquals("This chat is still answering. Ask again when it’s done.", sendRefusal("ai_thread_busy"))
        assertTrue(sendRefusal("something_new").endsWith("Nothing was sent."))
    }

}
