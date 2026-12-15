package wordperch.ui.catalog.preview

import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.ui.focus.focusProperties
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.pointer.*
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

internal val ideaSplit @Composable get() = view.split || view.short
internal val accent @Composable get() = gold

@Composable
internal fun Modifier.frost(round: Shape = pill) = clip(round)
    .background(Brush.linearGradient(listOf(ink.copy(.115f),ink.copy(.045f),ink.copy(.075f))))
    .border(1.dp,Brush.verticalGradient(listOf(ink.copy(.23f),ink.copy(.055f),ink.copy(.13f))),round)

@Composable
internal fun ChoicePill(text: String, first: Boolean = false, solid: Boolean = false, icon: WpIcon? = null, click: () -> Unit) {
    val color = if (solid) canvas else ink
    Row(Modifier.action(text,initial=first,click=click)
        .then(if (solid) Modifier.background(ink,pill) else Modifier.frost())
        .heightIn(min=if (wp.isTv) 68.dp else 46.dp)
        .padding(horizontal=if (wp.isTv) 30.dp else if (small) 14.dp else 21.dp,vertical=6.dp),
        verticalAlignment=Alignment.CenterVertically,horizontalArrangement=Arrangement.spacedBy(8.dp)) {
        if (icon != null) WpIconView(icon,meta+4,color)
        WpText(text,if (wp.isTv) 25f else if (small) 15f else 17f,color,weight=FontWeight.Medium)
    }
}

/** The book stays mounted. Changing the size of a reply never creates another session. */
@Composable
internal fun BookConversation(c: Conversation, reading: Place?, art: Boolean) {
    val b = c.lab
    val open = b.visible
    val beside = ideaSplit
    val attached = b.reader && reading != null
    val docked = attached && !b.expanded
    val tv = wp.isTv
    val ms = if (wp.reduceMotion) 0 else 320
    val split = when { tv -> .48f; view.short -> .52f; view.wide -> .42f; else -> .50f }
    val portion by animateFloatAsState(if (open && docked && beside) split else 0f, tween(ms))
    val radius = if (tv) 38.dp else if (view.short) 20.dp else 30.dp
    Box(Modifier.fillMaxSize().background(canvas).pointerInput(c) {
        awaitPointerEventScope {
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                if (event.type == PointerEventType.Press || event.type == PointerEventType.Scroll) {
                    b.touring = false
                    c.walk.playing = false
                }
            }
        }
    }) {
        if (reading != null && (!open || attached)) {
            val locked = if (open) Modifier.clearAndSetSemantics { }.focusProperties { canFocus = false }
                else Modifier
            Box(Modifier.fillMaxWidth(1f - portion).fillMaxHeight().then(locked)) {
                JourneyView(c, reading, art)
            }
            if (open) Box(Modifier.fillMaxSize().background(Color.Black.copy(if (beside) .11f else .18f))
                .clickable(interactionSource = null, indication = null) { c.leaveThread() })
        }
        // Leave the last answer intact for the duration of the dismiss animation.
        AnimatedVisibility(open, modifier = Modifier.align(Alignment.BottomEnd),
            enter = fadeIn(tween(ms/2)) + if (beside) slideInHorizontally(tween(ms)) { it/6 }
                else slideInVertically(tween(ms)) { it/2 },
            exit = fadeOut(tween(ms/2)) + if (beside) slideOutHorizontally(tween(ms)) { it/8 }
                else slideOutVertically(tween(ms)) { it/3 }) {
            if (b.page != null) {
                val card = when {
                    !docked -> RoundedCornerShape(0.dp)
                    beside -> RoundedCornerShape(radius)
                    else -> RoundedCornerShape(topStart = radius, topEnd = radius)
                }
                val pad = if (!docked || !beside || view.short) 0.dp else if (tv) 40.dp else 18.dp
                val size = when {
                    !docked -> Modifier.fillMaxSize()
                    beside -> Modifier.fillMaxWidth(split).fillMaxHeight()
                    else -> Modifier.fillMaxWidth().fillMaxHeight(if (b.firstExplanation) .60f else .72f)
                }
                Box(Modifier.animateContentSize(tween(ms), alignment = Alignment.BottomEnd).then(size)
                    .padding(end = pad, top = pad, bottom = pad)
                    .pullToDismiss(if (attached && !beside) c::leaveThread else null)
                    .clip(card).background(if (docked) sheet else canvas)
                    .then(if (docked) Modifier.border(1.dp, hairline, card) else Modifier)) {
                    if (!docked && b.origin == BOOK && !b.privatePage) {
                        BookStage(c, art) { Discussion(c, art, false) }
                    } else Discussion(c, art, docked)
                }
            }
        }
    }
}

