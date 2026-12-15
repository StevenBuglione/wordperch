package wordperch.ui.catalog.preview

import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.horizontalDrag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

internal val chatPaper @Composable get() = canvas
internal val chatMuted @Composable get() = ink.copy(.64f)

@Composable
internal fun Modifier.phoneGlass(shape: Shape = pill, base: Float = .11f): Modifier {
    val edge = Brush.linearGradient(listOf(ink.copy(.26f), ink.copy(.055f), ink.copy(.18f)))
    return clip(shape).background(Brush.verticalGradient(listOf(ink.copy(base + .035f), ink.copy(base))))
        .border(1.dp, edge, shape)
}

internal fun Conversation.phoneTab(next: Place) {
    panel = null
    if (!journey.visible || lab.visible) {
        rememberThread()
        returnToThread = next != CHATS
        if (lab.visible) {
            if (lab.reader) lab.inChat = true
            if (!lab.inChat) returnToThread = false
            leaveThread()
        }
    } else if (inbox) returnToThread = false
    journey.tab(next)
    if (next == CHATS && returnToThread) {
        returnToThread = false
        journey.away = true
        if (lab.parked && lab.inChat) resumeDiscussion()
    }
}

private fun Conversation.backFromChat() {
    when {
        lab.visible && lab.inChat && surface == Surface.ASK && lab.tray == null && lab.page != PROOF -> {
            leaveThread()
            phoneTab(CHATS)
        }
        lab.visible || fromReader || journey.away -> back()
        else -> phoneTab(CHATS)
    }
}

/** The page itself moves aside. The uncovered strip remains an immediate dismissal target. */
@Composable
internal fun PhoneChat(c: Conversation, visual: Boolean) {
    val drawer = c.panel == Panel.HISTORY
    val short = view.short
    val width = if (short) 380.dp else (view.w - 46).dp
    val still = wp.reduceMotion
    var dragging by remember(c, width) { mutableStateOf(false) }
    var amount by remember(c, width) { mutableFloatStateOf(if (drawer) 1f else 0f) }
    LaunchedEffect(drawer, dragging, still, width) {
        if (!dragging) {
            val target = if (drawer) 1f else 0f
            if (still) amount = target
            else animate(amount, target, animationSpec = tween(235)) { position, _ -> amount = position }
        }
    }
    val corners = RoundedCornerShape(topStart = 42.dp * amount, bottomStart = 42.dp * amount)
    Box(Modifier.fillMaxSize().background(chatPaper).pointerInput(c, width, c.panel) {
        if (c.panel != null && !drawer) return@pointerInput
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false)
            if (!drawer && down.position.x > (if (short) 82.dp else 36.dp).toPx()) return@awaitEachGesture
            val start = amount
            val slop = awaitHorizontalTouchSlopOrCancellation(down.id) { change, _ -> change.consume() }
                ?: return@awaitEachGesture
            dragging = true
            val completed = horizontalDrag(slop.id) { change ->
                change.consume()
                amount = (start + (change.position.x - down.position.x) / width.toPx()).coerceIn(0f, 1f)
            }
            if (completed) {
                if (amount - start > .2f) { c.focusSearch = false; c.panel = Panel.HISTORY }
                if (amount - start < -.2f) c.panel = null
            }
            dragging = false
        }
    }) {
        if (drawer || amount > 0f) {
            PhoneHistory(c, Modifier.width(width).fillMaxHeight().graphicsLayer {
                translationX = if (still) 0f else -size.width * .12f * (1f - amount)
            })
        }
        Box(Modifier.fillMaxSize().offset(x = width * amount).clip(corners).background(chatPaper)
            .then(if (amount > 0f) Modifier.border(1.dp, ink.copy(.11f), corners)
                  .clearAndSetSemantics {} else if (c.panel != null || c.ask.reviewSave)
                      Modifier.clearAndSetSemantics {} else Modifier)) {
            PhoneChatPage(c, visual)
            if (amount > 0f) Box(Modifier.fillMaxSize().background(Color.Black.copy(.59f * amount))
                .clickable(interactionSource = null, indication = null) { c.panel = null })
        }
        val panel = c.panel?.takeUnless { it == Panel.HISTORY }
        if (panel != null) {
            val rise = remember(panel) { Animatable(if (still) 1f else 0f) }
            LaunchedEffect(panel) { if (!still) rise.animateTo(1f, tween(175)) }
            Box(Modifier.fillMaxSize().graphicsLayer {
                alpha = rise.value
                translationY = (1f - rise.value) * 12.dp.toPx()
            }) { Overlay(c, panel) }
        }
    }
}

