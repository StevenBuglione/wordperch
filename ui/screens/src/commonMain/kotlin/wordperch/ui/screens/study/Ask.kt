package wordperch.ui.screens.study

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.AskAnswer
import wordperch.client.AskMoment
import wordperch.client.ReaderNoteInput
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpAmbientBackdrop
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSkeleton
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberAmbient
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Load
import wordperch.ui.screens.Route
import wordperch.ui.screens.ToolbarButton
import wordperch.ui.screens.failure
import wordperch.ui.screens.library.CatchUpAsk
import wordperch.ui.screens.library.loadHome
import wordperch.ui.screens.notebook.SaveNoteButton
import wordperch.ui.screens.notebook.SaveStudyCard
import wordperch.ui.screens.notebook.noteOwner
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.rememberCover
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.settings.ModelPicker
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_close
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.study_ai_answer_from
import wordperch.ui.screens.resources.study_ask
import wordperch.ui.screens.resources.study_ask_about
import wordperch.ui.screens.resources.study_ask_about_this_book
import wordperch.ui.screens.resources.study_ask_book_words
import wordperch.ui.screens.resources.study_ask_by_voice
import wordperch.ui.screens.resources.study_ask_failed
import wordperch.ui.screens.resources.study_ask_follow_up
import wordperch.ui.screens.resources.study_ask_open_book
import wordperch.ui.screens.resources.study_ask_open_book_detail
import wordperch.ui.screens.resources.study_ask_stopped
import wordperch.ui.screens.resources.study_ask_unreachable
import wordperch.ui.screens.resources.study_ask_within_pages
import wordperch.ui.screens.resources.study_catch_me_up
import wordperch.ui.screens.resources.study_ch_abbrev
import wordperch.ui.screens.resources.study_dock
import wordperch.ui.screens.resources.study_explore_characters
import wordperch.ui.screens.resources.study_explore_glossary
import wordperch.ui.screens.resources.study_explore_mentions
import wordperch.ui.screens.resources.study_explore_my_notes
import wordperch.ui.screens.resources.study_explore_this_book
import wordperch.ui.screens.resources.study_explore_timeline
import wordperch.ui.screens.resources.study_finding_passages
import wordperch.ui.screens.resources.study_float
import wordperch.ui.screens.resources.study_from_chapters
import wordperch.ui.screens.resources.study_from_chapters_note
import wordperch.ui.screens.resources.study_go_to_library
import wordperch.ui.screens.resources.study_last_scene
import wordperch.ui.screens.resources.study_minimize
import wordperch.ui.screens.resources.study_next_question
import wordperch.ui.screens.resources.study_note_asked
import wordperch.ui.screens.resources.study_pinned
import wordperch.ui.screens.resources.study_quiz_me
import wordperch.ui.screens.resources.study_read_her_last_scene
import wordperch.ui.screens.resources.study_read_his_last_scene
import wordperch.ui.screens.resources.study_moments_so_far
import wordperch.ui.screens.resources.study_read_the_last_scene
import wordperch.ui.screens.resources.study_save_to_notebook
import wordperch.ui.screens.resources.study_saved_to_notebook
import wordperch.ui.screens.resources.study_send_question
import wordperch.ui.screens.resources.study_stop
import wordperch.ui.screens.resources.study_try
import wordperch.ui.screens.resources.study_where_chapter_review
import wordperch.ui.screens.resources.study_where_reading_so_far
import wordperch.ui.screens.resources.study_where_title
import wordperch.ui.screens.resources.study_where_title_short
import wordperch.ui.screens.resources.study_where_up_to
import wordperch.ui.screens.resources.study_your_note
import wordperch.ui.screens.resources.study_your_note_chapter
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr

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
        if (route.bookId != null) {
            // Deep links can supply only an id. The detail endpoint does not start a reading session.
            val title = route.title.ifBlank {
                val api = checkNotNull(model.client)
                (if (model.isTv) api.displayDetail(route.bookId) else api.bookDetail(route.bookId)).book.title
            }
            AskBook(route.bookId, title)
        }
        else model.loadHome().let { h -> h.featured?.takeIf { it.progressPercent > 0 } ?: h.reading.firstOrNull() }
            ?.let { AskBook(it.id, it.title) }
    }
    when (val state = book.state) {
        Load.Loading -> AskFrame(model, null, null) { AskLoading() }
        is Load.Failed -> AskFrame(model, null, null) {
            WpStateBlock(WpIcons.circleAlert, stringResource(Res.string.study_ask_unreachable), state.message, primary = StateAction(stringResource(Res.string.common_try_again), book.retry))
        }
        is Load.Ready -> {
            val b = state.value
            if (b == null) AskFrame(model, null, null) {
                WpStateBlock(WpIcons.bookOpen, stringResource(Res.string.study_ask_open_book),
                    stringResource(Res.string.study_ask_open_book_detail),
                    primary = StateAction(stringResource(Res.string.study_go_to_library), { model.tab("library") }, WpIcons.library))
            } else AskBookScreen(model, b, route.question)
        }
    }
}

