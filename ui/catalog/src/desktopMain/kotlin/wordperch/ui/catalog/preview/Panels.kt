package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*

@Composable
internal fun Overlay(c: Conversation, panel: Panel) {
    val history = panel == Panel.HISTORY
    val modal = view.split || view.short
    val picker = !c.journey.inAsk && view.split && view.h - view.top - view.bottom >= 640 && c.surface != Surface.VOICE &&
        panel in listOf(Panel.MODEL, Panel.ALL, Panel.EFFORT)
    val add = panel == Panel.ADD && !view.short && !wp.isTv
    val position = when {
        add -> Alignment.BottomStart
        picker -> Alignment.BottomStart
        history -> Alignment.CenterStart
        modal -> Alignment.Center
        else -> Alignment.BottomCenter
    }
    val frame = when {
        add -> with(LocalDensity.current) {
            val anchor = c.composer - c.origin
            Modifier.padding(start = anchor.x.toDp().coerceIn(12.dp, (view.w - 312).dp),
                bottom = (view.h.dp - anchor.y.toDp() + 10.dp).coerceIn(12.dp, (view.h - view.top - 400).dp)).width(300.dp)
        }
        picker -> with(LocalDensity.current) {
            val anchor = c.composer - c.origin
            Modifier.padding(start = (anchor.x.toDp() + 40.dp).coerceIn(10.dp, (view.w - 408).dp),
                bottom = (view.h.dp - anchor.y.toDp() + 10.dp).coerceIn(14.dp, (view.h - 620).dp))
                .width(392.dp).heightIn(max = 680.dp)
        }
        history -> Modifier.widthIn(max = 350.dp).fillMaxWidth(.90f).fillMaxHeight()
        modal -> Modifier.width(490.dp).heightIn(max = minOf(760,view.h-view.top-view.bottom-20).dp)
        else -> Modifier.fillMaxWidth().heightIn(max = (view.h - view.top - 10).dp)
    }
    val shape = when {
        history -> RoundedCornerShape(topEnd = 30.dp, bottomEnd = 30.dp)
        modal || add -> RoundedCornerShape(26.dp)
        else -> RoundedCornerShape(topStart = 30.dp, topEnd = 30.dp)
    }
    val entry = remember { FocusRequester() }
    LaunchedEffect(panel) { entry.requestFocus() }
    Box(Modifier.fillMaxSize(), contentAlignment = position) {
        Box(Modifier.fillMaxSize().background(Color.Black.copy(if (picker || add) .35f else .77f)).pointerInput(panel) {
            detectTapGestures { c.panel = null }
        })
        Box(frame.focusRequester(entry).focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
            .pullToDismiss(if (!modal) ({ c.panel = null }) else null)
            .clip(shape).background(sheet).pointerInput(Unit) { detectTapGestures {} }
            .padding(top = if (history) view.top.dp else 0.dp, bottom = if ((!modal || history) && !add) view.bottom.dp else 0.dp)) {
            when {
                panel == Panel.SCOPE && c.journey.inAsk && !c.lab.visible -> AskBookPicker(c)
                history -> if (c.journey.inAsk) AskHistory(c, Modifier.width(340.dp)) else History(c)
                add -> Box(Modifier.verticalScroll(rememberScrollState())) { AddContext(c) }
                else -> PanelContent(c, panel)
            }
        }
    }
}

@Composable
internal fun Handle() {
    Spacer(Modifier.padding(top = 8.dp, bottom = 4.dp).width(50.dp).height(5.dp).background(dim.copy(.46f), pill))
}

