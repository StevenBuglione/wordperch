package wordperch.ui.screens.ai

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.platform.testTag
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.launch
import wordperch.study.AiContext
import wordperch.study.AiMessage
import wordperch.study.AiModelChoice
import wordperch.study.AiModels
import wordperch.study.AiPart
import wordperch.study.AiRole
import wordperch.study.AiTask
import wordperch.study.AiTaskStatus
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Route
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_any_free_model
import wordperch.ui.screens.resources.ai_ask_about_book
import wordperch.ui.screens.resources.ai_ask_again
import wordperch.ui.screens.resources.ai_connect_another
import wordperch.ui.screens.resources.ai_copied
import wordperch.ui.screens.resources.ai_copy_answer
import wordperch.ui.screens.resources.ai_empty_any
import wordperch.ui.screens.resources.ai_empty_any_note
import wordperch.ui.screens.resources.ai_empty_book_note
import wordperch.ui.screens.resources.ai_feature_explain
import wordperch.ui.screens.resources.ai_model_chip_description
import wordperch.ui.screens.resources.ai_model_sheet_title
import wordperch.ui.screens.resources.ai_open_full_screen
import wordperch.ui.screens.resources.ai_placeholder_any
import wordperch.ui.screens.resources.ai_placeholder_explain
import wordperch.ui.screens.resources.ai_placeholder_follow_up
import wordperch.ui.screens.resources.ai_placeholder_recap
import wordperch.ui.screens.resources.ai_placeholder_study
import wordperch.ui.screens.resources.ai_placeholder_words
import wordperch.ui.screens.resources.ai_remove_context
import wordperch.ui.screens.resources.ai_selected_passage
import wordperch.ui.screens.resources.ai_send
import wordperch.ui.screens.resources.ai_send_busy
import wordperch.ui.screens.resources.ai_send_no_model
import wordperch.ui.screens.resources.ai_send_refused
import wordperch.ui.screens.resources.ai_send_unreachable
import wordperch.ui.screens.resources.ai_send_unsupported
import wordperch.ui.screens.resources.ai_starting
import wordperch.ui.screens.resources.ai_stop
import wordperch.ui.screens.resources.ai_stopped_nothing_more
import wordperch.ui.screens.resources.common_back
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.study_minimize

/** What a new chat is about before its first question: the preset, and the book up to where the reader is. */
internal class ChatStart(val mode: String, val book: String?, val bookTitle: String?, val upToChapter: Int?)

/**
 * One conversation (#211), the way ChatGPT and Claude draw one: the reader's turns on the right, answers set as text
 * with their steps above and where they went below, and a composer at the foot that holds the book, the model and
 * Stop. Every AI feature opens one of these; the reader half sheet shows the same screen over the page.
 */
@Composable
internal fun ChatScreen(model: AppModel, route: Route.Chat) {
    val chats = model.aiChats ?: return
    val start = remember(route) { ChatStart(route.mode, route.book, route.bookTitle.ifBlank { null }, route.upTo) }
    ChatConversation(model, chats, route.thread, start, header = true, first = route.question, expanded = route.expanded)
}

