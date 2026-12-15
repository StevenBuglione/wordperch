package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.input.key.*
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Device

@Composable
internal fun Chat(c: Conversation, modifier: Modifier, visual: Boolean = false) {
    val start = !visual && c.surface == Surface.ASK
    Column(modifier.fillMaxHeight().padding(horizontal = 16.dp, vertical = 5.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (start) Button(menu, "Chat history") { c.panel = Panel.HISTORY }
            else Button(WpIcons.chevronLeft, "Back") { c.back() }
            if (!start && view.short && !visual && c.panel != Panel.SOURCE) {
                WpText(c.topic.title, 26f, ink, Modifier.weight(1f).padding(start = 12.dp), book = true)
            } else Spacer(Modifier.weight(1f))
            if (visual) AnswerActions(c)
        }
        val body = Modifier.weight(1f).widthIn(max = 680.dp).fillMaxWidth()
        if (start) Welcome(c, body) else Transcript(c, body, visual)
        if (!start && !view.short && (!visual || c.lab.tray == null)) {
            Row(Modifier.widthIn(max = 680.dp).fillMaxWidth().action("Reading context") { c.panel = Panel.SCOPE }
                .padding(horizontal = 6.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                if (!visual || c.lab.origin == BOOK && !c.lab.modelContext) Cover(24)
                WpText(if (visual) c.bookContext else "$BOOK · " + c.scope, 13f, dim, Modifier.weight(1f, fill = false))
                WpIconView(WpIcons.chevronDown, 14f, dim)
            }
        }
        ChatInput(c, visual)
        if (!view.short) Spacer(Modifier.height(10.dp))
    }
}

@Composable
internal fun Welcome(c: Conversation, modifier: Modifier) {
    val short = view.short
    val width = when { c.context.isNotEmpty() -> 92; short -> 112; view == Viewport.SMALL -> 116; else -> 130 }
    val cover = @Composable {
        val glow = gold.copy(alpha = .10f)
        Box(Modifier.background(Brush.radialGradient(listOf(glow, Color.Transparent)))
            .padding(horizontal = 44.dp, vertical = if (short) 10.dp else 22.dp)) {
            Cover(width, Modifier.action("Open book", RoundedCornerShape(6.dp)) { c.surface = Surface.READING })
        }
    }
    val heading = @Composable {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            WpText(BOOK, 33f, ink, book = true, weight = FontWeight.Medium)
            Row(Modifier.action("Reading context") { c.panel = Panel.SCOPE }.padding(9.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                WpText(c.scope, 16f, dim)
                WpIconView(WpIcons.chevronDown, 16f, dim)
            }
            Spacer(Modifier.height(if (short) 8.dp else 18.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                Link(WpIcons.history, "Recap", accent = false, initial = true) { c.open(Topic.RECAP) }
                Link(WpIcons.users, "People", accent = false) { c.study.show(StudyPage.PEOPLE) }
                Link(WpIcons.lightbulb, if (c.study.quizLabel == "Resume quiz") "Resume" else "Quiz", accent = false) { c.open(Topic.QUIZ) }
            }
        }
    }
    Box(modifier, contentAlignment = Alignment.Center) {
        if (short) Row(verticalAlignment = Alignment.CenterVertically) { cover(); heading() }
        else Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 62.dp),
            horizontalAlignment = Alignment.CenterHorizontally) { cover(); heading() }
    }
}

