package wordperch.ui.screens

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.pressKey
import androidx.compose.ui.input.key.Key
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import wordperch.study.AiModel
import wordperch.study.AiModelAccount
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiPart
import wordperch.ui.kit.WpTheme
import wordperch.ui.screens.ai.AiResponder
import wordperch.ui.screens.ai.COMPOSER_TAG
import wordperch.ui.screens.ai.CONVERSATION_TAG
import wordperch.ui.screens.ai.ChatConversation
import wordperch.ui.screens.ai.ChatStart
import wordperch.ui.screens.ai.MemoryAiChats
import wordperch.ui.tokens.Device
import kotlin.test.Test

/**
 * The chat lets go of the keyboard as Messages and ChatGPT do (#211): Send puts it away so the answer has the screen,
 * and so does any touch in the conversation, a scroll or a tap, and Escape.
 */
@OptIn(ExperimentalTestApi::class)
class ChatKeyboardTest {
    private val models = AiModels(
        listOf(AiModelAccount("claude", "anthropic", "Claude", "CL", "your plan", "Uses your plan’s limits", "Sent to Anthropic",
            models = listOf(AiModel("opus", "Opus 5.5")))),
        defaults = mapOf("ask" to AiModelChoice("claude", "opus")),
    )

    private fun chat(device: Device = Device.PHONE) = runComposeUiTest {
        val chats = MemoryAiChats(models, AiResponder { _, _, _, _ -> listOf(AiPart.Text("Mara keeps the key because Jory asked her to.")) })
        val model = AppModel(TestPlatform(device = device), CoroutineScope(Dispatchers.Unconfined))
        setContent {
            WpTheme(device) {
                ChatConversation(model, chats, null, ChatStart("ask", "75", "The River Gate", null), header = false)
            }
        }
        val field = onNodeWithTag(COMPOSER_TAG)
        // A second tap on the same spot soon after the first is a double tap, which selects a word rather than focusing.
        fun focus() { mainClock.advanceTimeBy(1_000); field.performClick(); waitForIdle(); field.assertIsFocused() }
        // Send.
        focus()
        field.performTextInput("Why does Mara keep the key?")
        onNodeWithContentDescription("Send").performClick()
        waitForIdle()
        onNodeWithText("Mara keeps the key because Jory asked her to.").assertExists()
        field.assertIsNotFocused()
        // A scroll through the conversation.
        focus()
        onNodeWithTag(CONVERSATION_TAG).performTouchInput { swipeDown() }
        waitForIdle()
        field.assertIsNotFocused()
        // A tap on the answer.
        focus()
        onNodeWithTag(CONVERSATION_TAG).performTouchInput { click(center) }
        waitForIdle()
        field.assertIsNotFocused()
        // Escape, as on any web page.
        focus()
        field.performKeyInput { pressKey(Key.Escape) }
        waitForIdle()
        field.assertIsNotFocused()
    }

    @Test fun aPhoneLetsGoOfTheKeyboardOnSendScrollAndTap() = chat(Device.PHONE)

    @Test fun aTabletDoesTheSame() = chat(Device.TABLET)

    @Test fun theWebLetsGoOfTheFieldTheSameWayAndOnEscape() = chat(Device.WEB)
}
