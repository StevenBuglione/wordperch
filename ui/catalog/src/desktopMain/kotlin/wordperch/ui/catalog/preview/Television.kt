package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.key.*
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

/** A paired display shows the current book and the shared turn. Never project private drafts,
 * notebook contents, model/account details or the reader's list of other conversations. */
private enum class Stage { BOOK, INVITE, ANSWER, VOICE, SOURCE, QUESTION, QUIZ, GUIDE, PRIVATE }

@Composable
internal fun Television(c: Conversation) {
    val stage = when {
        c.link == PhoneLink.INVITED -> Stage.INVITE
        c.panel == Panel.SOURCE || c.surface == Surface.READING -> Stage.SOURCE
        c.panel == Panel.HISTORY -> Stage.GUIDE
        c.panel != null -> Stage.PRIVATE
        c.typing -> Stage.QUESTION
        c.surface == Surface.ASK -> Stage.BOOK
        c.surface == Surface.VOICE -> Stage.VOICE
        c.topic == Topic.QUIZ -> Stage.QUIZ
        else -> Stage.ANSWER
    }
    val ms = if (wp.reduceMotion) 0 else 260
    AnimatedContent(stage, modifier = Modifier.fillMaxSize(), transitionSpec = {
        (fadeIn(tween(ms)) + slideInVertically(tween(ms)) { it / 46 }) togetherWith fadeOut(tween(ms / 2))
    }) { current ->
        Column(Modifier.fillMaxSize().then(view.safe), horizontalAlignment = Alignment.CenterHorizontally) {
            if (current == Stage.BOOK) TvBook(c) else {
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    BookIdentity(c)
                    Spacer(Modifier.weight(1f))
                    if (c.link == PhoneLink.CONNECTED) {
                        WpIconView(WpIcons.smartphone, 29f, gold)
                        WpText("Phone connected", 25f, ink, Modifier.padding(start = 10.dp, end = 32.dp))
                    }
                    if (current != Stage.VOICE) TvButton(WpIcons.x, "Close", first = current == Stage.SOURCE) { c.back() }
                }
                when (current) {
                    Stage.INVITE -> TvInvite(c)
                    Stage.VOICE -> TvVoice(c)
                    Stage.QUESTION -> TvKeyboard(c)
                    Stage.SOURCE -> TvSource(c)
                    Stage.ANSWER -> TvAnswer(c)
                    Stage.QUIZ -> TvQuiz(c)
                    Stage.PRIVATE -> TvPrivate(c)
                    Stage.GUIDE -> TvGuide(c)
                    Stage.BOOK -> Unit
                }
            }
        }
    }
}

@Composable
private fun TvButton(icon: WpIcon, label: String, first: Boolean = false, action: () -> Unit) {
    val focus = remember { FocusRequester() }
    if (first) LaunchedEffect(Unit) {
        // The kit collects focus events after the first composition.
        withFrameNanos { }
        focus.requestFocus()
    }
    WpButton(label, action, Modifier.focusRequester(focus).semantics { contentDescription = label },
        kind = ButtonKind.SECONDARY, icon = icon)
}