@Composable
internal fun ChatConversation(
    model: AppModel, chats: AiChats, initial: String?, start: ChatStart, header: Boolean, first: String? = null,
    /** A quote the reader selected, shown above the first question and sent with it. */
    selection: AiContext? = null,
    top: (@Composable (title: String) -> Unit)? = null,
    /** The chat's thread, once its first question made one. */
    onThread: (String) -> Unit = {},
    /** Opened full screen from the chat beside the page: Done returns to the page. */
    expanded: Boolean = false,
) {
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    var threadId by remember(initial) { mutableStateOf(initial) }
    val threads by chats.threads.collectAsState()
    val thread = threads.firstOrNull { it.id == threadId }
    val messages by remember(threadId) { threadId?.let { chats.messages(it) } ?: MutableStateFlow(emptyList()) }.collectAsState()
    val tasks by remember(model.aiActivity) { model.aiActivity?.tasks ?: MutableStateFlow(emptyList()) }.collectAsState()
    val byId = remember(tasks) { tasks.associateBy { it.id } }
    val models by chats.models.collectAsState()
    val mode = thread?.mode ?: start.mode
    var picked by remember(threadId) { mutableStateOf<AiModelChoice?>(null) }
    val choice = picked ?: thread?.choice ?: models.defaults[mode]
    var picking by remember { mutableStateOf(false) }
    var connecting by remember { mutableStateOf(false) }
    // The free-model notice comes before the first answer from a free model; this is what waits on it.
    var afterNotice by remember { mutableStateOf<(() -> Unit)?>(null) }
    // The server's own record of the free models' terms (#207) decides, so one agreement holds on every device.
    fun freeFirst(next: AiModelChoice?, then: () -> Unit) {
        if (models.resolve(next)?.first?.free != true) { then(); return }
        scope.launch { if (model.freeTermsAccepted()) then() else afterNotice = then }
    }
    var bookChip by remember(threadId) { mutableStateOf(true) }
    val live = thread?.liveTask
    val liveTask = live?.let(byId::get)
    var now by remember { mutableLongStateOf(epochMillis()) }
    LaunchedEffect(live) { while (live != null) { now = epochMillis(); delay(1000) } }
    val context = buildList {
        val title = thread?.bookTitle ?: start.bookTitle
        val book = thread?.book ?: start.book
        // A reopened chat keeps the reach its last question had, unless the reader has read further since.
        val upTo = start.upToChapter ?: messages.lastOrNull { m -> m.context.any { it.kind == "book" } }?.context?.firstOrNull { it.kind == "book" }?.upToChapter
        if (bookChip && book != null && title != null) add(AiContext("book", bookScope(title, upTo, tv), book, upTo))
        if (messages.isEmpty() && selection != null) add(selection)
    }
    // The keyboard goes as ChatGPT's and Messages' does (#211): on Send, and on any touch in the conversation, so the
    // answer has the whole screen.
    val dismiss = rememberKeyboardDismissal()
    fun send(text: String) {
        val q = text.trim()
        if (q.length < 2 || live != null) return
        dismiss()
        freeFirst(choice) { scope.launch {
            try {
                val id = threadId ?: chats.create(mode, start.book, start.bookTitle, choice).id.also { threadId = it; onThread(it) }
                chats.send(id, q, context, picked)
                picked = null
            } catch (e: CancellationException) { throw e }
            catch (e: wordperch.client.ApiException) { model.notice = sendRefusal(e.code); if (e.code == "ai_model_required" && !tv) connecting = true }
            catch (_: Throwable) { model.notice = tr(Res.string.ai_send_unreachable) }
        } }
    }
    var asked by remember(initial) { mutableStateOf(false) }
    LaunchedEffect(first) { if (!asked && first != null && initial == null) { asked = true; send(first) } }
    val stop = live?.let { id -> { scope.launch { runCatching { model.aiActivity?.cancel(id) } }; Unit } }
    val followUps = if (live == null) messages.lastOrNull { it.role == AiRole.ASSISTANT }?.parts
        ?.filterIsInstance<AiPart.FollowUps>()?.firstOrNull()?.items.orEmpty() else emptyList()
    val title = thread?.title ?: modeLabel(mode)
    // The TV keeps the overscan margin every TV screen keeps; the conversation itself stays a readable column.
    Column(Modifier.fillMaxSize().background(wp.colors.canvas)
        .then(if (tv && header) Modifier.padding(horizontal = 90.dp, vertical = 40.dp) else Modifier)) {
        if (top != null) top(title)
        else if (header) ChatHeader(model, title, expanded)
        val list = rememberLazyListState()
        LaunchedEffect(messages.size, live) { if (messages.isNotEmpty()) list.animateScrollToItem(messages.size + 1) }
        LazyColumn(Modifier.weight(1f).fillMaxWidth().testTag(CONVERSATION_TAG).dismissesKeyboard(dismiss), state = list,
            horizontalAlignment = Alignment.CenterHorizontally,
            contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = if (tv) 0.dp else 20.dp, vertical = 12.dp),
            verticalArrangement = Arrangement.spacedBy(if (tv) 28.dp else 18.dp)) {
            if (messages.isEmpty() && live == null) item { EmptyChat(mode, start.bookTitle, selection) }
            for ((index, m) in messages.withIndex()) item(m.id) {
                Box(Modifier.widthIn(max = 760.dp).fillMaxWidth()) {
                    if (m.role == AiRole.READER) ReaderTurn(m)
                    else AssistantTurn(model, m, m.task?.let(byId::get), now,
                        followUps = if (!tv && index == messages.lastIndex) followUps else emptyList(), onFollowUp = ::send,
                        // Retry asks the question before this answer again, while nothing else is being written.
                        onRetry = messages.getOrNull(index - 1)?.takeIf { it.role == AiRole.READER && live == null }
                            ?.parts?.filterIsInstance<AiPart.Text>()?.firstOrNull()?.text?.let { q -> { send(q) } })
                }
            }
            if (live != null) item("live") {
                Box(Modifier.widthIn(max = 760.dp).fillMaxWidth()) { PendingTurn(model, live, liveTask, now) }
            }
        }
        // On a TV the follow-ups wait above the composer, lined up with the answer they follow.
        if (tv && followUps.isNotEmpty()) Box(Modifier.fillMaxWidth().padding(bottom = 16.dp), contentAlignment = Alignment.Center) {
            // The chips start at the answer's left edge and may run past its right one rather than cut a question short.
            Box(Modifier.widthIn(max = 760.dp).fillMaxWidth()) {
                Row(Modifier.wrapContentWidth(Alignment.Start, unbounded = true), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                    for (f in followUps.take(3)) FollowUp(f) { send(f) }
                }
            }
        }
        Composer(
            context = context.filter { it.kind == "book" }, removeBook = { bookChip = false },
            chip = models.chipLabel(choice), onChip = { picking = true },
            running = live != null, onStop = stop, onSend = ::send,
            placeholder = if (messages.isEmpty()) placeholderFor(mode, start.bookTitle) else stringResource(Res.string.ai_placeholder_follow_up),
        )
    }
    if (picking) ModelSheet(models, choice, onClose = { picking = false }, onConnect = { picking = false; connecting = true }) { next ->
        picking = false
        freeFirst(next) {
            picked = next
            threadId?.let { id -> scope.launch { runCatching { chats.choose(id, next) } } }
        }
    }
    if (connecting) ProviderPicker(model) { connecting = false }
    afterNotice?.let { then ->
        FreeModelNotice(model, onAccepted = { afterNotice = null; then() }, onCancel = { afterNotice = null })
    }
}

