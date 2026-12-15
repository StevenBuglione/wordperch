package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.key.*
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

@Composable
internal fun Chat(c: Conversation, modifier: Modifier) {
    val start = c.surface == Surface.ASK
    Column(modifier.fillMaxHeight().padding(horizontal = 16.dp, vertical = 5.dp),
        horizontalAlignment = Alignment.CenterHorizontally) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            if (start) Button(menu, "Chat history") { c.panel = Panel.HISTORY }
            else Button(WpIcons.chevronLeft, "Back") { c.back() }
            if (!start && view.short && c.panel != Panel.SOURCE) {
                WpText(c.topic.title, 26f, ink, Modifier.weight(1f).padding(start = 12.dp), book = true)
            } else Spacer(Modifier.weight(1f))
            ModelPill(c)
        }
        val body = Modifier.weight(1f).widthIn(max = 680.dp).fillMaxWidth()
        if (start) Welcome(c, body) else Transcript(c, body)
        if (!start && !view.short) {
            Row(Modifier.widthIn(max = 680.dp).fillMaxWidth().action("Reading context") { c.panel = Panel.SCOPE }
                .padding(horizontal = 6.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                Cover(24)
                WpText("$BOOK · " + c.scope, 13f, dim, Modifier.weight(1f, fill = false))
                WpIconView(WpIcons.chevronDown, 14f, dim)
            }
        }
        Composer(c)
        if (start && !view.short) Tabs(c)
        else if (!view.short) Spacer(Modifier.height(10.dp))
    }
}

@Composable
private fun Welcome(c: Conversation, modifier: Modifier) {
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
            Link(WpIcons.history, "Catch me up", initial = true) { c.open(Topic.RECAP) }
        }
    }
    Box(modifier, contentAlignment = Alignment.Center) {
        if (short) Row(verticalAlignment = Alignment.CenterVertically) { cover(); heading() }
        else Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = 62.dp),
            horizontalAlignment = Alignment.CenterHorizontally) { cover(); heading() }
    }
}

@Composable
private fun Tabs(c: Conversation) {
    Row(Modifier.widthIn(max = 440.dp).fillMaxWidth().padding(top = 14.dp), horizontalArrangement = Arrangement.SpaceBetween) {
        listOf(WpIcons.house to Panel.HOME, WpIcons.library to Panel.LIBRARY,
            WpIcons.messageCircle to Panel.HISTORY, WpIcons.notebookPen to Panel.NOTE).forEach { (icon, page) ->
            val selected = page == Panel.HISTORY
            val color = if (selected) ink else dim
            val shape = RoundedCornerShape(18.dp)
            Column(Modifier.width(70.dp).action(page.title, shape) { c.panel = page }
                .background(if (selected) tile else Color.Transparent).padding(vertical = 7.dp),
                horizontalAlignment = Alignment.CenterHorizontally) {
                WpIconView(icon, 21f, color)
                Spacer(Modifier.height(3.dp))
                WpText(page.title, 11f, color)
            }
        }
    }
}