@Composable
internal fun PhoneChatPage(c: Conversation, visual: Boolean) {
    val inbox = !visual && c.inbox
    val start = !inbox && !visual && c.surface == Surface.ASK
    val short = view.short
    val showComposer = !visual || c.lab.tray == null || c.lab.tray == Tray.VOICE
    val j = c.journey
    val ask = j.inAsk && !visual
    Box(Modifier.fillMaxSize().graphicsLayer { alpha = if (ask && c.askBooks.free) .24f else if (inbox || start) .63f else .26f }) {
        CoverLight(if (ask) c.askBooks.ids.firstOrNull() ?: j.lastRead ?: 0 else j.book, false)
    }
    Column(Modifier.fillMaxSize().imePadding().then(view.safe).padding(horizontal = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        if (ask) {
            Row(Modifier.fillMaxWidth().height(if (short) 50.dp else 60.dp),
                verticalAlignment = Alignment.CenterVertically) {
                if (inbox) PhoneCircle(menu, "Chat history") { c.focusSearch = false; c.panel = Panel.HISTORY }
                else PhoneCircle(WpIcons.chevronLeft, "Back") { c.backFromChat() }
                if (short && !inbox && !start && !c.askBooks.free) {
                    Box(Modifier.weight(1f)) { AskContext(c, compact = true) }
                } else Spacer(Modifier.weight(1f))
                ModelSelector(c, Modifier.padding(vertical = 4.dp).background(ink.copy(.075f), pill))
                Spacer(Modifier.weight(1f))
                if (!inbox) Button(WpIcons.penLine, "New chat", flat = true) { c.newAsk() }
                Button(WpIcons.ellipsis, "Chat options", flat = true) { c.panel = Panel.CHAT_MENU }
            }
            if (!short && !inbox && !start && !c.askBooks.free) AskContext(c, compact = true)
        } else Row(Modifier.fillMaxWidth().height(if (short) 52.dp else 62.dp),
            verticalAlignment = Alignment.CenterVertically) {
            if (inbox || start) {
                PhoneCircle(menu, "Chat history") { c.focusSearch = false; c.panel = Panel.HISTORY }
                Spacer(Modifier.weight(1f))
            } else {
                PhoneCircle(WpIcons.chevronLeft, "Back") { c.backFromChat() }
                val title = when {
                    visual -> c.lab.origin
                    c.fromReader -> BOOK
                    c.activeThread >= 0 -> j.history[c.activeThread]
                    c.question != null -> c.question!!.substringAfterLast('\n')
                    else -> c.topic.title
                }
                Column(Modifier.weight(1f).heightIn(min = 44.dp).action("Reading context") { c.panel = Panel.SCOPE }
                    .padding(horizontal = 12.dp), verticalArrangement = Arrangement.Center) {
                    ThreadTitle(title, 17, FontWeight.SemiBold)
                    ThreadTitle(if (visual) c.bookContext else c.scope, 13, color = wp.colors.text2)
                }
            }
            if (visual) AnswerActions(c)
            else if (inbox) Row(Modifier.glass().padding(horizontal = 5.dp), verticalAlignment = Alignment.CenterVertically) {
                Button(WpIcons.search, "Search conversations", flat = true) {
                    c.focusSearch = true
                    c.panel = Panel.HISTORY
                }
                Button(WpIcons.ellipsis, "Chat options", flat = true) { c.panel = Panel.CHAT_MENU }
            } else Button(WpIcons.ellipsis, "Chat options") { c.panel = Panel.CHAT_MENU }
        }
        val still = wp.reduceMotion
        val page = remember(inbox, start) { Animatable(if (still) 1f else 0f) }
        LaunchedEffect(page) { if (!still) page.animateTo(1f, tween(205)) }
        val body = Modifier.fillMaxWidth().weight(1f).graphicsLayer {
            translationX = (1f - page.value) * (if (inbox) -18.dp else 18.dp).toPx()
            alpha = page.value
        }
        when {
            c.askTurn != null && !visual && j.inAsk -> AskBody(c, body)
            inbox || start && ask -> AskWelcome(c, body)
            start -> Welcome(c, body)
            else -> Transcript(c, body, visual)
        }
        if (showComposer) {
            if (short) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { ChatInput(c, visual) }
                Box(Modifier.width(229.dp).padding(start = 8.dp)) { PhoneTabs(c, CHATS) }
            } else {
                ChatInput(c, visual)
                Spacer(Modifier.height(7.dp))
                PhoneTabs(c, CHATS)
            }
        }
    }
}

