package wordperch.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.client.ReaderNoteInput
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSkeleton
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap

/** Set when Ask sits beside the book (F-16): how to close it and how it's placed. */
internal class AskPaneHost(val close: () -> Unit, val mode: String, val setMode: (String) -> Unit, val canDock: Boolean)
internal val LocalAskPane = androidx.compose.runtime.compositionLocalOf<AskPaneHost?> { null }

/** The book a question is about: the one asked from, or else the one being read. */
internal class AskBook(val id: String, val title: String)

/**
 * Ask, as the prototype draws it: the question, the answer set like a page of the book, the
 * moments so far, and a way to ask again. Answers come from the server and use only the pages the
 * reader has read; the screen says how far that is.
 */
@Composable
internal fun AskScreen(model: AppModel, route: Route.Ask) {
    val book = rememberLoad(model.client, route.bookId) {
        if (route.bookId != null) AskBook(route.bookId, route.title)
        else model.loadHome().let { h -> h.featured?.takeIf { it.progressPercent > 0 } ?: h.reading.firstOrNull() }
            ?.let { AskBook(it.id, it.title) }
    }
    when (val state = book.state) {
        Load.Loading -> AskFrame(model, null, null) { AskLoading() }
        is Load.Failed -> AskFrame(model, null, null) {
            WpStateBlock(WpIcons.circleAlert, "Couldn't reach your server", state.message, primary = StateAction("Try again", book.retry))
        }
        is Load.Ready -> {
            val b = state.value
            if (b == null) AskFrame(model, null, null) {
                WpStateBlock(WpIcons.bookOpen, "Open a book to ask about it",
                    "Ask answers questions about the book you're reading, from the pages you've read.",
                    primary = StateAction("Go to your library", { model.tab("library") }, WpIcons.library))
            } else AskBookScreen(model, b, route.question)
        }
    }
}

@Composable
internal fun AskBookScreen(model: AppModel, book: AskBook, first: String?) {
    var question by remember(book.id) { mutableStateOf(first?.trim()?.ifBlank { null }) }
    var previous by remember(book.id) { mutableStateOf<String?>(null) }
    val answer = rememberLoad(model.client, book.id, question) {
        val q = question ?: return@rememberLoad null
        val c = model.client ?: error("No server")
        if (model.isTv) c.displayAsk(book.id, q, previous) else c.ask(book.id, q, previous)
    }
    fun ask(next: String) {
        val q = next.trim().take(300)
        if (q.length < 2) return
        previous = question
        question = q
    }
    val ready = (answer.state as? Load.Ready)?.value
    AskFrame(model, book.title.ifBlank { ready?.bookTitle.orEmpty() }, ready?.upTo, onAsk = ::ask, followUps = ready?.followUps.orEmpty(),
        prompt = if (question == null) "Ask about ${book.title.ifBlank { "this book" }}" else null) {
        when (val state = answer.state) {
            Load.Loading -> { if (question != null) AskQuestion(question!!); AskLoading() }
            is Load.Failed -> WpStateBlock(WpIcons.circleAlert, "Couldn't answer that", state.message,
                primary = StateAction("Try again", answer.retry))
            is Load.Ready -> {
                val a = state.value
                if (a == null) AskStart(model, book, ::ask)
                else AskAnswerView(model, book, a, ::ask)
            }
        }
    }
}