@Composable
internal fun AskBookScreen(model: AppModel, book: AskBook, first: String?) {
    // A session change clears both history and the pending model. Do not replay
    // a question from the previous reader while the navigation stack resets.
    val owner = remember(book.id) { model.client to model.session }
    val current = model.client to model.session
    key(current, book.id) {
        AskConversation(model, book, first.takeIf { owner == current })
    }
}

@Composable
private fun AskConversation(model: AppModel, book: AskBook, first: String?) {
    var restored by remember(book.id) { mutableStateOf(model.studyReturn?.takeIf {
        it.book == book.id && it.origin.mode in setOf("recap", "quiz") && it.origin.noteId == null
    }) }
    androidx.compose.runtime.SideEffect { if (restored != null && model.studyReturn === restored) model.studyReturn = null }
    var question by remember(book.id) { mutableStateOf(first?.trim()?.ifBlank { null }) }
    var previous by remember(book.id) { mutableStateOf<String?>(null) }
    var legacy by remember(book.id, question) { mutableStateOf(false) }
    // Selecting a model configures the next question. Changing the picker must
    // never resubmit a completed question or carry an Ask override into a quiz.
    var choice by remember(book.id, model.session) { mutableStateOf<String?>(null) }
    var submitted by remember(book.id, model.session) { mutableStateOf<String?>(null) }
    val study = restored?.origin ?: remember(question) { studyIntent(question) }
    if (study != null && !legacy) {
        var revision by remember { mutableIntStateOf(0) }
        AskFrame(model, book.title, study.chapter, scrollKey = "$question.$revision", studyBook = book.id) {
            StudySurface(model, book, study, restored = restored, resetScroll = { revision++ }, ask = {
                restored = null
                previous = question
                question = it
            }) { LaunchedEffect(Unit) { legacy = true } }
        }
        return
    }
    // Each ask is its own round, so the same question asked again after Stop is sent again.
    var round by remember(book.id) { mutableIntStateOf(0) }
    val operation = remember(model.session, book.id, question, submitted, round) { operationUuid() }
    // Stop drops the request this device is waiting on (#31); asking again starts a new one.
    var stopped by remember(book.id, question, submitted, round) { mutableStateOf(false) }
    val answer = rememberLoad(model.client, book.id, question, submitted, round, stopped) {
        val q = question?.takeIf { !stopped } ?: return@rememberLoad null
        val c = model.client ?: error("No server")
        if (model.isTv) c.displayAsk(book.id, q, previous, choice = submitted, operationId = operation)
        else c.ask(book.id, q, previous, choice = submitted, operationId = operation)
    }
    fun ask(next: String) {
        val q = next.trim().take(300)
        if (q.length < 2) return
        previous = question
        submitted = choice
        choice = null
        question = q
        round++
    }
    val ready = (answer.state as? Load.Ready)?.value
    val layout = remember(ready) { ready?.let(::answerLayout).orEmpty() }
    var revealed by remember(ready) { mutableStateOf(AnswerBlock.Recall !in layout) }
    AskFrame(model, book.title.ifBlank { ready?.bookTitle.orEmpty() }, ready?.upTo, onAsk = ::ask, followUps = if (revealed) ready?.followUps.orEmpty() else emptyList(),
        scrollKey = question, prompt = if (question != null) null else if (book.title.isBlank()) stringResource(Res.string.study_ask_about_this_book)
            else stringResource(Res.string.study_ask_about, book.title)) { short ->
        when (val state = answer.state) {
            Load.Loading -> {
                if (question != null) AskQuestion(question!!)
                AskLoading(onStop = if (question == null) null else {
                    { stopped = true; model.notice = tr(Res.string.study_ask_stopped) }
                })
            }
            is Load.Failed -> WpStateBlock(WpIcons.circleAlert, stringResource(Res.string.study_ask_failed), state.message,
                primary = StateAction(stringResource(Res.string.common_try_again), answer.retry), announce = true)
            is Load.Ready -> {
                val a = state.value
                if (a != null) WpText(stringResource(Res.string.study_next_question), if (wp.isTv) 22f else 14f, wp.colors.text2)
                ModelPicker(model, "ask", choice, { choice = it })
                if (a == null) AskStart(model, book, short, ::ask)
                else AskAnswerView(model, book, a, ::ask, layout, revealed) { revealed = true }
            }
        }
    }
}

