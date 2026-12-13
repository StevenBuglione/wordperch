package wordperch.personal

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.toAwtImage
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import java.io.File
import javax.imageio.ImageIO
import kotlin.test.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device

@OptIn(ExperimentalTestApi::class)
class ApprovalTest {
    @Test fun cancelledByDefaultAndOnlyExplicitApprovalPermits() {
        for ((width, height) in listOf(512 to 670, 370 to 380)) runDesktopComposeUiTest(width, height) {
            var result: Boolean? = null
            val text = "Elin handed the blue atlas to Rowan before the ferry sailed."
            setContent {
                CompositionLocalProvider(LocalFocusVisible provides true) {
                    WpTheme(Device.PHONE) {
                        PassageApproval("Birch", if (width == 512) text else "$text ".repeat(7), real = true,
                            account = 2, decide = { result = it })
                    }
                }
            }
            mainClock.advanceTimeBy(500)
            waitForIdle()
            assertNull(result)
            onNodeWithText("Cancel").assertIsDisplayed()
            onNodeWithText("Allow once").assertIsDisplayed()
            val dir = File(System.getProperty("wp.preview")).apply { mkdirs() }
            val initial = onRoot().captureToImage().toAwtImage()
            ImageIO.write(initial, "png", File(dir, "review-$width.png"))
            onNodeWithText("Cancel").assertIsFocused()
            onNodeWithText("Birch · Account 2").assertIsDisplayed()
            val allow = width == 512
            if (allow) {
                val button = onNodeWithText("Allow once")
                onNodeWithText("Cancel").performKeyInput { pressKey(Key.Tab) }
                waitForIdle()
                button.assertIsFocused()
                val focused = onRoot().captureToImage().toAwtImage()
                ImageIO.write(focused, "png", File(dir, "review-focus.png"))
                val bounds = button.fetchSemanticsNode().boundsInRoot
                val changed = (bounds.left.toInt() until bounds.right.toInt()).sumOf { x ->
                    (bounds.top.toInt() until bounds.bottom.toInt()).count { y ->
                        initial.getRGB(x, y) != focused.getRGB(x, y)
                    }
                }
                assertTrue(changed > bounds.width, "Keyboard focus must visibly change the primary button")
            }
            onNodeWithText(if (allow) "Allow once" else "Cancel").performClick()
            waitForIdle()
            assertEquals(allow, result)
        }
    }
}
