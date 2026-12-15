package wordperch.ui.catalog.preview

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device

/** Another viewport on the SAME synthetic state. There is no pairing protocol or microphone. */
@Composable
internal fun Companion(c: Conversation, still: Boolean) {
    if (c.journey.inAsk && (c.panel != null || c.scope == "No book") && c.surface != Surface.VOICE) {
        Review(c, Viewport.PHONE, paper = false, still = still)
        return
    }
    if (c.lab.visible || c.journey.current == Place.BOOKS) {
        Review(c, Viewport.PHONE, paper = false, still = still)
        return
    }
    if (c.journey.privateTask != null) {
        Review(c, Viewport.PHONE, paper = false, still = still)
        return
    }
    CompositionLocalProvider(LocalView provides Viewport.PHONE) {
        WpTheme(Device.PHONE, reduceMotion = still) {
            if (c.journey.inAsk) {
                AskRemote(c)
                return@WpTheme
            }
            val linked = c.link == PhoneLink.CONNECTED
            val place = c.journey.current
            if (linked && place != null && place.privateOnTv()) {
                JourneyView(c, place)
                return@WpTheme
            }
            Column(Modifier.fillMaxSize().background(canvas).then(view.safe).padding(horizontal = 22.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    WpIconView(WpIcons.tv, 25f, gold)
                    Column(Modifier.weight(1f)) {
                        WpText("Living Room TV", 19f, ink, weight = FontWeight.SemiBold)
                        WpText(if (linked) "Connected" else "Nearby", 14f, dim)
                    }
                    Button(WpIcons.x, "Disconnect") { c.disconnect() }
                }
                if (linked && place == Place.FIND && c.journey.catalogSearch.phone) {
                    SearchCompanion(c)
                    return@Column
                }
                if (linked && c.study.active) {
                    StudyController(c.study)
                    return@Column
                }
                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(vertical = 26.dp),
                    verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                    Cover(110)
                    WpText(BOOK, 32f, ink, Modifier.padding(top = 22.dp), book = true)
                    WpText(c.scope, 16f, dim)
                    Spacer(Modifier.height(26.dp))
                    when {
                        !linked -> WpText("Questions you send and their answers will appear on the TV. Your notes and drafts stay here.",
                            17f, wp.colors.text2, Modifier.padding(horizontal = 14.dp), align = TextAlign.Center, lineHeight = 1.45f)
                        c.surface == Surface.VOICE -> {
                            Ribbon(c, Modifier.fillMaxWidth().height(118.dp))
                            WpText(when { c.muted -> "Muted"; c.speaking -> "Speaking on TV"; else -> "Listening" }, 18f, ink)
                        }
                        c.surface == Surface.CHAT -> {
                            WpText(c.displayQuestion ?: c.topic.prompt, 19f, ink, align = TextAlign.Center)
                            Link(if (c.phoneSaved) WpIcons.check else WpIcons.bookmark,
                                if (c.phoneSaved) "Saved privately" else "Save answer privately", false) {
                                if (c.topic !in c.saved) c.saved.add(c.topic)
                                c.phoneSaved = true
                            }
                        }
                        else -> Link(WpIcons.history, "Catch me up") { c.open(Topic.RECAP) }
                    }
                }
                when {
                    !linked -> WpButton("Connect to TV", { c.link = PhoneLink.CONNECTED }, Modifier.fillMaxWidth(), icon = WpIcons.tv)
                    c.surface == Surface.VOICE -> {
                        if (c.speaking) WpButton(if (c.panel == Panel.SOURCE) "Return to answer" else "Show passage on TV",
                            { c.panel = if (c.panel == null) Panel.SOURCE else null }, Modifier.fillMaxWidth(), icon = WpIcons.bookOpen)
                        else WpButton("Finish question", { c.muted = false; c.speaking = true }, Modifier.fillMaxWidth(), icon = WpIcons.check)
                        Row(Modifier.padding(top = 18.dp), horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                            Button(if (c.muted) WpIcons.micOff else WpIcons.mic, "Toggle microphone", size = 54) { c.muted = !c.muted }
                            Button(WpIcons.x, "End call", solid = true, size = 54) { c.panel = null; c.back() }
                        }
                    }
                    else -> {
                        WpButton("Talk", { c.talk() }, Modifier.fillMaxWidth(), icon = WpIcons.audioLines)
                        Row(Modifier.padding(top = 12.dp).fillMaxWidth().glass().padding(6.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            BasicTextField(c.phoneDraft, Modifier.weight(1f).padding(horizontal = 14.dp),
                                lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = 3),
                                textStyle = TextStyle(ink, 16.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
                                decorator = { inner -> Box {
                                    if (c.phoneDraft.text.isEmpty()) WpText("Type a question", 16f, dim)
                                    inner()
                                } })
                            if (c.phoneDraft.text.isBlank()) Button(WpIcons.mic, "Sample dictation", flat = true) {
                                c.phoneDraft.setTextAndPlaceCursorAtEnd(Topic.KEY.prompt)
                            } else Button(WpIcons.arrowUp, "Send to TV", solid = true) {
                                val message = c.phoneDraft.text.toString().trim()
                                if (c.visualQuestion(message)) c.lab.paired = true
                                else {
                                    c.open(Topic.KEY)
                                    c.displayQuestion = message
                                }
                                c.phoneDraft.setTextAndPlaceCursorAtEnd("")
                            }
                        }
                    }
                }
                Spacer(Modifier.height(22.dp))
            }
        }
    }
}