@Composable
private fun PhoneCircle(icon: WpIcon, label: String, onClick: () -> Unit) {
    Box(Modifier.size(44.dp).action(label, click = onClick).phoneGlass(), Alignment.Center) {
        WpIconView(icon, 21f, ink)
    }
}

@Composable
internal fun PhoneChatOptions(c: Conversation) {
    Group {

        if (!c.inbox && !c.journey.inAsk && c.surface == Surface.ASK) Option("Reading context", c.scope, WpIcons.bookOpen) { c.panel = Panel.SCOPE }
        if (c.inbox) {
            Option("Sort and filter", icon = WpIcons.list) { c.panel = Panel.FILTERS }
            Option("Temporary chat", "Stay out of recent chats", WpIcons.lock) {
                c.startTemporary()
            }
        } else if (c.journey.inAsk && c.askBooks != AskBooks.current) {
            Option("Change books", c.askBooks.label, WpIcons.bookOpen) { c.pickBooks() }
            Option("Temporary chat", "Stay out of recent chats", WpIcons.lock) { c.startTemporary() }
        } else {
            Option("Show the connections", icon = WpIcons.users) {
                c.panel = null
                c.visualQuestion("How are they connected on the map?")
            }
            Option("Answer options", icon = WpIcons.ellipsis) { c.visit(TURNS) }
        }
    }
    Group {
        if (c.inbox) {
            Option("Brainstorm together", icon = WpIcons.lightbulb) { c.panel = null; c.brainstorm(IDEAS) }
            Option("Discoveries", icon = WpIcons.bookmark) { c.panel = null; c.brainstorm(DISCOVERIES) }
        } else Option("Chat history", icon = WpIcons.history) { c.focusSearch = false; c.panel = Panel.HISTORY }
        if (c.inbox) Option("New chat", icon = WpIcons.penLine) { c.newAsk() }
    }
}

@Composable
internal fun PhoneChatFilters(c: Conversation) {
    val j = c.journey
    Group {
        listOf("All chats", "This book", "Study", "Archived").forEachIndexed { index, title ->
            Option(title, selected = j.pick("chatFilter") == index) {
                j.choose("chatFilter", index)
                c.panel = null
            }
        }
    }
    Group {
        j.cycleRow("chatSort", "Sort", "Last updated", "Title", "Oldest first")
        j.cycleRow("accountFilter", "Account", "All", "ChatGPT", "Claude")
        j.switch("With study cards")
    }
}

@Composable
internal fun ReplyTools(c: Conversation, text: String, primary: Boolean) {
    @Suppress("DEPRECATION") val clipboard = androidx.compose.ui.platform.LocalClipboardManager.current
    var copied by remember(text) { mutableStateOf(false) }
    if (copied) LaunchedEffect(Unit) { kotlinx.coroutines.delay(1600); copied = false }
    Row(Modifier.fillMaxWidth().padding(top = 13.dp), verticalAlignment = Alignment.CenterVertically) {
        @Composable fun tool(icon: WpIcon, name: String, onClick: () -> Unit) {
            Box(Modifier.size(44.dp).action(name, click = onClick), Alignment.CenterStart) {
                WpIconView(icon, 17f, chatMuted)
            }
        }
        tool(if (copied) WpIcons.check else WpIcons.copy, if (copied) "Copied" else "Copy answer") {
            clipboard.setText(androidx.compose.ui.text.AnnotatedString(text))
            copied = true
        }
        tool(WpIcons.play, "Read aloud preview") { c.talk(text); c.speaking = true }
        if (primary) {
            val saved = c.topic in c.saved
            tool(if (saved) WpIcons.check else WpIcons.bookmark, if (saved) "View in Notebook" else "Save to Notebook") {
                if (saved) c.panel = Panel.NOTE else c.saved.add(c.topic)
            }
            tool(WpIcons.lightbulb, "Quiz me") { c.open(Topic.QUIZ) }
        }
    }
}