/** The page around an answer: the way out and what it's about at the top, a way to ask again below. */
@Composable
private fun AskFrame(
    model: AppModel, title: String?, upTo: Int?,
    onAsk: ((String) -> Unit)? = null, followUps: List<String> = emptyList(), prompt: String? = null,
    scrollKey: String? = null, studyBook: String? = null,
    content: @Composable ColumnScope.(Boolean) -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val phone = wp.isPhone
    val pad = when { tv -> 90; phone -> 20; else -> 40 }
    val scroll = rememberScrollState()
    LaunchedEffect(scrollKey) { scroll.scrollTo(0) }
    val where = when {
        studyBook != null -> if (upTo == null) stringResource(Res.string.study_where_reading_so_far) else stringResource(Res.string.study_where_chapter_review)
        title.isNullOrBlank() -> if (upTo != null) stringResource(Res.string.study_where_up_to, upTo) else ""
        upTo == null -> stringResource(Res.string.study_ask)
        phone -> stringResource(Res.string.study_where_title_short, title, upTo)
        else -> stringResource(Res.string.study_where_title, title, upTo)
    }
    BoxWithConstraints(Modifier.fillMaxSize().background(c.canvas), contentAlignment = Alignment.TopCenter) {
        val short = maxHeight < 510.dp
        if (studyBook != null && model.style.value.ambient && !wp.a11y.solid) {
            WpAmbientBackdrop(rememberAmbient(rememberCover(model, studyBook)), quiet = true)
        }
        val studying = studyBook != null
        val inset = when {
            !studying || short || phone -> 0.dp
            tv -> (maxHeight * 0.055f).coerceAtMost(62.dp)
            else -> (maxHeight * 0.085f).coerceAtMost(96.dp)
        }
        Column(Modifier.widthIn(max = if (tv) 1610.dp else 980.dp).fillMaxSize()) {
            Column(
                Modifier.fillMaxWidth().weight(1f).verticalScroll(scroll)
                    .padding(start = pad.dp, end = pad.dp, top = inset + if (tv) 56.dp else if (short) 4.dp else 12.dp, bottom = if (tv) 56.dp else 18.dp),
                verticalArrangement = Arrangement.spacedBy(if (short) 6.dp else if (tv) 18.dp else if (studying && !phone) 22.dp else 12.dp),
            ) {
                val pane = LocalAskPane.current
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (!tv) CloseButton { pane?.close?.invoke() ?: model.back() }
                    WpText(where, if (tv) 22f else 13f, c.text3, Modifier.weight(1f), maxLines = 1)
                    // Beside the book, Ask can float over the page, dock beside it, or shrink to a bar.
                    if (pane != null) {
                        if (pane.canDock) WpButton(if (pane.mode == "floating") stringResource(Res.string.study_dock) else stringResource(Res.string.study_float),
                            { pane.setMode(if (pane.mode == "floating") "docked" else "floating") }, kind = ButtonKind.DIMMED, compact = true)
                        WpButton(stringResource(Res.string.study_minimize), { pane.setMode("bar") }, kind = ButtonKind.DIMMED, compact = true)
                    }
                }
                content(short)
                // The TV has no field at the bottom: its follow-ups are the questions to try.
                if (onAsk != null && followUps.isNotEmpty()) TryChips(followUps, onAsk)
            }
            if (!tv && onAsk != null) FollowUpBar(model, onAsk, prompt, Modifier.align(Alignment.CenterHorizontally))
        }
    }
}

