@file:OptIn(kotlin.js.ExperimentalWasmJsInterop::class)
package wordperch.web

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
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
                WpTheme(Device.PHONE) { Review(label, text, real, target) }
            }
        }
    }
}

@Composable
private fun Review(label: String, text: String, real: Boolean, target: String) {
    val c = wp.colors
    val cancel = remember { FocusRequester() }
    LaunchedEffect(Unit) {
        cancel.requestFocus()
        ready()
    }
    BoxWithConstraints(Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(c.raised, c.canvas))),
        contentAlignment = Alignment.Center) {
        val small = maxHeight < 540.dp
        val wide = small && maxWidth >= 680.dp
        Column(Modifier.widthIn(max = if (wide) 760.dp else 508.dp).fillMaxWidth()
            .heightIn(max = maxHeight).padding(if (small) 16.dp else 24.dp),
            verticalArrangement = Arrangement.spacedBy(if (small) 10.dp else 16.dp)) {
            Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(if (small) 10.dp else 18.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpIconView(WpIcons.shieldCheck, 19f, c.position)
                    WpText("WordPerch Personal", 15f, c.position, weight = FontWeight.SemiBold)
                }
                WpText(if (target.isNotEmpty()) "Match $target" else if (real) "Explain with ChatGPT?" else "Practice an explanation?", 27f, c.text1,
                    Modifier.semantics { heading() }, weight = FontWeight.Bold, lineHeight = 1.12f)
                Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(20.dp)).background(c.control)
                    .padding(if (wide) 13.dp else 18.dp),
                    verticalArrangement = Arrangement.spacedBy(if (wide) 8.dp else 13.dp)) {
                    WpText("“$text”", 23f, c.text1, book = true, lineHeight = 1.32f)
                    Spacer(Modifier.fillMaxWidth().height(1.dp).background(c.text1.copy(alpha = .11f)))
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpIconView(if (real) ProviderIcons.openai else WpIcons.bookOpen, 25f, c.text1)
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            WpText(label, 17f, c.text1, weight = FontWeight.SemiBold)
                            WpText(if (real) "OpenAI · Using ChatGPT plan" else "On this computer · Free", 14f, c.text2)
                        }
                    }
                }
                WpText(if (real) "OpenAI receives this sample and an instruction to explain it. One request uses your plan or credits, even if you leave before it finishes."
                    else "Only this sample will be used. No account, network provider or credits are involved.",
                    15f, c.text2, lineHeight = 1.4f)
                WpText(if (target.isNotEmpty()) "Check the code on the requesting screen. Only that screen receives the answer."
                    else "The answer returns to this reader. Your books and notes stay private.", 14f, c.text2, lineHeight = 1.38f)
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpButton("Cancel", { decide(false) }, Modifier.weight(1f).focusRequester(cancel),
                    kind = ButtonKind.SECONDARY, compact = true)
                WpButton("Allow once", { decide(true) }, Modifier.weight(1.2f), compact = true)
            }
        }
    }
}