@Composable
private fun ColumnScope.TvBook(c: Conversation) {
    val linked = c.link == PhoneLink.CONNECTED
    StageNav(c)
    Column(Modifier.weight(1f).fillMaxWidth().padding(start = 34.dp), verticalArrangement = Arrangement.Center) {
        StageTitle(c)
        Spacer(Modifier.height(52.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            TvButton(if (linked) WpIcons.audioLines else WpIcons.smartphone,
                if (linked) "Talk on phone" else "Ask with phone", first = true) {
                if (linked) c.talk() else c.link = PhoneLink.INVITED
            }
            TvButton(keyboard, "Ask with remote") { c.typing = true }
        }
        if (linked) WpText("Phone connected", 26f, gold, Modifier.padding(top = 24.dp))
    }
    Column(Modifier.fillMaxWidth().padding(start = 34.dp, bottom = 36.dp)) {
        WpText("Since you last read", 32f, ink, weight = FontWeight.SemiBold)
        Spacer(Modifier.height(28.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            TvButton(WpIcons.history, "Catch me up") { c.open(Topic.RECAP) }
            TvButton(WpIcons.lightbulb, "Quick quiz") { c.open(Topic.QUIZ) }
            TvButton(WpIcons.messageCircle, "Ask about a character") { c.open(Topic.KEY) }
        }
    }
}

@Composable
private fun ColumnScope.TvInvite(c: Conversation) {
    Column(Modifier.weight(1f).fillMaxWidth().padding(start = 36.dp), verticalArrangement = Arrangement.Center) {
        WpIconView(WpIcons.monitorSmartphone, 88f, gold)
        Spacer(Modifier.height(32.dp))
        WpText("Ask from your phone", 78f, ink, book = true)
        Spacer(Modifier.height(20.dp))
        WpText("Open WordPerch and choose Living Room TV.\nYou decide when to speak or send a question.",
            34f, ink, lineHeight = 1.44f)
        Spacer(Modifier.height(48.dp))
        TvButton(keyboard, "Use remote instead", first = true) {
            c.link = PhoneLink.OFF
            c.typing = true
        }
    }
}

@Composable
private fun ColumnScope.TvPrivate(c: Conversation) {
    Column(Modifier.weight(1f).fillMaxWidth().padding(start = 36.dp), verticalArrangement = Arrangement.Center) {
        WpText(c.panel?.title.orEmpty(), 76f, ink, book = true)
        WpText("Open this on your phone to keep it private.", 34f, ink, Modifier.padding(vertical = 34.dp))
        TvButton(WpIcons.chevronLeft, "Return to the book", first = true) { c.back() }
    }
}

@Composable
private fun ColumnScope.TvGuide(c: Conversation) {
    Column(Modifier.weight(1f).fillMaxWidth().padding(start = 36.dp), verticalArrangement = Arrangement.Center) {
        WpText("About this book", 74f, ink, book = true)
        Spacer(Modifier.height(32.dp))
        Topic.entries.forEachIndexed { index, topic ->
            TvButton(WpIcons.messageCircle, topic.title, first = index == 0) { c.open(topic) }
            Spacer(Modifier.height(20.dp))
        }
    }
}

@Composable
private fun ColumnScope.TvKeyboard(c: Conversation) {
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { focus.requestFocus() }
    fun submit() {
        val question = c.tvInput.text.toString().trim().ifEmpty { Topic.KEY.prompt }
        c.typing = false
        c.displayQuestion = question
        c.surface = Surface.CHAT
        c.tvInput.edit { replace(0, length, "") }
    }
    Column(Modifier.weight(1f).width(1250.dp), verticalArrangement = Arrangement.Center) {
        WpText("Ask about the book", 74f, ink, book = true)
        Spacer(Modifier.height(38.dp))
        BasicTextField(c.tvInput, Modifier.fillMaxWidth().focusRequester(focus)
            .onPreviewKeyEvent {
                if (it.key == Key.Enter && it.type == KeyEventType.KeyDown) { submit(); true } else false
            }.background(sheet, pill).padding(horizontal = 42.dp, vertical = 32.dp),
            textStyle = TextStyle(ink, 38.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
            decorator = { field -> Box { if (c.tvInput.text.isEmpty()) WpText(Topic.KEY.prompt, 38f, dim); field() } })
        Spacer(Modifier.height(36.dp))
        TvButton(WpIcons.arrowUp, "Send", action = ::submit)
    }
}

@Composable
private fun ColumnScope.TvAnswer(c: Conversation) {
    val answer = when {
        c.displayQuestion != null && c.displayQuestion != Topic.KEY.prompt -> "The bell rang an hour before Mara arrived. Jory had chosen to stay."
        c.topic == Topic.KEY -> "Jory kept his promise when no one was watching. He stayed at the gate long after his watch ended. Giving him the key was Mara’s way of saying she noticed."
        else -> c.topic.answer.replace("\n\n", " ")
    }
    Column(Modifier.weight(1f).width(1380.dp).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.Center) {
        WpText(c.displayQuestion ?: c.topic.prompt, 35f, wp.colors.text2)
        Spacer(Modifier.height(32.dp))
        WpText(answer, 60f, ink, lineHeight = 1.24f, book = true, weight = FontWeight.Medium)
        Spacer(Modifier.height(48.dp))
        TvButton(WpIcons.bookOpen, c.citation, first = true) { c.panel = Panel.SOURCE }
    }
    Row(Modifier.padding(bottom = 22.dp), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        TvButton(WpIcons.smartphone, if (c.link == PhoneLink.CONNECTED) "Talk again" else "Use phone") {
            if (c.link == PhoneLink.CONNECTED) c.talk() else c.link = PhoneLink.INVITED
        }
        TvButton(keyboard, "Follow up") { c.typing = true }
        TvButton(WpIcons.lightbulb, "Quiz me") { c.open(Topic.QUIZ) }
    }
}

@Composable
private fun ColumnScope.TvSource(c: Conversation) {
    val map = c.topic == Topic.MAP
    Column(Modifier.width(1310.dp).weight(1f).verticalScroll(rememberScrollState()),
        verticalArrangement = Arrangement.Center) {
        WpText(c.citation, 34f, gold)
        Spacer(Modifier.height(34.dp))
        val excerpt = if (map) "“One hour for each line,” she said. “Count them and you’ll know when the gate will close.”"
            else "Jory was still at the gate. He had stayed long past his watch, though no one had asked him to."
        WpText(if (map) "Her mother laid out the map on the kitchen table." else "The bell had rung an hour ago.",
            48f, wp.colors.text2, book = true)
        Spacer(Modifier.height(20.dp))
        WpText(excerpt, 54f, ink, book = true, lineHeight = 1.34f, marks = listOf(excerpt.indices), mark = gold.copy(.20f))
        Spacer(Modifier.height(20.dp))
        WpText(if (map) "Mara ran a finger over the ink." else "She drew the key from her pocket and held it out to him.",
            48f, wp.colors.text2, book = true)
    }
    TvButton(WpIcons.chevronLeft, "Return to conversation") { c.back() }
}

@Composable
private fun ColumnScope.TvQuiz(c: Conversation) {
    Column(Modifier.weight(1f).width(1380.dp), verticalArrangement = Arrangement.Center) {
        WpText("Quick quiz", 32f, gold)
        WpText(Topic.QUIZ.answer, 62f, ink, Modifier.padding(vertical = 36.dp), book = true, lineHeight = 1.2f)
        Row(horizontalArrangement = Arrangement.spacedBy(22.dp)) {
            answers.forEachIndexed { i, answer ->
                TvButton(if (c.choice == i) WpIcons.check else WpIcons.circleQuestionMark, answer, first = i == 0) {
                    c.choice = i
                }
            }
        }
        WpText(quizFeedback(c.choice), 32f, wp.colors.text2, Modifier.padding(top = 44.dp))
    }
}

@Composable
private fun ColumnScope.TvVoice(c: Conversation) {
    Column(Modifier.weight(1f).width(1400.dp), horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center) {
        if (c.speaking) {
            WpText(c.displayQuestion ?: c.topic.prompt, 32f, wp.colors.text2, maxLines = 2, align = TextAlign.Center)
            Spacer(Modifier.height(26.dp))
            WpText(c.spoken, 58f, ink, Modifier.widthIn(max = 1290.dp),
                book = true, lineHeight = 1.2f, align = TextAlign.Center,
                spans = if (c.topic == Topic.KEY) listOf((c.spoken.indexOf("keep") until c.spoken.length)
                    to androidx.compose.ui.text.SpanStyle(color = gold)) else emptyList())
        }
        Ribbon(c, Modifier.width(1260.dp).height(if (c.speaking) 260.dp else 390.dp))
        WpText(when { c.muted -> "Muted"; c.speaking -> "Speaking"; else -> "Listening on your phone" }, 30f, dim)
    }
    Row(Modifier.padding(bottom = 20.dp), horizontalArrangement = Arrangement.spacedBy(24.dp)) {
        TvButton(if (c.muted) WpIcons.micOff else WpIcons.mic, if (c.muted) "Unmute" else "Mute", first = true) { c.muted = !c.muted }
        if (c.speaking) TvButton(WpIcons.bookOpen, c.citation) { c.panel = Panel.SOURCE }
        else TvButton(WpIcons.check, "Finish question") { c.speaking = true; c.muted = false }
        TvButton(WpIcons.x, "End voice") { c.back() }
    }
}
