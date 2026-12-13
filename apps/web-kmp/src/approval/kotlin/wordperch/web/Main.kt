@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)
package wordperch.web

import androidx.compose.runtime.*
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.window.ComposeViewport
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device

// This binary runs only in a local, network-denied window. It has no reader,
// server configuration, browser credential, session, or provider SDK.
private fun model(): String = js("window.wpReview.model")
private fun passage(): String = js("window.wpReview.passage")
private fun requester(): String = js("window.wpReview.requester || ''")
private fun live(): Boolean = js("window.wpReview.live")
private fun ready(): Unit = js("""{
    document.title = "Review request · WordPerch Personal";
    document.getElementById('splash')?.remove();
    window.wpReview.ready = true;
}""")
private fun decide(allow: Boolean): Unit = js("window.wpReview.decide(allow)")

@OptIn(ExperimentalComposeUiApi::class)
fun main() {
    val label = model()
    val text = passage()
    val real = live()
    val target = requester()
    ComposeViewport("app") {
        if (rememberKitFontsLoaded()) {
            CompositionLocalProvider(LocalFocusVisible provides true) {
                WpTheme(Device.PHONE) { PassageApproval(label, text, real, target, ready = ::ready, decide = ::decide) }
            }
        }
    }
}