internal const val CONVERSATION_TAG = "chat-conversation"
internal const val COMPOSER_TAG = "chat-composer"

/** Hides the keyboard and lets go of the field, so a phone's conversation reclaims the screen at once. */
@Composable
internal fun rememberKeyboardDismissal(): () -> Unit {
    val focus = androidx.compose.ui.platform.LocalFocusManager.current
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    return remember(focus, keyboard) { { keyboard?.hide(); focus.clearFocus(force = true) } }
}

/**
 * Any touch in the conversation, a tap or the start of a scroll, puts the keyboard away, as Messages and ChatGPT do. It
 * only watches: the touch still scrolls, and a tap still reaches what it lands on.
 */
internal fun Modifier.dismissesKeyboard(dismiss: () -> Unit): Modifier = pointerInput(dismiss) {
    awaitEachGesture {
        awaitFirstDown(requireUnconsumed = false, pass = androidx.compose.ui.input.pointer.PointerEventPass.Initial)
        dismiss()
    }
}

/** Why the server didn't take a question, in the reader's words. Nothing was sent in any of them. */
internal fun sendRefusal(code: String): String = tr(when (code) {
    "ai_model_required" -> Res.string.ai_send_no_model
    "ai_thread_busy" -> Res.string.ai_send_busy
    "ai_thread_mode_unsupported" -> Res.string.ai_send_unsupported
    else -> Res.string.ai_send_refused
})

@Composable
private fun placeholderFor(mode: String, book: String?): String = when (mode) {
    "explain" -> stringResource(Res.string.ai_placeholder_explain)
    "words" -> stringResource(Res.string.ai_placeholder_words)
    "recap" -> stringResource(Res.string.ai_placeholder_recap)
    "study" -> stringResource(Res.string.ai_placeholder_study)
    else -> if (book != null) stringResource(Res.string.ai_ask_about_book, book) else stringResource(Res.string.ai_placeholder_any)
}