/** The page around an answer: the way out and what it's about at the top, a way to ask again below. */
@Composable
private fun AskFrame(
    model: AppModel, title: String?, upTo: Int?,
    onAsk: ((String) -> Unit)? = null, followUps: List<String> = emptyList(), prompt: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val pad = when { tv -> 90; phone -> 20; else -> 40 }
    val where = when {
        title.isNullOrBlank() -> if (upTo != null) "Up to Chapter $upTo" else ""
        upTo == null -> if (phone) title else "Asking about $title"
        phone -> "$title, up to Chapter $upTo"
        else -> "Asking about $title, up to Chapter $upTo"
    }
    Box(Modifier.fillMaxSize().background(c.canvas)) {
        Column(
            Modifier.fillMaxSize().verticalScroll(rememberScrollState())
                .padding(start = pad.dp, end = pad.dp, top = if (tv) 56.dp else 12.dp, bottom = if (tv) 56.dp else 120.dp),
            verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp),
        ) {
            val pane = LocalAskPane.current
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (!tv) CloseButton { pane?.close?.invoke() ?: model.back() }
                WpText(where, if (tv) 22f else 13f, c.text3, Modifier.weight(1f), maxLines = 1)
                // Beside the book, Ask can float over the page, dock beside it, or shrink to a bar.
                if (pane != null) {
                    if (pane.canDock) WpButton(if (pane.mode == "floating") "Dock" else "Float",
                        { pane.setMode(if (pane.mode == "floating") "docked" else "floating") }, kind = ButtonKind.DIMMED, compact = true)
                    WpButton("Minimize", { pane.setMode("bar") }, kind = ButtonKind.DIMMED, compact = true)
                }
            }
            content()
            // The TV has no field at the bottom: its follow-ups are the questions to try.
            if (tv && onAsk != null && followUps.isNotEmpty()) TryChips(followUps, onAsk)
        }
        if (!tv && onAsk != null) FollowUpBar(model, onAsk, followUps, prompt, Modifier.align(Alignment.BottomCenter))
    }
}

@Composable
private fun CloseButton(onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(
        Modifier.semantics { contentDescription = "Close" }.wpTap(i, onClick).size(40.dp).clip(CircleShape).background(c.glassControl),
        contentAlignment = Alignment.Center,
    ) { WpIconView(WpIcons.x, 18f, c.text1) }
}

@Composable
private fun AskQuestion(question: String) {
    val tv = wp.isTv
    WpText(question, if (tv) 30f else if (wp.isPhone) 19f else 21f, wp.colors.text2, book = true, lineHeight = 1.3f)
}

@Composable
private fun AskLoading() {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        WpText("Reading the pages you've read…", if (wp.isTv) 22f else 14f, wp.colors.text3)
        WpSkeleton(Modifier.width(220.dp).height(34.dp))
        WpSkeleton(Modifier.fillMaxWidth(0.7f).height(16.dp))
        WpSkeleton(Modifier.fillMaxWidth(0.55f).height(16.dp))
        WpSkeleton(Modifier.fillMaxWidth(0.6f).height(16.dp))
    }
}

@Composable
private fun AskStart(model: AppModel, book: AskBook, onAsk: (String) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val title = book.title.ifBlank { "this book" }
    WpText("Ask about $title", if (tv) 52f else 30f, c.text1, Modifier.semantics { heading() }, book = true)
    WpText("Ask about a character, a place, or something that happened. Answers use only the pages you've read, so nothing ahead is spoiled.",
        if (tv) 24f else 15f, c.text2, lineHeight = 1.4f)
    // Built views to start from, and the parts pinned here before.
    TryChips(listOf("Who are the characters so far?", "Make me a glossary", "Chapter by chapter", "Quiz me", "My notes"), onAsk)
    if (!tv) {
        val pins = remember(book.id) { PinnedParts(model.platform.store, book.id) }
        if (pins.parts.isNotEmpty()) {
            WpText("Pinned", 14f, c.text1, Modifier.padding(top = 8.dp).semantics { heading() }, weight = FontWeight.SemiBold)
            PinnedWorkspace(pins)
        }
    }
}

