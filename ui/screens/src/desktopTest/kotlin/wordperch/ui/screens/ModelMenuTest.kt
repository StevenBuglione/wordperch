package wordperch.ui.screens

import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.test.withKeysDown
import androidx.compose.ui.test.runComposeUiTest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiPart
import wordperch.ui.tokens.Device
import wordperch.ui.kit.WpTheme
import wordperch.ui.screens.ai.AiResponder
import wordperch.ui.screens.ai.COMPOSER_TAG
import wordperch.ui.screens.ai.ChatConversation
import wordperch.ui.screens.ai.ChatStart
import wordperch.ui.screens.ai.MODEL_MENU_TAG
import wordperch.ui.screens.ai.MODEL_SEARCH_TAG
import wordperch.ui.screens.ai.MemoryAiChats
import wordperch.ui.screens.ai.MenuLine
import wordperch.ui.screens.ai.menuLines
import wordperch.ui.screens.ai.tokens
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlinx.coroutines.test.runTest
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * The chat's model menu (#241): favourites and recent models first, each account's models in sections that open out,
 * a search across every account, a star that holds, and the chip, Ctrl+Shift+M and "@" that open it.
 */
@OptIn(ExperimentalTestApi::class)
class ModelMenuTest {
    // The strings loaded as the app loads them, so composition never waits on a resource file under the test clock.
    @BeforeTest fun english() = runTest { Words.load(UiLocale("en")) }

    private fun free(n: Int) = AiModel("free/model-$n:free", "Free model $n", description = "Synthetic free model $n.", context = 32_768,
        free = true, section = "free")

    private val models = AiModels(
        listOf(
            AiModelAccount("claude", "anthropic", "Claude", "CL", "your plan", "Uses your plan’s limits", "Sent to Anthropic",
                models = listOf(AiModel("opus", "Opus 5.5", context = 200_000, reasoning = true))),
            AiModelAccount("openrouter", "openrouter", "OpenRouter", "OR", "your key", "Paid models use your key's credits",
                "Paid models keep nothing", models = (1..8).map(::free) + listOf(
                    AiModel("orchard/orchard-pro", "Orchard Pro", description = "Long, detailed answers.", context = 1_000_000,
                        tools = true, vision = true, price = "$3.00 in · $15.00 out per M", section = "paid"),
                    AiModel("summit/summit-4", "Summit 4", "Not reachable now", section = "paid"))),
        ),
        defaults = mapOf("ask" to AiModelChoice("claude", "opus")),
        favorites = listOf(AiModelChoice("openrouter", "free/model-2:free")),
        recent = listOf(AiModelChoice("openrouter", "free/model-2:free"), AiModelChoice("openrouter", "orchard/orchard-pro")),
    )

    @Test fun starredThenRecentThenEachAccountInSections() {
        val lines = menuLines(models, AiModelChoice("openrouter", "free/model-8:free"), "", emptySet())
        val keys = lines.map { it.key }
        assertEquals(listOf("h:favorites", "f:openrouter/free/model-2:free", "h:recent", "r:openrouter/orchard/orchard-pro"), keys.take(4),
            "a starred model isn't listed again as recent")
        val free = lines.filterIsInstance<MenuLine.Model>().filter { it.key.startsWith("m:openrouter/free") }.map { it.model.label }
        assertEquals((1..6).map { "Free model $it" } + "Free model 8", free, "six, and the model in use")
        assertTrue(lines.any { it is MenuLine.More && it.count == 8 })
        assertTrue(lines.any { it is MenuLine.Section && it.paid && it.note == null })
        // Opened out, every free model shows.
        val open = menuLines(models, null, "", setOf("openrouter/free"))
        assertEquals(8, open.count { it.key.startsWith("m:openrouter/free") })
    }

    @Test fun aSearchListsEveryMatchByAccount() {
        val found = menuLines(models, null, "orchard long", emptySet())
        assertEquals(listOf("account:openrouter", "q:openrouter/orchard/orchard-pro"), found.map { it.key })
        assertEquals(listOf("empty"), menuLines(models, null, "nothing like this", emptySet()).map { it.key })
        assertEquals(listOf("131K", "1M", "1.5M", "512"), listOf(131_072, 1_000_000, 1_500_000, 512).map(::tokens))
    }