@Composable
private fun ChatHeader(model: AppModel, title: String, expanded: Boolean) {
    val c = wp.colors
    val tv = wp.isTv
    // One way out: a saved chat goes back to Chats; a chat expanded from the page is Done and returns to it.
    // The remote's Back does either on a TV.
    Row(Modifier.fillMaxWidth().padding(horizontal = if (tv) 0.dp else 16.dp, vertical = if (tv) 16.dp else 8.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val side = 84.dp
        if (!tv) Box(Modifier.size(width = side, height = 40.dp), contentAlignment = Alignment.CenterStart) {
            if (!expanded) RoundIcon(WpIcons.chevronLeft, stringResource(Res.string.common_back)) { model.back() }
        }
        WpText(title, if (tv) 30f else 16f, if (tv) c.text1 else c.text2, Modifier.weight(1f).semantics { heading() },
            weight = FontWeight.SemiBold, maxLines = 1, align = if (tv) androidx.compose.ui.text.style.TextAlign.Start
            else androidx.compose.ui.text.style.TextAlign.Center)
        if (!tv) Box(Modifier.size(width = side, height = 40.dp), contentAlignment = Alignment.CenterEnd) {
            if (expanded) WpButton(stringResource(Res.string.common_done), { model.back() }, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
}

@Composable
private fun RoundIcon(icon: WpIcon, label: String, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(40.dp).clip(CircleShape).semantics { contentDescription = label }.wpTap(i, onClick)
        .background(if (i.focused || i.hovered) c.selected else c.control), contentAlignment = Alignment.Center) {
        WpIconView(icon, 19f, c.text1)
    }
}

@Composable
private fun EmptyChat(mode: String, book: String?, selection: AiContext?) {
    val c = wp.colors
    val tv = wp.isTv
    Column(Modifier.widthIn(max = 760.dp).fillMaxWidth().padding(top = if (tv) 40.dp else 24.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        selection?.quote?.let { Quote(it) }
        WpText(when {
            mode == "explain" -> stringResource(Res.string.ai_feature_explain)
            book != null -> stringResource(Res.string.ai_ask_about_book, book)
            else -> stringResource(Res.string.ai_empty_any)
        }, if (tv) 40f else 24f, c.text1, weight = FontWeight.SemiBold, book = true)
        WpText(stringResource(if (book != null) Res.string.ai_empty_book_note else Res.string.ai_empty_any_note),
            if (tv) 24f else 15f, c.text2)
    }
}

/** A selected passage, set in the book's type as the reader saw it. */
@Composable
internal fun Quote(text: String) {
    val c = wp.colors
    val tv = wp.isTv
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.size(width = 3.dp, height = if (tv) 64.dp else 44.dp).clip(CircleShape).background(c.hairline))
        WpText("“$text”", if (tv) 28f else 17f, c.text1, Modifier.weight(1f), book = true, italic = true, maxLines = 4, lineHeight = 1.35f)
    }
}

@Composable
private fun ReaderTurn(m: AiMessage) {
    val c = wp.colors
    val tv = wp.isTv
    val text = m.parts.filterIsInstance<AiPart.Text>().joinToString("\n") { it.text }
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.End, verticalArrangement = Arrangement.spacedBy(8.dp)) {
        m.context.firstOrNull { it.kind == "selection" }?.quote?.let { Box(Modifier.widthIn(max = 560.dp)) { Quote(it) } }
        Box(Modifier.widthIn(max = if (tv) 900.dp else 300.dp).clip(RoundedCornerShape(if (tv) 32.dp else 22.dp)).background(c.high)
            .padding(horizontal = if (tv) 28.dp else 16.dp, vertical = if (tv) 16.dp else 11.dp)) {
            WpText(text, if (tv) 28f else 17f, c.text1, lineHeight = 1.35f)
        }
    }
}

/** An answer: the steps it took, the text, the passages it used, and the line saying where it went. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AssistantTurn(model: AppModel, m: AiMessage, task: AiTask?, now: Long, followUps: List<String>, onFollowUp: (String) -> Unit,
    onRetry: (() -> Unit)?) {
    val c = wp.colors
    val tv = wp.isTv
    val text = m.parts.filterIsInstance<AiPart.Text>().joinToString("\n\n") { it.text }
    val cites = m.parts.filterIsInstance<AiPart.Citation>()
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
        task?.stepsLine(now)?.let { StepsLine(it, done = true) }
        if (text.isNotBlank()) WpText(text, if (tv) 32f else 17f, c.text1, lineHeight = 1.45f)
        // The server says how a turn without an answer ended; an older one is read from its task.
        m.parts.filterIsInstance<AiPart.Problem>().firstOrNull()?.let { Problem(it.message) }
            ?: if (text.isBlank() && task != null && task.status != AiTaskStatus.DONE) Ended(task) else Unit
        if (cites.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (cite in cites) Cite(cite.label)
        }
        // Under the answer, as ChatGPT and Claude set it: where it went, then copy and retry at the end of the line.
        val answered = text.isNotBlank() && (task == null || task.status == AiTaskStatus.DONE)
        val line = if (answered) m.answerLine(task, short = tv).takeIf { it.isNotBlank() } else null
        val spoken = if (answered) m.answerLine(task) else null
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (line != null) WpText(line, if (tv) 24f else 13f, c.text3, Modifier.weight(1f).semantics { contentDescription = spoken ?: line },
                lineHeight = 1.35f, maxLines = if (tv) 1 else 2)
            else Spacer(Modifier.weight(1f))
            if (text.isNotBlank() && !tv) AnswerActions(model, text, onRetry)
        }
        if (followUps.isNotEmpty()) FlowRow(Modifier.padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) { for (f in followUps.take(3)) FollowUp(f) { onFollowUp(f) } }
    }
}

/** How a turn without an answer ended: stopped, failed or never sent, in the same words Activity uses. */
@Composable
private fun Ended(task: AiTask) {
    val (line, tone) = task.detail(task.finishedAt ?: task.startedAt)
    val c = wp.colors
    WpText(if (task.status == AiTaskStatus.STOPPED) stringResource(Res.string.ai_stopped_nothing_more) else line,
        if (wp.isTv) 26f else 15f, when (tone) { Tone.PROBLEM -> c.error; Tone.WAITING -> c.accent("amber") ?: c.text2; Tone.PLAIN -> c.text2 },
        Modifier.semantics { liveRegion = LiveRegionMode.Polite })
}

@Composable
private fun Problem(message: String) {
    WpText(message, if (wp.isTv) 26f else 15f, wp.colors.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite })
}