@Composable
internal fun ModelSelector(c: Conversation, modifier: Modifier = Modifier) {
    Row(Modifier.height(44.dp).action("Choose model") { c.panel = Panel.MODEL }
        .then(modifier).padding(horizontal = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(models[c.model].first, 15f, ink)
        WpIconView(WpIcons.chevronDown, 17f, ink)
    }
}

@Composable
internal fun Composer(c: Conversation) {
    val phone = view.device == Device.PHONE
    val slim = c.journey.inAsk && !c.lab.visible
    val focus = LocalFocusManager.current
    val touch = phone || view.device == Device.TABLET
    val hint = when {
        slim && c.askLanding -> "Ask anything"
        c.scope == "No book" && c.askLanding -> "Ask anything"
        phone && (c.inbox || c.surface == Surface.ASK && !c.lab.visible) -> "New chat"
        phone -> "Reply"
        !c.lab.visible && c.askLanding -> "Ask about this book"
        else -> "Ask a follow-up"
    }
    val shape = RoundedCornerShape(28.dp)
    Column(Modifier.widthIn(max = if (view.split) 716.dp else 680.dp).fillMaxWidth().onGloballyPositioned { c.composer = it.positionInRoot() }
        .glass(shape)
        .padding(if (slim) 4.dp else if (phone) 6.dp else 5.dp)) {
        val sources = c.context.split("  ·  ")
        if (c.context.isNotEmpty() && (slim || sources.size > 1 || c.context in c.journey.attached)) {
            Row(Modifier.horizontalScroll(rememberScrollState()).padding(5.dp),horizontalArrangement=Arrangement.spacedBy(6.dp)) {
                sources.forEach { source ->
                    Row(Modifier.background(tile,pill).padding(start=12.dp),verticalAlignment=Alignment.CenterVertically) {
                        ThreadTitle(source, 14, modifier = Modifier.widthIn(max = 210.dp))
                        Button(WpIcons.x,"Remove "+source,flat=true,glyph=16) {
                            c.journey.attached.remove(source)
                            c.context = sources.filterNot { it == source }.joinToString("  ·  ")
                        }
                    }
                }
            }
        } else if (c.context.isNotEmpty()) Row(Modifier.padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.textQuote, 18f, gold)
            ThreadTitle(if (c.context == PASSAGE) "Passage · Chapter 7" else c.context, 14,
                    modifier=Modifier.weight(1f).padding(start=8.dp),color=dim)
            Button(WpIcons.x, "Remove context", flat = true, glyph = 17) { c.context = "" }
        }
        val stacked = !slim && !view.short && (phone || view.split && !(c.lab.visible && c.lab.reader && !c.lab.expanded))
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (!stacked) Button(WpIcons.plus, "Add context", flat = true, glyph = 24) { c.panel = Panel.ADD }
            BasicTextField(c.input, Modifier.weight(1f).heightIn(min = if (phone || slim) 44.dp else 0.dp)
                .padding(horizontal = if (stacked) 15.dp else 6.dp, vertical = if (phone) 0.dp else if (stacked) 15.dp else 6.dp)
                .onPreviewKeyEvent {
                    when {
                        it.type != KeyEventType.KeyDown -> false
                        it.key == Key.Escape && slim -> { focus.clearFocus(); true }
                        it.key != Key.Enter -> false
                        it.isCtrlPressed || it.isMetaPressed ||
                            ((!slim || !touch) && it.isShiftPressed == c.journey.enabled("newline")) -> {
                            c.send()
                            true
                        }
                        else -> false
                    }
                }, lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = if (view.short) 2 else 3),
                textStyle = TextStyle(ink, if (phone) 17.sp else 16.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
                decorator = { field ->
                    Box(contentAlignment = Alignment.CenterStart) {
                        if (c.draft.isEmpty()) WpText(hint, if (phone) 17f else 16f, dim)
                        field() }
                })
            if (slim) {
                if (!phone) ModelSelector(c)
                if (c.draft.isBlank()) {
                    Button(WpIcons.mic, "Sample dictation", flat = true, glyph = 20) { c.draft = c.samplePrompt }
                    Button(WpIcons.audioLines, "Start voice", solid = true, size = 44) { c.askVoice() }
                } else Button(WpIcons.arrowUp, "Send", solid = true, size = 44) { c.send() }
            } else if (!stacked) {
                ModelSelector(c)
                SendControls(c)
            }
        }
        if (stacked) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Button(WpIcons.plus, "Add context", flat = true, glyph = 22) { c.panel = Panel.ADD }
            ModelSelector(c)
            Spacer(Modifier.weight(1f))
            SendControls(c)
        }
    }
}

@Composable
private fun SendControls(c: Conversation) {
    val empty = c.draft.isBlank()
    if (empty) Button(WpIcons.mic, "Sample dictation", flat = true, glyph = 20) { c.draft = Topic.KEY.prompt }
    Button(WpIcons.audioLines, if (c.lab.visible) "Voice preview" else "Start voice",
        solid = empty, flat = !empty, size = 40) {
        if (c.lab.visible) c.lab.tray = Tray.VOICE else c.talk()
    }
    if (!empty) Button(WpIcons.arrowUp, "Send", solid = true, size = 40) { c.send() }
}

@Composable
internal fun Question(text: String, big: Boolean = false) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
        WpText(text, if (big) 20f else 17f, ink, Modifier.fillMaxWidth(.93f).wrapContentWidth(Alignment.End)
            .background(ink.copy(alpha = .125f), RoundedCornerShape(25.dp)).padding(horizontal = 18.dp, vertical = 13.dp),
            lineHeight = 1.3f)
    }
}

@Composable
internal fun SourceLink(c: Conversation, initial: Boolean = false) {
    Link(WpIcons.bookOpen, c.citation,
        initial = initial) { c.panel = Panel.SOURCE }
}