@Composable
private fun Discussion(c: Conversation, art: Boolean, docked: Boolean) {
    if (!docked && !wp.isTv) {
        if (view.split) WideChat(c, landing = false, art = art, visual = true)
        else if (view.device == wordperch.ui.tokens.Device.PHONE) {
            Box(Modifier.fillMaxSize().background(chatPaper)) { PhoneChatPage(c, art, visual = true) }
        } else Chat(c, Modifier.fillMaxSize().then(view.safe), art, visual = true)
        return
    }
    val b = c.lab
    val tv = wp.isTv
    val private = tv && b.privatePage
    val tray = b.tray
    val pad = when { tv -> 46.dp; view.short -> 12.dp; view.split -> 26.dp; else -> 17.dp }
    val safe = when {
        !docked -> view.safe
        view.short -> Modifier.padding(end = view.side.dp, bottom = view.bottom.dp)
        ideaSplit -> Modifier
        else -> Modifier.padding(bottom = view.bottom.dp)
    }
    CompositionLocalProvider(LocalTarget provides (tv && c.panel == null)) {
        Column(Modifier.fillMaxSize().then(safe).padding(horizontal = pad), horizontalAlignment = Alignment.CenterHorizontally) {
            if (docked && !ideaSplit) {
                Box(Modifier.fillMaxWidth().height(22.dp).pointerInput(b) {
                    var dy = 0f
                    detectVerticalDragGestures(onDragStart = { dy = 0f }, onDragEnd = {
                        if (dy < -34.dp.toPx()) b.expanded = true
                        if (dy > 46.dp.toPx()) c.leaveThread()
                    }) { _, delta -> dy += delta }
                }, Alignment.Center) { Handle() }
            }
            DiscussionHeader(c, private, docked)
            if (private) {
                Column(Modifier.weight(1f).widthIn(max = 980.dp).verticalScroll(rememberScrollState()),
                    verticalArrangement = Arrangement.Center) {
                    Heading("On your phone", if (b.paired) "Continue on your phone" else "Keep this private",
                        "Drafts, saved ideas and permissions stay off the TV.")
                    Spacer(Modifier.height(gap))
                    if (!b.paired) ChoicePill("Use phone",true,true,WpIcons.smartphone) { b.paired = true }
                    else ChoicePill("Return to discussion",true,true) { b.back() }
                }
            } else if (tray != null && tray != Tray.VOICE) {
                Box(Modifier.fillMaxWidth().weight(1f), Alignment.Center) { BrainTray(c, tray) }
            } else {
                val column = Modifier.weight(1f).widthIn(max = if (tv) 1560.dp else 716.dp).fillMaxWidth()
                Transcript(c, column, art, visual = true)
                if (tv && tray == null) {
                    if (b.notice.isNotEmpty()) WpText(b.notice, meta, gold, Modifier.padding(6.dp))
                    TvComposer(c)
                } else ChatInput(c, visual = true)
                if (!view.short) Spacer(Modifier.height(if (tv || view.split) 16.dp else 6.dp))
            }
        }
    }
}

@Composable
private fun DiscussionHeader(c: Conversation, private: Boolean, docked: Boolean) {
    val b = c.lab
    val tv = wp.isTv
    val size = if (tv) 62 else 44
    val title = when {
        private -> "Book chat"
        docked -> if (tv) "Book chat" else "Chat"
        b.modelContext -> "The Reader’s Club"
        else -> b.origin
    }
    Row(Modifier.fillMaxWidth().padding(vertical = if (view.short) 1.dp else if (tv) 18.dp else 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 2.dp)) {
        val overlay = b.tray != null || b.page == PROOF
        if (!docked || overlay) Button(WpIcons.chevronLeft, "Back", flat = true, size = size, glyph = size/2) {
            if (overlay || !b.reader && !b.inChat) b.back() else c.leaveThread()
        }
        if (!tv && !docked && !view.short && title == BOOK) {
            Cover(26)
            Spacer(Modifier.width(10.dp))
        }
        Column(Modifier.weight(1f)) {
            WpText(title, if (tv) 32f else if (small) 16f else 19f, ink, weight = FontWeight.SemiBold)
            if (!view.short && !private && !small && !docked) WpText(
                if (b.modelContext) "Chapter 4" else if (b.reader) "Chapter " + c.journey.chapter else c.scope,
                meta - 2, wp.colors.text2)
        }
        if (!private && !overlay) {
            if (!tv && docked) Button(adjust, "Choose model", flat = true) { c.panel = Panel.MODEL }
            if (tv) Button(WpIcons.smartphone, if (b.paired) "Disconnect" else "Use phone", size = size, glyph = 30) {
                b.paired = !b.paired
            }
            if (tv && b.page !in listOf(DISCOVERIES, NUDGE, RESEARCH))
                Button(WpIcons.bookmark, "Save discovery", flat = true, size = size, glyph = size/2) { b.proposeSave() }
            Button(WpIcons.ellipsis, "Explore options", flat = true, size = size, glyph = size/2) { b.tray = Tray.MENU }
        }
        if (docked) Button(expand, "Expand chat", size = size, glyph = size/2, flat = true) { b.expanded = true }
        if (docked || (!b.reader && !b.inChat) || overlay) {
            Button(WpIcons.x, if (b.reader) "Return to book" else "Close exploration", size = size, glyph = size/2) { c.leaveThread() }
        }
    }
}

@Composable
private fun TvComposer(c: Conversation) {
    Row(Modifier.widthIn(max = 960.dp).fillMaxWidth().glass().padding(9.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Button(WpIcons.plus, "Explore another idea", flat=true, size=60, glyph=32) { c.lab.tray = Tray.PROMPTS }
        WpText("Ask a follow-up", 27f, wp.colors.text2,
            Modifier.weight(1f).action("Choose a question") { c.lab.tray = Tray.PROMPTS }.padding(12.dp))
        Ribbon(c, Modifier.width(108.dp).height(38.dp))
        Button(WpIcons.audioLines, "Voice preview", solid=true, size=60, glyph=30) { c.lab.tray = Tray.VOICE }
    }
}