/** The answer being written: its live step, and the text so far. */
@Composable
private fun PendingTurn(model: AppModel, id: String, task: AiTask?, now: Long) {
    val c = wp.colors
    val tv = wp.isTv
    val text by remember(id, model.aiActivity) { model.aiActivity?.answer(id) ?: kotlinx.coroutines.flow.flowOf("") }.collectAsState("")
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
        StepsLine(task?.stepsLine(now) ?: stringResource(Res.string.ai_starting), done = false)
        if (text.isNotBlank()) WpText(text, if (tv) 32f else 17f, c.text1, lineHeight = 1.45f)
    }
}

/**
 * The steps above an answer, as one line: turning while the task runs, a check once it's done. Each finished step is
 * read out once (a polite live region); the streaming text itself is not, until it's done.
 */
@Composable
private fun StepsLine(text: String, done: Boolean) {
    val c = wp.colors
    val tv = wp.isTv
    Row(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        val size = if (tv) 22f else 14f
        if (done) WpIconView(WpIcons.check, size, c.text3) else Spinner(size, c.text2)
        WpText(text, if (tv) 24f else 14f, if (done) c.text3 else c.text2, maxLines = 2)
    }
}

@Composable
private fun Cite(label: String) {
    val c = wp.colors
    val tv = wp.isTv
    Row(Modifier.clip(CircleShape).background(c.fill2).padding(horizontal = if (tv) 18.dp else 10.dp, vertical = if (tv) 10.dp else 6.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        WpIconView(WpIcons.bookOpen, if (tv) 20f else 13f, c.text2)
        WpText(label, if (tv) 22f else 13f, c.text2, maxLines = 1)
    }
}

@Composable
private fun AnswerActions(model: AppModel, text: String, onRetry: (() -> Unit)?) {
    @Suppress("DEPRECATION") val clipboard = androidx.compose.ui.platform.LocalClipboardManager.current
    Row(horizontalArrangement = Arrangement.spacedBy(2.dp)) {
        SmallIcon(WpIcons.copy, stringResource(Res.string.ai_copy_answer)) {
            clipboard.setText(androidx.compose.ui.text.AnnotatedString(text)); model.notice = tr(Res.string.ai_copied)
        }
        onRetry?.let { SmallIcon(WpIcons.rotateCw, stringResource(Res.string.ai_ask_again), it) }
    }
}

@Composable
private fun FollowUp(label: String, onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    Box(Modifier.clip(CircleShape).wpTap(i, onClick).background(if (lit) c.primary else c.control)
        .padding(horizontal = if (tv) 28.dp else 14.dp, vertical = if (tv) 14.dp else 9.dp)) {
        WpText(label, if (tv) 26f else 14f, if (lit) c.textOnPrimary else c.text1, weight = FontWeight.Medium, maxLines = 1)
    }
}

/**
 * The composer (#211): what the question is about, the words, and the model that will answer, as ChatGPT and
 * Claude set theirs. Send turns into Stop while an answer is written. On a TV it is one row: the book, the
 * question and the model chip, in that order for the remote.
 */
@Composable
private fun Composer(
    context: List<AiContext>, removeBook: () -> Unit, chip: String, onChip: () -> Unit,
    running: Boolean, onStop: (() -> Unit)?, onSend: (String) -> Unit, placeholder: String,
) {
    val c = wp.colors
    val tv = wp.isTv
    val field = rememberTextFieldState()
    val submit = { val q = field.text.toString(); if (q.trim().length >= 2) { field.clearText(); onSend(q) } }
    if (tv) {
        Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(40.dp)).background(c.raised).padding(10.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            context.firstOrNull()?.let { ContextChip(it.label, null) }
            if (running && onStop != null) TvPill(stringResource(Res.string.ai_stop), WpIcons.square, Modifier, onStop)
            TvField(field, placeholder, Modifier.weight(1f), submit)
            ModelChip(chip, onChip)
        }
        return
    }
    Column(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp).clip(RoundedCornerShape(24.dp)).background(c.raised)
        .padding(horizontal = 14.dp, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (context.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (ctx in context) ContextChip(ctx.label, removeBook.takeIf { ctx.kind == "book" })
        }
        Box(Modifier.fillMaxWidth().heightIn(min = 36.dp).padding(horizontal = 4.dp), contentAlignment = Alignment.CenterStart) {
            if (field.text.isEmpty()) WpText(placeholder, 17f, c.text3, maxLines = 1)
            val dismiss = rememberKeyboardDismissal()
            BasicTextField(field, Modifier.fillMaxWidth().testTag(COMPOSER_TAG).semantics { contentDescription = placeholder }
                // Escape leaves the field, as on any web page.
                .onPreviewKeyEvent { e -> if (e.key == androidx.compose.ui.input.key.Key.Escape && e.type == androidx.compose.ui.input.key.KeyEventType.KeyDown) { dismiss(); true } else false },
                textStyle = TextStyle(color = c.text1, fontSize = 17.sp, fontFamily = wp.ui),
                cursorBrush = SolidColor(c.text1), lineLimits = TextFieldLineLimits.MultiLine(1, 6),
                onKeyboardAction = { submit() })
        }
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            ModelChip(chip, onChip)
            Spacer(Modifier.weight(1f))
            val empty = field.text.isBlank()
            if (running && onStop != null) SendButton(WpIcons.square, stringResource(Res.string.ai_stop), lit = true, onStop)
            else SendButton(WpIcons.arrowUp, stringResource(Res.string.ai_send), lit = !empty) { submit() }
        }
    }
}

