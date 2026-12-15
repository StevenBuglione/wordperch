package wordperch.server

import wordperch.intelligence.claude.ClaudeModel
import wordperch.intelligence.claude.ClaudeProcess
import wordperch.intelligence.codex.CodexModels
import wordperch.intelligence.codex.CodexProcess
import wordperch.server.intelligence.AiModelCatalog
import wordperch.server.providers.AccountRoutes
import wordperch.study.AiModelChoice
import wordperch.study.IntelligenceState
import wordperch.study.ModelOption
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Every model a reader's Claude and ChatGPT plans offer, in the chat's model menu and on the run (#241). */
class AccountModelsTest {
    // Synthetic, in the shape Codex keeps beside its sign-in. Model names are made up.
    private val cache = """{"fetched_at":"2026-12-14T00:00:00Z","models":[
      {"slug":"model-b","display_name":"Model B","description":"Fast, go-to model.","visibility":"list","priority":2,
       "context_window":272000,"supported_reasoning_levels":[{"effort":"low"}],"input_modalities":["text","image"]},
      {"slug":"model-a","display_name":"Model A","description":"Most capable.","visibility":"list","priority":1,
       "context_window":400000,"supported_reasoning_levels":[],"input_modalities":["text"]},
      {"slug":"model-hidden","display_name":"Hidden","visibility":"hide","priority":3},
      {"slug":"bad slug","display_name":"Broken","visibility":"list","priority":4}
    ]}""".encodeToByteArray()

    @Test fun codexListsWhatItsOwnPickerShowsInItsOrder() {
        val models = CodexModels.parse(cache)
        assertEquals(listOf("model-a", "model-b"), models.map { it.slug })
        val b = models.last()
        assertEquals("Model B", b.label)
        assertEquals(272_000, b.context)
        assertTrue(b.reasoning && b.vision)
        assertEquals(emptyList(), CodexModels.parse("not json".encodeToByteArray()))
        // The picked model is what Codex runs.
        val args = CodexProcess.explainArguments("model-b")
        assertEquals("model-b", args[args.indexOf("-m") + 1])
    }

    @Test fun claudeOffersEachFamilyAndRunsThePickedOne() {
        assertEquals(listOf("haiku", "sonnet", "opus"), AccountRoutes.claudeModels.map { it.id })
        assertEquals(ClaudeModel.OPUS, ClaudeModel.of("opus"))
        assertEquals(null, ClaudeModel.of("claude-other"))
        val args = ClaudeProcess.explainArguments(ClaudeModel.OPUS)
        assertEquals("opus", args[args.indexOf("--model") + 1])
    }

    @Test fun theMenuListsEveryModelAnAccountOffers() {
        val claude = ModelOption("account:claude", "haiku", "Claude", "anthropic", listOf("explain"), billing = "allowance")
        val codex = ModelOption("account:codex", "Codex", "ChatGPT", "openai", listOf("explain"), status = "needs_sign_in", billing = "allowance")
        val menu = AiModelCatalog.of(IntelligenceState(models = listOf(claude, codex)), mapOf("explain" to AiModelChoice("account:claude", "opus")),
            listed = mapOf("account:claude" to AccountRoutes.claudeModels,
                "account:codex" to listOf(wordperch.study.AiModel("Codex", "Codex's choice"), wordperch.study.AiModel("model-a", "Model A"))))
        assertEquals(listOf("haiku", "sonnet", "opus"), menu.accounts.first().models.map { it.id })
        assertEquals(AiModelChoice("account:claude", "opus"), menu.defaults["explain"])
        // A signed-out account says so on every model it lists.
        assertTrue(menu.accounts.last().models.all { it.hint == "Sign in again in Settings" })
        assertEquals(2, menu.accounts.last().models.size)
    }
}