@Composable
private fun CloseButton(onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val close = stringResource(Res.string.common_close)
    Box(
        Modifier.semantics { contentDescription = close }.wpTap(i, onClick).size(44.dp).clip(CircleShape).background(if (i.focused || i.hovered) c.selected else c.glassControl),
        contentAlignment = Alignment.Center,
    ) { WpIconView(WpIcons.x, 18f, c.text1) }
}

@Composable
private fun AskQuestion(question: String) {
    val tv = wp.isTv
    WpText(question, if (tv) 30f else if (wp.isPhone) 19f else 21f, wp.colors.text2, book = true, lineHeight = 1.3f)
}

@Composable
private fun AskLoading(onStop: (() -> Unit)? = null) {
    val stop = remember { androidx.compose.ui.focus.FocusRequester() }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText(stringResource(Res.string.study_finding_passages), if (wp.isTv) 22f else 14f, wp.colors.text2,
                Modifier.weight(1f, fill = false).semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite })
            if (onStop != null) WpButton(stringResource(Res.string.study_stop), onStop, Modifier.focusRequester(stop), kind = ButtonKind.SECONDARY, compact = !wp.isTv)
        }
        // On TV the remote needs somewhere to be while the answer comes: on Stop. This runs after the
        // button's own effects, so the button is already listening and draws its focus.
        if (onStop != null && wp.isTv) LaunchedEffect(Unit) { runCatching { stop.requestFocus() } }
        WpSkeleton(Modifier.width(220.dp).height(34.dp))
        WpSkeleton(Modifier.fillMaxWidth(0.7f).height(16.dp))
        WpSkeleton(Modifier.fillMaxWidth(0.55f).height(16.dp))
        WpSkeleton(Modifier.fillMaxWidth(0.6f).height(16.dp))
    }
}