@Composable
internal fun Save(c: Conversation) {
    val saved = c.topic in c.saved
    Link(if (saved) WpIcons.check else WpIcons.bookmark, if (saved) "View in Notebook" else "Save to Notebook", false) {
        if (saved) c.panel = Panel.NOTE else c.saved.add(c.topic)
    }
}

@Composable
internal fun Transcript(c: Conversation, modifier: Modifier, visual: Boolean = false) {
    if (visual) {
        val tray = c.lab.tray
        if (tray != null && tray != Tray.VOICE) {
            Box(modifier, Alignment.Center) { BrainTray(c,tray) }
        } else VisualTranscript(c, modifier)
        return
    }
    val scroll = rememberScrollState()
    LaunchedEffect(c.turns.size, c.topic) {
        if (c.turns.isNotEmpty()) scroll.animateScrollTo(scroll.maxValue) else scroll.scrollTo(0)
    }
    val phone = view.device == Device.PHONE
    val size = if (phone) 18f else if (view.split) 19f else 17f
    Column(modifier.fadeEnd(chatPaper).verticalScroll(scroll).padding(top = if (phone || view.short) 12.dp else 34.dp, bottom = 20.dp)) {
        val turns = c.turns.toList()
        if (c.fromReader) {
            WpText(PASSAGE, 20f, wp.colors.reading, Modifier.background(gold.copy(.10f), RoundedCornerShape(14.dp))
                .padding(14.dp), book = true, lineHeight = 1.28f)
            Spacer(Modifier.height(16.dp))
        }
        Question(c.question ?: c.topic.prompt)
        Spacer(Modifier.height(24.dp))
        WpText(c.topic.answer, size, ink, lineHeight = if (phone) 1.48f else 1.5f)
        Spacer(Modifier.height(12.dp))
        SourceLink(c, initial = true)
        if (c.topic == Topic.KEY && c.scope != "This passage only") {
            Spacer(Modifier.height(22.dp))
            Row(Modifier.action("Your note from Chapter 3") { c.panel = Panel.NOTE }.padding(6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                WpIconView(WpIcons.notebookPen, 16f, dim)
                WpText("Your note from Chapter 3", 14f, dim)
            }
            Row(Modifier.padding(top = 8.dp).height(IntrinsicSize.Min)) {
                Spacer(Modifier.width(2.dp).fillMaxHeight().background(gold))
                WpText(NOTE, size + 3f, ink, Modifier.padding(start = 14.dp), book = true, italic = true)
            }
        }
        if (phone) ReplyTools(c, c.topic.answer, primary = true)
        else {
            Spacer(Modifier.height(22.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Save(c)
                Link(WpIcons.lightbulb, "Quiz me", false) { c.open(Topic.QUIZ) }
            }
            Link(WpIcons.users, "Show the connections", false) { c.visualQuestion("How are they connected on the map?") }
            Link(WpIcons.ellipsis, "Answer options", false) { c.visit(Place.TURNS) }
        }
        turns.forEach { turn ->
            Spacer(Modifier.height(26.dp))
            Question(turn)
            WpText(bellAnswer,
                size, ink, Modifier.padding(top = 20.dp), lineHeight = if (phone) 1.48f else 1.5f)
            if (phone) ReplyTools(c, bellAnswer, primary = false)
        }
    }
}

internal const val bellAnswer = "The bell rang an hour before Mara arrived. That’s how she knows Jory chose to stay."

internal val Conversation.bookContext get() = when {
    lab.modelContext -> "The Reader’s Club · Chapter 4"
    lab.reader -> lab.origin + " · Chapter " + journey.chapter
    else -> lab.origin + " · " + scope
}

@Composable
internal fun AnswerActions(c: Conversation) {
    val b = c.lab
    if (b.tray == null && b.page != Place.PROOF) {
        if (b.page !in listOf(Place.DISCOVERIES, Place.NUDGE, Place.RESEARCH))
            Button(WpIcons.bookmark, "Save discovery", flat = true) { b.proposeSave() }
        Button(WpIcons.ellipsis, "Explore options", flat = true) { b.tray = Tray.MENU }
    } else Button(WpIcons.x, "Close discussion") { c.leaveThread() }
}

@Composable
internal fun ChatInput(c: Conversation, visual: Boolean) {
    Column(horizontalAlignment = Alignment.CenterHorizontally) {
        if (visual && c.lab.notice.isNotEmpty()) WpText(c.lab.notice, meta, gold, Modifier.padding(5.dp))
        when {
            !visual || c.lab.tray == null -> Composer(c)
            c.lab.tray == Tray.VOICE -> VoiceDock(c)
        }
    }
}
