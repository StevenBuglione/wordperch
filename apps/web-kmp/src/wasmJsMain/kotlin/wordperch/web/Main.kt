package wordperch.web

import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.window.ComposeViewport
import wordperch.ui.screens.startWordPerchWeb

/** Fills the page with the app. */
@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    startWordPerchWeb { content -> ComposeViewport("app") { content() } }
}