@Composable
private fun ContextChip(label: String, remove: (() -> Unit)?) {
    val c = wp.colors
    val tv = wp.isTv
    Row(Modifier.clip(RoundedCornerShape(if (tv) 28.dp else 10.dp)).background(c.fill2)
        .padding(start = if (tv) 20.dp else 10.dp, end = if (remove != null) 4.dp else if (tv) 20.dp else 10.dp,
            top = if (tv) 14.dp else 5.dp, bottom = if (tv) 14.dp else 5.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        WpIconView(WpIcons.bookOpen, if (tv) 22f else 14f, c.text2)
        WpText(label, if (tv) 24f else 14f, c.text1, maxLines = 1)
        if (remove != null) {
            val i = rememberInteraction()
            val removeLabel = stringResource(Res.string.ai_remove_context, label)
            Box(Modifier.size(28.dp).clip(CircleShape).semantics { contentDescription = removeLabel }.wpTap(i, remove)
                .background(if (i.focused || i.hovered) c.selected else Color.Transparent), contentAlignment = Alignment.Center) {
                WpIconView(WpIcons.x, 14f, c.text2)
            }
        }
    }
}

/** The model chip: which account and model answers, with a chevron that opens the list. */
@Composable
private fun ModelChip(label: String, onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    val spoken = stringResource(Res.string.ai_model_chip_description, label)
    Row(Modifier.clip(CircleShape).semantics { contentDescription = spoken }.wpTap(i, onClick)
        .background(if (lit) c.primary else if (tv) c.control else if (i.focused || i.hovered) c.fill2 else Color.Transparent)
        .padding(horizontal = if (tv) 24.dp else 10.dp, vertical = if (tv) 14.dp else 7.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        val ink = if (lit) c.textOnPrimary else c.text1
        WpText(label, if (tv) 24f else 14f, ink, weight = FontWeight.Medium, maxLines = 1)
        WpIconView(WpIcons.chevronDown, if (tv) 20f else 14f, if (lit) ink else c.text2)
    }
}

@Composable
private fun SendButton(icon: WpIcon, label: String, lit: Boolean, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = label }.wpTap(i, onClick)
        .background(if (lit) c.primary else c.control), contentAlignment = Alignment.Center) {
        WpIconView(icon, 18f, if (lit) c.textOnPrimary else c.text3)
    }
}