@Composable
internal fun PanelContent(c: Conversation, panel: Panel) {
    val sub = panel == Panel.ALL || panel == Panel.EFFORT
    val foot = when {
        view.short -> 10.dp
        !view.split && panel == Panel.MODEL -> 76.dp
        else -> 26.dp
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        if (!view.split && !view.short) Handle()
        Row(Modifier.fillMaxWidth().height(if (view.short) 54.dp else 72.dp),
            verticalAlignment = Alignment.CenterVertically) {
            Button(if (sub) WpIcons.chevronLeft else WpIcons.x, if (sub) "Back to models" else "Close", initial = true) { c.back() }
            Box(Modifier.weight(1f), Alignment.Center) { WpText(panel.title, 20f, ink, weight = FontWeight.SemiBold) }
            Spacer(Modifier.width(44.dp))
        }
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState())
            .padding(top = if (view.short) 0.dp else 8.dp, bottom = foot),
            verticalArrangement = Arrangement.spacedBy(if (view.short) 6.dp else 16.dp)) {
            when (panel) {
                Panel.MODEL, Panel.ALL -> Models(c, panel == Panel.ALL)
                Panel.EFFORT -> Group {
                    listOf("Low", "Medium", "High").forEach { level ->
                        Option(level, selected = c.effort == level) { c.effort = level; c.panel = Panel.MODEL }
                    }
                }
                Panel.SCOPE -> Group {
                    listOf("No book" to "Ask a general question", "Through Chapter 7" to "Avoid spoilers beyond my place", "This passage only" to "Leave out notes and history",
                        "Entire book" to "May include spoilers").forEach { (name, detail) ->
                        Option(name, detail, selected = c.scope == name) { c.scope = name; c.panel = null }
                    }
                }
                Panel.SOURCE -> Column(Modifier.padding(12.dp)) {
                    SourceText(c)
                    Link(WpIcons.bookOpen, "Open in reader") {
                        c.sourceReturn = c.surface
                        c.readingSource = true
                        c.panel = null
                        c.surface = Surface.READING
                    }
                }
                Panel.VOICE -> Group {
                    Option("Show transcript", selected = c.showText) { c.showText = !c.showText }
                    Option("Model", value = models[c.model].first) { c.panel = Panel.MODEL }
                    Option("Reading context", value = c.scope) { c.panel = Panel.SCOPE }
                }
                Panel.CHAT_MENU -> PhoneChatOptions(c)
                Panel.FILTERS -> PhoneChatFilters(c)
                Panel.ADD -> AddContext(c)
                Panel.NOTE -> {
                    WpText(BOOK, 26f, ink, book = true)
                    c.saved.forEach { topic ->
                        WpText(topic.title, 16f, gold)
                        WpText(topic.answer, 19f, ink, book = true, lineHeight = 1.4f)
                    }
                    WpText("Chapter 3", 16f, gold)
                    WpText(NOTE, 21f, ink, book = true, italic = true)
                    Link(WpIcons.penLine, "Open document") { c.visit(Place.EDITOR) }
                    Link(WpIcons.messageCircle, "Discuss this note") { c.open(Topic.KEY); c.context = NOTE }
                }
                Panel.HOME, Panel.LIBRARY -> {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(18.dp)) {
                        Cover(78)
                        Column {
                            WpText(BOOK, 24f, ink, book = true)
                            WpText("Chapter 7", 16f, dim)
                        }
                    }
                    Link(WpIcons.bookOpen, "Continue reading") { c.open(); c.surface = Surface.READING }
                    Link(WpIcons.messageCircle, "Ask about this book") { c.open() }
                }
                Panel.HISTORY -> Unit // History has its own drawer.
            }
        }
    }
}

@Composable
private fun Models(c: Conversation, all: Boolean) {
    val filter = rememberTextFieldState()
    if (all) Search(filter, "Find a model or provider")
    val matching = models.indices.filter { i ->
        val (name, detail) = models[i]
        (all || i < 3 || i == c.model) && "$name $detail".contains(filter.text, ignoreCase = true)
    }
    if (matching.isEmpty()) WpText("No matching models", 16f, dim, Modifier.padding(12.dp))
    else Group {
        matching.forEach { i ->
            val (name, detail) = models[i]
            Option(name, detail, icon=if(detail.startsWith("Claude")) ProviderIcons.claude else ProviderIcons.openai, selected = c.model == i) {
                c.model = i
                c.panel = null
            }
        }
    }
    if (!all) Group {
        if (c.model != 2 && c.model != 3) Option("Thinking",selected = !c.journey.enabled("quick")) { c.journey.toggle("quick") }
        if (!c.journey.enabled("quick") && c.model != 2 && c.model != 3) Option("Effort", value = c.effort) { c.panel = Panel.EFFORT }
        Option("All models", value = "") { c.panel = Panel.ALL }
    }
    val provider = models[c.model].second.substringBefore(" ·")
    WpText("Uses your $provider plan.", 15f, dim, Modifier.padding(start = 10.dp))
}

@Composable
internal fun Group(content: @Composable ColumnScope.() -> Unit) {
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(tile), content = content)
}