@Composable
private fun AskStart(model: AppModel, book: AskBook, short: Boolean, onAsk: (String) -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val art = rememberAmbient(rememberCover(model, book.id))
    val tint = if (model.style.value.ambient && !wp.a11y.solid) art?.tint else null
    val first = remember { FocusRequester() }
    val choices = remember {
        listOf(
            // The questions are asked as they are: the server and studyIntent recognize them in English.
            Triple(WpIcons.users, Res.string.study_explore_characters, "Who are the characters so far?"), // i18n-ignore: sent to the server
            Triple(WpIcons.history, Res.string.study_explore_timeline, "Chapter by chapter"), // i18n-ignore: sent to the server
            Triple(WpIcons.bookOpen, Res.string.study_explore_glossary, "Make me a glossary"), // i18n-ignore: sent to the server
            Triple(WpIcons.audioLines, Res.string.study_explore_mentions, "Chart the most mentioned people"), // i18n-ignore: sent to the server
            Triple(WpIcons.circleQuestionMark, Res.string.study_quiz_me, "Quiz me"), // i18n-ignore: matched by studyIntent
            Triple(WpIcons.notebookPen, Res.string.study_explore_my_notes, "My notes"), // i18n-ignore: sent to the server
        )
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val wide = maxWidth >= 520.dp
        val columns = if (short && maxWidth >= 640.dp) 3 else if (wide) 2 else 1
        val width = when { short -> 40.dp; tv -> 148.dp; wide -> 116.dp; else -> 74.dp }
        val gap = if (short) 6.dp else if (tv) 22.dp else 10.dp
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap)) {
            Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(24.dp))
                .background(Brush.horizontalGradient(listOf(tint?.copy(alpha = 0.36f) ?: c.fill1, c.raised)))
                .padding(if (short) 8.dp else if (tv) 36.dp else if (wide && !short) 28.dp else 16.dp),
                horizontalArrangement = Arrangement.spacedBy(if (wide && !short) 28.dp else 16.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 7.dp, lifted = true) {
                    CoverArt(model, book.id)
                }
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(gap)) {
                    WpText(book.title, if (short) 21f else if (tv) 52f else if (wide) 37f else 23f, c.text1,
                        Modifier.semantics { heading() }, book = true, maxLines = if (short) 1 else 3)
                    WpText(stringResource(Res.string.study_ask_within_pages), if (tv) 25f else if (wide && !short) 17f else 14f,
                        c.text2, lineHeight = 1.35f)
                }
            }
            WpButton(stringResource(Res.string.study_catch_me_up), { onAsk(CatchUpAsk.RECAP) }, icon = WpIcons.sparkles, compact = short)
            if (!short) WpText(stringResource(Res.string.study_explore_this_book), if (tv) 32f else 20f, c.text1, Modifier.padding(vertical = gap)
                .semantics { heading() }, weight = FontWeight.SemiBold)
            choices.chunked(columns).forEach { row ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                    for (option in row) {
                        val (icon, label, question) = option
                        val i = rememberInteraction()
                        val ink = if (i.focused) c.textOnPrimary else c.text1
                        Row(Modifier.weight(1f).then(if (option == choices.first()) Modifier.focusRequester(first) else Modifier)
                            .clip(RoundedCornerShape(if (tv) 24.dp else 16.dp))
                            .wpTap(i, { onAsk(question) }, role = Role.Button)
                            .background(when { i.focused -> c.primary; i.hovered -> c.selected; else -> c.raised })
                            .padding(horizontal = if (short) 12.dp else if (tv) 28.dp else 18.dp, vertical = if (short) 13.dp else if (tv) 26.dp else if (wide) 22.dp else 16.dp),
                            horizontalArrangement = Arrangement.spacedBy(if (tv) 20.dp else 12.dp),
                            verticalAlignment = Alignment.CenterVertically) {
                            WpIconView(icon, if (tv) 32f else 21f, ink)
                            WpText(stringResource(label), if (short) 15f else if (tv) 28f else 17f, ink, Modifier.weight(1f), weight = FontWeight.Medium)
                            WpIconView(WpIcons.chevronRight, if (tv) 22f else 16f, ink.copy(alpha = 0.65f))
                        }
                    }
                }
            }
        }
        if (tv) LaunchedEffect(book.id) { first.requestFocus() }
    }
    if (!tv) {
        val pins = remember(book.id) { PinnedParts(model.platform.store, model.noteOwner() + "." + book.id) }
        if (pins.parts.isNotEmpty()) {
            WpText(stringResource(Res.string.study_pinned), 14f, c.text1, Modifier.padding(top = 8.dp).semantics { heading() }, weight = FontWeight.SemiBold)
            PinnedWorkspace(pins)
        }
    }
}