@Composable
private fun TvPill(label: String, icon: WpIcon?, modifier: Modifier, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val lit = i.focused
    Row(modifier.height(64.dp).clip(CircleShape).wpTap(i, onClick).background(if (lit) c.primary else c.control).padding(horizontal = 28.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        icon?.let { WpIconView(it, 22f, if (lit) c.textOnPrimary else c.text1) }
        WpText(label, 26f, if (lit) c.textOnPrimary else c.text1, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/**
 * The question on a TV: a pill the remote passes over like a button, lit white when focused. Selecting it opens the
 * keyboard; Back or Done returns to the pill.
 */
@Composable
private fun TvField(field: androidx.compose.foundation.text.input.TextFieldState, placeholder: String, modifier: Modifier, submit: () -> Unit) {
    val c = wp.colors
    var editing by remember { mutableStateOf(false) }
    var focused by remember { mutableStateOf(false) }
    val typing = remember { FocusRequester() }
    LaunchedEffect(editing) { if (editing) runCatching { typing.requestFocus() } }
    if (!editing) {
        val draft = field.text.toString()
        TvPill(draft.ifBlank { placeholder }, null, modifier) { editing = true }
        return
    }
    Box(modifier.height(64.dp).clip(CircleShape).background(c.fill2).padding(horizontal = 28.dp), contentAlignment = Alignment.CenterStart) {
        BasicTextField(field, Modifier.fillMaxWidth().focusRequester(typing).semantics { contentDescription = placeholder }
            .onFocusChanged { if (it.isFocused) focused = true else if (focused) { focused = false; editing = false } },
            textStyle = TextStyle(color = c.text1, fontSize = 26.sp, fontFamily = wp.ui), cursorBrush = SolidColor(c.text1),
            lineLimits = TextFieldLineLimits.SingleLine, onKeyboardAction = { submit(); editing = false })
    }
}

/**
 * The model sheet (#211): every account the reader has connected, each with its models, what it costs and where
 * the text goes. The choice holds for this chat and becomes the default for new chats of the same kind.
 */
@Composable
private fun ModelSheet(models: AiModels, choice: AiModelChoice?, onClose: () -> Unit, onConnect: () -> Unit, onPick: (AiModelChoice) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val current = models.resolve(choice)
    // On a TV the remote lands on the model in use, so Back leaves it unchanged and one press moves to the next.
    val landing = remember { FocusRequester() }
    if (tv) LaunchedEffect(Unit) { runCatching { landing.requestFocus() } }
    WpModal(onClose) {
        val frame = when {
            wp.isPhone -> Modifier.fillMaxWidth()
            tv -> Modifier.size(width = 760.dp, height = 1080.dp)
            else -> Modifier.widthIn(max = 480.dp)
        }
        Box(frame) {
            WpSheet(stringResource(Res.string.ai_model_sheet_title), Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(if (tv) 10.dp else 4.dp)) {
                    for (account in models.accounts) {
                        Row(Modifier.padding(top = if (tv) 18.dp else 12.dp, bottom = 4.dp), horizontalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
                            ProviderBadge(account.monogram, if (tv) 48f else 32f)
                            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                                WpText(account.account?.let { "${account.label} · $it" } ?: account.label, if (tv) 26f else 16f, c.text1,
                                    Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                                WpText(account.costLine, if (tv) 22f else 13f, c.text2)
                                WpText(account.privacyLine, if (tv) 22f else 13f, if (account.free) c.accent("amber") ?: c.text2 else c.text3)
                            }
                        }
                        val rows = if (account.free) account.models.take(1) else account.models
                        for (m in rows) {
                            val on = current?.first?.id == account.id && (account.free || current.second?.id == m.id)
                            ModelRow(if (account.free) stringResource(Res.string.ai_any_free_model) else m.label, m.hint, on,
                                if (on) Modifier.focusRequester(landing) else Modifier) { onPick(AiModelChoice(account.id, m.id)) }
                        }
                    }
                    if (!tv) ConnectRow(onConnect)
                }
            }
        }
    }
}

@Composable
private fun ModelRow(label: String, hint: String?, on: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val i = rememberInteraction()
    val lit = tv && i.focused
    Row(modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 20.dp else 12.dp)).wpTap(i, onClick, role = androidx.compose.ui.semantics.Role.RadioButton)
        .background(if (lit) c.primary else if (on) c.selected else if (i.hovered || i.focused) c.fill2 else Color.Transparent)
        .padding(horizontal = if (tv) 24.dp else 12.dp, vertical = if (tv) 16.dp else 10.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val ink = if (lit) c.textOnPrimary else c.text1
        Column(Modifier.weight(1f)) {
            WpText(label, if (tv) 26f else 16f, ink, weight = FontWeight.Medium)
            hint?.let { WpText(it, if (tv) 22f else 13f, if (lit) ink else c.text2) }
        }
        if (on) WpIconView(WpIcons.check, if (tv) 26f else 18f, ink)
    }
}

@Composable
private fun ConnectRow(onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(Modifier.fillMaxWidth().padding(top = 12.dp).clip(RoundedCornerShape(12.dp)).wpTap(i, onClick)
        .background(if (i.hovered || i.focused) c.fill2 else Color.Transparent).padding(12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        WpIconView(WpIcons.plus, 18f, c.text1)
        WpText(stringResource(Res.string.ai_connect_another), 16f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
        WpIconView(WpIcons.chevronRight, 16f, c.text2)
    }
}

/**
 * A chat beside the page (#211): the reader's half sheet on a phone, or the docked or floating pane on a wider screen.
 * Expand opens the same chat full screen; it is in Chats either way.
 */
@Composable
internal fun PaneChat(model: AppModel, chats: AiChats, pane: AppModel.AskPane, host: wordperch.ui.screens.study.AskPaneHost) {
    var thread by remember(pane) { mutableStateOf<String?>(null) }
    val passage = stringResource(Res.string.ai_selected_passage)
    val selection = pane.quote?.let { AiContext("selection", passage, pane.bookId, pane.chapter, quote = it) }
    val start = remember(pane) { ChatStart(pane.mode, pane.bookId, pane.title.ifBlank { null }, pane.chapter) }
    ChatConversation(model, chats, null, start, header = false, first = pane.question, selection = selection,
        onThread = { thread = it },
        top = { title -> PaneTop(title, host, onExpand = {
            model.askPane = null
            model.open(thread?.let { Route.Chat(it, expanded = true) }
                ?: Route.Chat(book = pane.bookId, bookTitle = pane.title, mode = pane.mode, upTo = pane.chapter, expanded = true))
        }) })
}

@Composable
private fun PaneTop(title: String, host: wordperch.ui.screens.study.AskPaneHost, onExpand: () -> Unit) {
    val c = wp.colors
    Row(Modifier.fillMaxWidth().padding(start = 16.dp, end = 8.dp, top = 8.dp, bottom = 4.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        WpText(title, 15f, c.text2, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold, maxLines = 1)
        SmallIcon(WpIcons.externalLink, stringResource(Res.string.ai_open_full_screen), onExpand)
        SmallIcon(WpIcons.minus, stringResource(Res.string.study_minimize)) { host.setMode("bar") }
        SmallIcon(WpIcons.x, stringResource(Res.string.common_close), host.close)
    }
}

@Composable
private fun SmallIcon(icon: WpIcon, label: String, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.size(36.dp).clip(CircleShape).semantics { contentDescription = label }.wpTap(i, onClick)
        .background(if (i.focused || i.hovered) c.fill2 else Color.Transparent), contentAlignment = Alignment.Center) {
        WpIconView(icon, 17f, c.text2)
    }
}