@Composable
private fun AskAnswerView(model: AppModel, book: AskBook, a: AskAnswer, onAsk: (String) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val wide = !wp.isPhone
    AskQuestion(a.question)
    // A built view carries its own title; the big one is for a written answer.
    val partsOnly = a.parts.isNotEmpty() && (a.empty != null || (a.facts.isEmpty() && a.moments.isEmpty()))
    if (!partsOnly) WpText(a.title, if (tv) 64f else if (wide) 44f else 30f, c.text1, Modifier.semantics { heading() }, book = true, maxLines = 2)
    // Built views come first when the question asked for one.
    if (a.parts.isNotEmpty()) {
        val pins = if (tv) null else remember(book.id) { PinnedParts(model.platform.store, book.id) }
        AskParts(a.parts, pins, if (tv) null else onAsk)
        if (a.empty != null || (a.facts.isEmpty() && a.moments.isEmpty())) return
    }
    if (a.empty != null) {
        WpText(a.empty!!, if (tv) 24f else 16f, c.text2, lineHeight = 1.4f)
        return
    }
    if (wide) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(if (tv) 48.dp else 32.dp)) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) { AnswerFacts(a) }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Moments(model, book, a)
                a.note?.let { NoteBlock(it.chapter, it.body) }
            }
        }
    } else {
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { AnswerFacts(a) }
        Moments(model, book, a)
    }
    AnswerActions(model, book, a)
    Sources(a)
}

@Composable
private fun AnswerFacts(a: AskAnswer) {
    val c = wp.colors
    val size = if (wp.isTv) 26f else 16f
    a.subtitle?.let { WpText(it, size, c.text1, weight = FontWeight.SemiBold) }
    for (f in a.facts) WpText(f, size, c.text1, lineHeight = 1.4f)
    a.because?.let { WpText(it, if (wp.isTv) 26f else 17f, c.text2, Modifier.padding(top = 4.dp), book = true, italic = true, lineHeight = 1.45f) }
    // Without a model the answer is the book's own lines, chapter by chapter.
    if (!a.written && a.facts.isEmpty()) WpText("From the book's own words. Set up a reading model on your server for written answers.",
        if (wp.isTv) 20f else 13f, c.text3, lineHeight = 1.4f)
}

@Composable
private fun Moments(model: AppModel, book: AskBook, a: AskAnswer) {
    if (a.moments.isEmpty()) return
    val c = wp.colors
    val tv = wp.isTv
    WpText(a.momentsLabel, if (tv) 22f else 14f, c.text1, Modifier.padding(top = 6.dp).semantics { heading() }, weight = FontWeight.SemiBold)
    for (m in a.moments) {
        val i = rememberInteraction()
        val lit = tv && i.focused
        Row(
            Modifier.fillMaxWidth().wpTap(i, { readAt(model, book, m) }, role = Role.Button).clip(RoundedCornerShape(10.dp))
                .background(if (lit) c.primary else Color.Transparent).padding(vertical = if (tv) 8.dp else 4.dp, horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp),
        ) {
            val ink = if (lit) c.textOnPrimary else c.text1
            Box(Modifier.size(if (tv) 8.dp else 5.dp).clip(CircleShape).background(ink))
            WpText("Ch ${m.chapter}", if (tv) 20f else 13f, if (lit) c.textOnPrimary else c.text3, Modifier.width(if (tv) 56.dp else 36.dp))
            WpText(m.label, if (tv) 24f else 15f, ink, maxLines = 2)
        }
    }
}

