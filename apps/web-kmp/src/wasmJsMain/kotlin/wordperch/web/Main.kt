package wordperch.web

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.window.ComposeViewport
import wordperch.ui.screens.startWordPerchWeb

/** Fills the page with the app. */
@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    startWordPerchWeb { content ->
        // The host opts into viewport-fit=cover. Pass the actual browser cutout,
        // home-indicator and keyboard geometry to the shared safeDrawing modifiers.
        ComposeViewport("app", configure = { enableBrowserWindowInsets = true }) { content() }
    }
}