@Composable
internal fun Option(label: String, detail: String? = null, icon: WpIcon? = null,
                   value: String? = null, selected: Boolean = false, click: () -> Unit) {
    Row(Modifier.fillMaxWidth().heightIn(min = 44.dp).action(label, RoundedCornerShape(15.dp), click = click)
        .padding(horizontal = 18.dp, vertical = if (view.short) 6.dp else 15.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) WpIconView(icon, 22f, ink)
        Column(Modifier.weight(1f)) {
            WpText(label, 19f, ink)
            if (detail != null) WpText(detail, 15f, dim, Modifier.padding(top = 3.dp))
        }
        if (selected) WpIconView(WpIcons.check, 23f, gold)
        if (value != null) {
            WpText(value, 16f, dim)
            WpIconView(WpIcons.chevronRight, 18f, dim)
        }
    }
    Spacer(Modifier.fillMaxWidth().padding(start = 18.dp).height(1.dp).background(hairline))
}

@Composable
private fun History(c: Conversation) {
    val query = rememberTextFieldState()
    Column(Modifier.width(350.dp).fillMaxHeight().background(sheet)
        .verticalScroll(rememberScrollState()).padding(horizontal = 14.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            WpText("Chats", 28f, ink, Modifier.weight(1f).padding(start = 10.dp), book = true)
            Button(WpIcons.x, "Close history", initial = true) { c.panel = null }
        }
        Link(WpIcons.penLine, "New chat", accent = false) { c.open() }
        Search(query, "Search chats")
        if (query.text.isEmpty()) {
            WpText("Pinned", 14f, dim, Modifier.padding(top = 12.dp, start = 10.dp))
            Row(Modifier.fillMaxWidth().action("Discuss pinned book", RoundedCornerShape(14.dp)) { c.open() }
                .padding(10.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                Cover(32)
                Column {
                    WpText(BOOK, 16f, ink)
                    WpText("Chapter 7", 13f, dim)
                }
            }
        }
        WpText("Recent", 14f, dim, Modifier.padding(top = 18.dp, start = 10.dp))
        if (c.lab.parked) Link(WpIcons.messageCircle, "Continue book chat", false) { c.resumeDiscussion() }
        val matching = Topic.entries.filter { it.title.contains(query.text, ignoreCase = true) }
        if (matching.isEmpty()) WpText("No matching chats", 16f, dim, Modifier.padding(10.dp))
        matching.forEach { topic ->
            val shape = RoundedCornerShape(12.dp)
            WpText(topic.title, 16f, ink, Modifier.fillMaxWidth().action(topic.title, shape) { c.open(topic) }
                .background(if (c.surface == Surface.CHAT && c.topic == topic) tile else Color.Transparent).padding(12.dp))
        }
        Spacer(Modifier.weight(1f))
        Link(WpIcons.notebookPen, "Notebook", false) { c.panel = Panel.NOTE }
    }
}

@Composable
private fun Search(input: TextFieldState, hint: String) {
    Row(Modifier.fillMaxWidth().background(tile, pill).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        WpIconView(WpIcons.search, 18f, dim)
        BasicTextField(input, Modifier.weight(1f), lineLimits = TextFieldLineLimits.SingleLine,
            textStyle = TextStyle(ink, 16.sp, fontFamily = wp.ui), cursorBrush = SolidColor(gold),
            decorator = { field -> Box { if (input.text.isEmpty()) WpText(hint, 16f, dim); field() } })
    }
}

@Composable
private fun AddContext(c: Conversation) {
    if (c.journey.inAsk && !c.lab.visible) return AskAdd(c)
    Group {
        Option("Passage", "Chapter 7 · The crossing", WpIcons.textQuote) { c.context = PASSAGE; c.panel = null }
        Option("Note", "Chapter 3 · A promise", WpIcons.notebookPen) { c.context = NOTE; c.panel = null }
        Option("Book", BOOK, WpIcons.bookOpen) { c.context = BOOK; c.panel = null }
        Option("Explore", "Questions about this book", WpIcons.sparkles) {
            c.panel = null
            c.beginMessage()
            if (c.lab.visible) c.lab.tray = Tray.PROMPTS else c.visualQuestion("Show the relationships")
        }
        if (!c.lab.visible) Option("More context", icon = WpIcons.plus) { c.visit(Place.COMPOSE) }
    }
}