@Composable
private fun NoteBlock(chapter: Int?, body: String) {
    val c = wp.colors
    val tv = wp.isTv
    Row(Modifier.padding(top = 8.dp).height(IntrinsicSize.Min)) {
        Box(Modifier.width(2.dp).fillMaxHeight().background(c.text3.copy(alpha = 0.6f)))
        Column(Modifier.padding(start = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            WpText(chapter?.let { "Your note, Chapter $it" } ?: "Your note", if (tv) 20f else 13f, c.text3)
            WpText(body, if (tv) 22f else 15f, c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.4f)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AnswerActions(model: AppModel, book: AskBook, a: AskAnswer) {
    val last = a.moments.lastOrNull() ?: return
    val scope = rememberCoroutineScope()
    var saved by remember(a) { mutableStateOf<String?>(null) }
    val lastLabel = when {
        a.momentsLabel.startsWith("His") -> "Read his last scene"
        a.momentsLabel.startsWith("Her") -> "Read her last scene"
        wp.isPhone -> "Last scene"
        else -> "Read the last scene"
    }
    FlowRow(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // A TV has no notebook of its own to write to; it reads the reader's notes but doesn't keep new ones.
        if (!model.isTv) WpButton(saved ?: "Save to notebook", {
            if (saved != null) return@WpButton
            scope.launch {
                saved = try {
                    val c = model.client ?: error("No server")
                    val body = buildString {
                        append("Asked: ${a.question}\n\n${a.title}")
                        a.subtitle?.let { append(", $it") }
                        a.because?.let { append("\n$it") }
                        a.facts.forEach { append("\n· $it") }
                    }
                    c.addNote(book.id, ReaderNoteInput(last.href, last.start, last.end, last.quote.removeSuffix("…"), body))
                    "Saved to notebook"
                } catch (e: Throwable) { null }
            }
        }, icon = if (saved != null) WpIcons.check else WpIcons.bookmark)
        WpButton(lastLabel, { readAt(model, book, last) }, kind = if (model.isTv) ButtonKind.PRIMARY else ButtonKind.SECONDARY, icon = WpIcons.bookOpen)
    }
}

@Composable
private fun Sources(a: AskAnswer) {
    if (a.chapters.isEmpty()) return
    val chapters = a.chapters.joinToString(", ")
    val from = "From Chapter${if (a.chapters.size == 1) "" else "s"} $chapters${if (a.usedNote) " and your note" else ""}"
    WpText(from, if (wp.isTv) 20f else 13f, wp.colors.text3)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TryChips(followUps: List<String>, onAsk: (String) -> Unit) {
    FlowRow(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
        itemVerticalAlignment = Alignment.CenterVertically) {
        WpText("Try:", 22f, wp.colors.text3)
        for (f in followUps) WpChip(f, false, { onAsk(f) })
    }
}

/** The field at the foot of Ask: type a follow-up, or use the microphone where the device can hear. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FollowUpBar(model: AppModel, onAsk: (String) -> Unit, followUps: List<String>, prompt: String?, modifier: Modifier) {
    val c = wp.colors
    val field = rememberTextFieldState()
    val typing = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    val phone = wp.isPhone
    Column(
        modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Brush.verticalGradient(
            0f to c.canvas.copy(alpha = 0f), 0.35f to c.canvas.copy(alpha = 0.95f), 1f to c.canvas)).padding(start = 16.dp, end = 16.dp, top = 24.dp, bottom = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        if (!phone && followUps.isNotEmpty()) FlowRow(Modifier.widthIn(max = 720.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (f in followUps) WpChip(f, false, { onAsk(f) })
        }
        Row(Modifier.widthIn(max = 720.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpField(field, prompt ?: if (phone) "Ask a follow-up" else "Ask a follow-up, or use the mic to talk", Modifier.weight(1f).focusRequester(typing), icon = null,
                onDone = { val q = field.text.toString(); field.clearText(); onAsk(q) }, height = 56.dp, radius = 28.dp,
                // With a keyboard at hand (the web), typing goes straight into the question.
                autoFocus = wp.device == wordperch.ui.tokens.Device.WEB)
            // Where the device can't listen, the mic opens the keyboard, whose own dictation key can.
            val i = rememberInteraction()
            Box(
                Modifier.semantics { contentDescription = "Ask by voice" }
                    .wpTap(i, {
                        if (model.platform.canListen) scope.launch { model.platform.listen()?.let(onAsk) }
                        else runCatching { typing.requestFocus() }
                    }).size(56.dp).clip(CircleShape).background(c.glassNav),
                contentAlignment = Alignment.Center,
            ) { WpIconView(WpIcons.mic, 22f, c.text1) }
        }
    }
}

private fun readAt(model: AppModel, book: AskBook, m: AskMoment) {
    model.open(Route.Reader(book.id, book.title, "${m.href}#${m.start}"))
}