@Composable
private fun AskAnswerView(
    model: AppModel, book: AskBook, a: AskAnswer, onAsk: (String) -> Unit,
    layout: List<AnswerBlock>, revealed: Boolean, reveal: () -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val wide = !wp.isPhone
    // A built view carries its own title; the big one is for a written answer.
    val partsOnly = a.parts.isNotEmpty() && (a.empty != null || (a.facts.isEmpty() && a.moments.isEmpty()))
    val echo = a.title.trimEnd('?').equals(a.question.trimEnd('?'), ignoreCase = true)
    if (!echo && !partsOnly) AskQuestion(a.question)
    // The answer's heading is announced when it arrives, so a screen reader hears that the wait is over (#31).
    if (!partsOnly) WpText(if (echo) a.question else a.title, if (tv) 52f else if (wide) 38f else 28f, c.text1,
        Modifier.semantics { heading(); liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }, book = true, maxLines = 3)
    // Built views come first when the question asked for one.
    if (a.parts.isNotEmpty()) {
        val pins = if (tv) null else remember(book.id) { PinnedParts(model.platform.store, model.noteOwner() + "." + book.id) }
        AskParts(a.parts, pins, if (tv) null else onAsk)
        if (a.empty != null || (a.facts.isEmpty() && a.moments.isEmpty())) return
    }
    if (a.empty != null) {
        WpText(a.empty!!, if (tv) 24f else 16f, c.text2,
            Modifier.semantics { liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite }, lineHeight = 1.4f)
        return
    }
    for (block in layout) when (block) {
        AnswerBlock.Summary -> {
            if (a.written || a.facts.isNotEmpty() || block == layout.first()) AnswerFacts(a, model)
            a.note?.let { NoteBlock(it.chapter, it.body) }
        }
        AnswerBlock.Sources -> Moments(model, book, a)
        AnswerBlock.Trail -> EvidenceTrail(a) { readAt(model, book, it) }
        AnswerBlock.Compare -> CompareEvidence(a) { readAt(model, book, it) }
        AnswerBlock.Practice -> PracticeAnswer(a)
        AnswerBlock.Recall -> {
            RecallEvidence(a, revealed, { readAt(model, book, it) }, reveal)
            if (!revealed) return
        }
    }
    AnswerActions(model, book, a)
    Sources(a)
}

@Composable
internal fun AnswerFacts(a: AskAnswer, model: AppModel? = null) {
    val c = wp.colors
    val size = if (wp.isTv) 26f else 16f
    a.subtitle?.let { WpText(it, size, c.text1, weight = FontWeight.SemiBold) }
    val lines = a.facts.distinct().filterNot { it.equals(a.because, true) }
    for (f in lines) WpText(f, size, c.text1, lineHeight = 1.45f)
    a.because?.let { WpText(it, if (wp.isTv) 26f else 17f, c.text2, Modifier.padding(top = 4.dp), book = true, italic = true, lineHeight = 1.45f) }
    // Without a model the answer is the book's own lines, chapter by chapter.
    if (!a.written && a.facts.isEmpty()) {
        val words = stringResource(Res.string.study_ask_book_words)
        if (model != null) wordperch.ui.screens.settings.ConnectAccountNote(model, words, Modifier.padding(top = 4.dp))
        else WpText(words, if (wp.isTv) 20f else 13f, c.text3, lineHeight = 1.4f)
    }
}