@Composable
internal fun ModelPill(c: Conversation) {
    Row(Modifier.height(44.dp).action("Choose model") { c.panel = Panel.MODEL }.glass().padding(horizontal = 15.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText(models[c.model].first, 15f, ink)
        WpIconView(WpIcons.chevronDown, 17f, ink)
    }
}

@Composable
internal fun Composer(c: Conversation) {
    val hint = if (c.surface == Surface.ASK) "Ask about this book" else "Ask a follow-up"
    val shape = RoundedCornerShape(28.dp)
    Column(Modifier.widthIn(max = if (view.split) 716.dp else 680.dp).fillMaxWidth().onGloballyPositioned { c.composer = it.positionInRoot() }
        .glass(shape).padding(5.dp)) {
        if (c.context.isNotEmpty()) Row(Modifier.padding(start = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpIconView(WpIcons.textQuote, 18f, gold)
            WpText(c.context, 14f, dim, Modifier.weight(1f).padding(start = 8.dp), maxLines = 2)
            Button(WpIcons.x, "Remove context", flat = true, glyph = 17) { c.context = "" }
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            val stacked = view.split
            if (!stacked) Button(WpIcons.plus, "Add context", flat = true, glyph = 24) { c.panel = Panel.ADD }
            BasicTextField(c.input, Modifier.weight(1f).padding(if (view.split) 15.dp else 6.dp)
                .onPreviewKeyEvent {
                    if (it.key == Key.Enter && !it.isShiftPressed && it.type == KeyEventType.KeyDown) {
                        c.send()
                        true
                    } else false
                }, lineLimits = if (view.short) TextFieldLineLimits.SingleLine else TextFieldLineLimits.MultiLine(maxHeightInLines = 3),
                textStyle = TextStyle(ink, 16.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
                decorator = { field ->
                    Box { if (c.draft.isEmpty()) WpText(hint, if (view.w <= 360) 14f else 16f, dim)
                        field() }
                })
            if (!stacked) SendControls(c)
        }
        if (view.split) Spacer(Modifier.height(6.dp))
        if (view.split) Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Button(WpIcons.plus, "Add context", flat = true, glyph = 22) { c.panel = Panel.ADD }
            Row(Modifier.action("Choose model") { c.panel = Panel.MODEL }.padding(10.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                WpText(models[c.model].first, 15f, wp.colors.text2)
                WpIconView(WpIcons.chevronDown, 15f, dim)
            }
            Spacer(Modifier.weight(1f))
            SendControls(c)
        }
    }
}

@Composable
private fun SendControls(c: Conversation) {
    if (c.draft.isBlank()) {
        Button(WpIcons.mic, "Sample dictation", flat = true) { c.draft = Topic.KEY.prompt }
        Button(WpIcons.audioLines, "Start voice", solid = true, size = 38) {
            c.talk()
        }
    } else Button(WpIcons.arrowUp, "Send", solid = true, size = 38) { c.send() }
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
internal fun Transcript(c: Conversation, modifier: Modifier) {
    val scroll = rememberScrollState()
    LaunchedEffect(c.turns.size, c.topic) {
        if (c.turns.isNotEmpty()) scroll.animateScrollTo(scroll.maxValue) else scroll.scrollTo(0)
    }
    val size = if (view.split) 19f else 17f
    Column(modifier.verticalScroll(scroll).padding(top = if (view.short) 12.dp else 34.dp, bottom = 20.dp)) {
        val turns = c.turns.toList()
        if (c.fromReader) {
            WpText(PASSAGE, 20f, wp.colors.reading, Modifier.background(gold.copy(.10f), RoundedCornerShape(14.dp))
                .padding(14.dp), book = true, lineHeight = 1.28f)
            Spacer(Modifier.height(16.dp))
        }
        Question(c.question ?: c.topic.prompt)
        Spacer(Modifier.height(24.dp))
        WpText(c.topic.answer, size, ink, lineHeight = 1.5f)
        if (c.topic == Topic.QUIZ) {
            answers.forEachIndexed { i, answer ->
                val shape = RoundedCornerShape(16.dp)
                WpText(answer, 17f, if (c.choice == i) gold else ink, Modifier.padding(top = 8.dp)
                    .fillMaxWidth().action(answer, shape, initial = i == 0) { c.choice = i }.background(tile).padding(15.dp))
            }
            if (c.choice >= 0) WpText(quizFeedback(c.choice), 16f, gold, Modifier.padding(top = 16.dp))
        }
        if (c.topic != Topic.QUIZ || c.choice >= 0) {
            Spacer(Modifier.height(12.dp))
            SourceLink(c, initial = c.topic != Topic.QUIZ)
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
            Spacer(Modifier.height(22.dp))
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                Save(c)
                if (c.topic != Topic.QUIZ) Link(WpIcons.lightbulb, "Quiz me", false) { c.open(Topic.QUIZ) }
            }
        }
        turns.forEach { turn ->
            Spacer(Modifier.height(26.dp))
            Question(turn)
            WpText("The bell rang an hour before Mara arrived. That’s how she knows Jory chose to stay.",
                size, ink, Modifier.padding(top = 20.dp), lineHeight = 1.5f)
        }
    }
}