    @Test fun theMenuPicksSearchesStarsAndOpensFromTheKeyboard() = runComposeUiTest {
        val chats = MemoryAiChats(models, AiResponder { _, _, _, _ -> listOf(AiPart.Text("An answer.")) })
        val model = AppModel(TestPlatform(device = Device.WEB), CoroutineScope(Dispatchers.Unconfined))
        setContent {
            WpTheme(Device.WEB) { ChatConversation(model, chats, null, ChatStart("ask", "75", "The River Gate", null), header = false) }
        }
        // The chip opens it, starred and recent models first; a star holds in the reader's favourites.
        onNodeWithContentDescription("Model: Claude · Opus 5.5. Change").performClick()
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertIsDisplayed()
        onNodeWithText("Favorites", ignoreCase = true).assertExists()
        onNodeWithContentDescription("Add Opus 5.5 to favorites").performClick()
        waitForIdle()
        assertEquals(listOf(AiModelChoice("openrouter", "free/model-2:free"), AiModelChoice("claude", "opus")), chats.models.value.favorites)
        // Starred, it shows under Favorites as well as under Claude.
        onAllNodesWithContentDescription("Remove Opus 5.5 from favorites").assertCountEquals(2)

        // A search narrows it to one model and Return picks that one.
        val search = onNode(hasSetTextAction() and hasAnyAncestor(hasTestTag(MODEL_SEARCH_TAG)))
        search.performTextInput("orchard")
        waitForIdle()
        onNodeWithText("Free model 1").assertDoesNotExist()
        onNodeWithText("1M context · $3.00 in · $15.00 out per M").assertExists()
        search.performImeAction()
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertDoesNotExist()
        onNodeWithContentDescription("Model: OpenRouter · Orchard Pro. Change").assertExists()

        // The pick holds for the chat once it starts, and leads the reader's recent models.
        onNodeWithTag(COMPOSER_TAG).performTextInput("Who keeps the key?")
        onNodeWithContentDescription("Send").performClick()
        waitForIdle()
        assertEquals(AiModelChoice("openrouter", "orchard/orchard-pro"), chats.threads.value.single().choice)
        assertEquals(AiModelChoice("openrouter", "orchard/orchard-pro"), chats.models.value.recent.first())
        assertEquals(AiModelChoice("openrouter", "orchard/orchard-pro"), chats.models.value.defaults["ask"])

        // A model that can't be picked now says why and stays unpicked.
        onNodeWithContentDescription("Model: OpenRouter · Orchard Pro. Change").performClick()
        waitForIdle()
        onNodeWithText("Not reachable now").assertExists()
        onNodeWithText("Summit 4").performClick()
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertExists()
    }

    @Test fun ctrlShiftMAndAtOpenTheMenu() = runComposeUiTest {
        val chats = MemoryAiChats(models, AiResponder { _, _, _, _ -> emptyList() })
        val model = AppModel(TestPlatform(device = Device.WEB), CoroutineScope(Dispatchers.Unconfined))
        setContent {
            WpTheme(Device.WEB) { ChatConversation(model, chats, null, ChatStart("ask", "75", "The River Gate", null), header = false) }
        }
        val field = onNodeWithTag(COMPOSER_TAG)
        field.performClick()
        // Ctrl+Shift+M from the composer; Ctrl+M alone types nothing and opens nothing.
        field.performKeyInput { withKeysDown(listOf(Key.CtrlLeft)) { pressKey(Key.M) } }
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertDoesNotExist()
        field.performKeyInput { withKeysDown(listOf(Key.CtrlLeft, Key.ShiftLeft)) { pressKey(Key.M) } }
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertIsDisplayed()
        onNode(hasSetTextAction() and hasAnyAncestor(hasTestTag(MODEL_SEARCH_TAG))).performKeyInput { pressKey(Key.Escape) }
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertDoesNotExist()
        // "@" in an empty composer.
        field.performClick()
        field.performTextInput("@")
        waitForIdle()
        onNodeWithTag(MODEL_MENU_TAG).assertIsDisplayed()
    }
}