@Composable
private fun Moments(model: AppModel, book: AskBook, a: AskAnswer) {
    if (a.moments.isEmpty()) return
    val c = wp.colors
    val tv = wp.isTv
    WpText(a.momentsLabel ?: stringResource(Res.string.study_moments_so_far), if (tv) 22f else 14f, c.text1, Modifier.padding(top = 6.dp).semantics { heading() }, weight = FontWeight.SemiBold)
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
            WpText(stringResource(Res.string.study_ch_abbrev, m.chapter), if (tv) 20f else 13f, if (lit) c.textOnPrimary else c.text3, Modifier.width(if (tv) 56.dp else 36.dp))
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
            WpText(chapter?.let { stringResource(Res.string.study_your_note_chapter, it) } ?: stringResource(Res.string.study_your_note), if (tv) 20f else 13f, c.text3)
            WpText(body, if (tv) 22f else 15f, c.text2, book = true, italic = true, maxLines = 4, lineHeight = 1.4f)
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AnswerActions(model: AppModel, book: AskBook, a: AskAnswer) {
    val last = a.moments.lastOrNull() ?: return
    val lastLabel = when {
        a.momentsLabel?.startsWith("His") == true -> stringResource(Res.string.study_read_his_last_scene)
        a.momentsLabel?.startsWith("Her") == true -> stringResource(Res.string.study_read_her_last_scene)
        wp.isPhone -> stringResource(Res.string.study_last_scene)
        else -> stringResource(Res.string.study_read_the_last_scene)
    }
    FlowRow(Modifier.padding(top = 10.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // A TV has no notebook of its own to write to; it reads the reader's notes but doesn't keep new ones.
        if (!model.isTv) {
            val asked = stringResource(Res.string.study_note_asked, a.question, a.title)
            val body = buildString {
                append(asked)
                a.subtitle?.let { append(", $it") }
                a.because?.let { append("\n$it") }
                a.facts.forEach { append("\n· $it") }
            }
            SaveNoteButton(model, book.id, ReaderNoteInput(last.href, last.start, last.end, last.quote.removeSuffix("…"), body, last.chapter),
                stringResource(Res.string.study_save_to_notebook), stringResource(Res.string.study_saved_to_notebook), WpIcons.bookmark, kind = ButtonKind.PRIMARY, compact = false)
        }
        if (!model.isTv && a.written) SaveStudyCard(model, book.id, a, a.question)
        WpButton(lastLabel, { readAt(model, book, last) }, kind = if (model.isTv) ButtonKind.PRIMARY else ButtonKind.SECONDARY, icon = WpIcons.bookOpen)
    }
}

@Composable
internal fun Sources(a: AskAnswer) {
    if (a.chapters.isEmpty()) return
    val chapters = a.chapters.joinToString(", ")
    val from = pluralStringResource(if (a.usedNote) Res.plurals.study_from_chapters_note else Res.plurals.study_from_chapters,
        a.chapters.size, chapters)
    WpText(if (a.written) stringResource(Res.string.study_ai_answer_from, from) else from, if (wp.isTv) 20f else 13f, wp.colors.text3)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TryChips(followUps: List<String>, onAsk: (String) -> Unit) {
    FlowRow(Modifier.padding(top = 12.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(12.dp),
        itemVerticalAlignment = Alignment.CenterVertically) {
        WpText(stringResource(Res.string.study_try), if (wp.isTv) 23f else 15f, wp.colors.text2, weight = FontWeight.SemiBold)
        for (f in followUps) WpChip(f, false, { onAsk(f) })
    }
}

/** The field at the foot of Ask: type a follow-up, or use the microphone where the device can hear. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun FollowUpBar(model: AppModel, onAsk: (String) -> Unit, prompt: String?, modifier: Modifier) {
    val c = wp.colors
    val field = rememberTextFieldState()
    val typing = remember { FocusRequester() }
    val scope = rememberCoroutineScope()
    Column(
        modifier.fillMaxWidth().background(androidx.compose.ui.graphics.Brush.verticalGradient(
            0f to c.canvas.copy(alpha = 0f), 0.35f to c.canvas.copy(alpha = 0.95f), 1f to c.canvas)).padding(start = 16.dp, end = 16.dp, top = 24.dp, bottom = 16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(Modifier.widthIn(max = 720.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            WpField(field, prompt ?: stringResource(Res.string.study_ask_follow_up), Modifier.weight(1f).focusRequester(typing), icon = null,
                onDone = {
                    val q = field.text.toString().trim()
                    if (q.length >= 2) { field.clearText(); onAsk(q) }
                }, height = 56.dp, radius = 28.dp,
                // With a keyboard at hand (the web), typing goes straight into the question.
                autoFocus = wp.device == wordperch.ui.tokens.Device.WEB)
            val draft = field.text.toString().trim()
            if (draft.isNotEmpty()) ToolbarButton(WpIcons.arrowRight, stringResource(Res.string.study_send_question), primary = true) {
                if (draft.length >= 2) { field.clearText(); onAsk(draft) }
            } else if (model.platform.canListen) ToolbarButton(WpIcons.mic, stringResource(Res.string.study_ask_by_voice)) {
                scope.launch { model.platform.listen()?.let(onAsk) }
            }
        }
    }
}

private fun readAt(model: AppModel, book: AskBook, m: AskMoment) {
    model.openPassage(book.id, book.title, "${m.href}#${m.start}", m.quote, m.end)
}
