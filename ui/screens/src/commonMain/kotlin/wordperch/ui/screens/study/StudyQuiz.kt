package wordperch.ui.screens.study

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.AskAnswer
import wordperch.study.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.notebook.SaveStudyCard
import wordperch.ui.screens.settings.ModelPicker
import kotlin.math.roundToInt
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.study_another_round
import wordperch.ui.screens.resources.study_answer
import wordperch.ui.screens.resources.study_answer_from_memory
import wordperch.ui.screens.resources.study_chapter
import wordperch.ui.screens.resources.study_check_order
import wordperch.ui.screens.resources.study_clear
import wordperch.ui.screens.resources.study_continue
import wordperch.ui.screens.resources.study_correct
import wordperch.ui.screens.resources.study_did_you_remember
import wordperch.ui.screens.resources.study_from_chapter
import wordperch.ui.screens.resources.study_got_it
import wordperch.ui.screens.resources.study_marked_for_review
import wordperch.ui.screens.resources.study_n_correct
import wordperch.ui.screens.resources.study_n_of_m
import wordperch.ui.screens.resources.study_not_quite
import wordperch.ui.screens.resources.study_questions
import wordperch.ui.screens.resources.study_quick_quiz
import wordperch.ui.screens.resources.study_quiz_all_correct
import wordperch.ui.screens.resources.study_quiz_changed
import wordperch.ui.screens.resources.study_quiz_complete
import wordperch.ui.screens.resources.study_quiz_perfect
import wordperch.ui.screens.resources.study_quiz_position
import wordperch.ui.screens.resources.study_quiz_position_ai
import wordperch.ui.screens.resources.study_quiz_practice
import wordperch.ui.screens.resources.study_quiz_revisiting
import wordperch.ui.screens.resources.study_read_passage_in_chapter
import wordperch.ui.screens.resources.study_recent_rounds
import wordperch.ui.screens.resources.study_recent_rounds_inline
import wordperch.ui.screens.resources.study_remembered
import wordperch.ui.screens.resources.study_resume
import wordperch.ui.screens.resources.study_reveal_answer
import wordperch.ui.screens.resources.study_review
import wordperch.ui.screens.resources.study_see_results
import wordperch.ui.screens.resources.study_selected
import wordperch.ui.screens.resources.study_skill_attribution
import wordperch.ui.screens.resources.study_skill_cause
import wordperch.ui.screens.resources.study_skill_choice
import wordperch.ui.screens.resources.study_skill_cloze
import wordperch.ui.screens.resources.study_skill_match
import wordperch.ui.screens.resources.study_skill_sequence
import wordperch.ui.screens.resources.study_skill_true_false
import wordperch.ui.screens.resources.study_sync_failed
import wordperch.ui.screens.resources.study_type_answer
import wordperch.ui.screens.resources.study_up_to_questions
import wordperch.ui.screens.resources.study_worth_another_look
import wordperch.ui.screens.resources.study_you_put
import wordperch.ui.screens.resources.study_you_wrote
import wordperch.ui.screens.resources.study_your_answer
import wordperch.ui.screens.resources.study_your_answer_wrong
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource

@Composable
private fun skill(name: String) = when (name) {
    "Cloze" -> stringResource(Res.string.study_skill_cloze)
    "TrueFalse" -> stringResource(Res.string.study_skill_true_false)
    "Cause" -> stringResource(Res.string.study_skill_cause)
    "Sequence" -> stringResource(Res.string.study_skill_sequence)
    "Match" -> stringResource(Res.string.study_skill_match)
    "Choice" -> stringResource(Res.string.study_skill_choice)
    "Attribution" -> stringResource(Res.string.study_skill_attribution)
    else -> name
}

@Composable
internal fun QuizSession(
    model: AppModel, book: AskBook, initial: StudyPage, request: StudyRequest, change: (StudyRequest) -> Unit,
    resetScroll: () -> Unit, refresh: () -> Unit, restoredCursor: Int?,
    read: (StudySource, Int) -> Unit, done: () -> Unit,
) {
    val tv = wp.isTv
    val c = wp.colors
    val k = if (tv) 1.56f else 1f
    val short = LocalShortPhone.current
    val wide = !wp.isPhone && !short && request.noteId == null
    val scope = rememberCoroutineScope()
    var page by remember(initial) { mutableStateOf(initial) }
    var at by remember(initial) { mutableIntStateOf(restoredCursor ?: initial.results.size) }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf(false) }
    var conflict by remember { mutableStateOf(false) }
    val total = page.questions.size
    val first = remember { FocusRequester() }
    val manager = LocalFocusManager.current
    if (conflict) {
        WpText(stringResource(Res.string.study_quiz_changed), 21f * k, c.text1)
        WpButton(stringResource(Res.string.study_continue), { change(resumeQuiz()) })
        return
    }
    if (at >= total) {
        val missed = page.questions.filterIndexed { n, _ -> !page.results[n] }
        var nextChoice by remember(request) { mutableStateOf(request.choice) }
        StudyColumns(main = {
            StudyBand(model, book) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(20.dp)) {
                    QuizScore(total - missed.size, total, model.reduceMotion)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        WpText(if (missed.isEmpty()) stringResource(Res.string.study_quiz_perfect) else stringResource(Res.string.study_quiz_complete), 16f * k, c.text2, weight = FontWeight.Medium)
                        WpText(stringResource(Res.string.study_n_of_m, total - missed.size, total), 40f * k, c.text1, Modifier.semantics { heading() }, book = true)
                    }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpButton(stringResource(Res.string.common_done), done, Modifier.focusRequester(first))
                    WpButton(stringResource(Res.string.study_another_round), {
                        change(request.copy(choice = nextChoice, count = page.requested ?: request.count, restart = true))
                    }, kind = ButtonKind.SECONDARY)
                }
                // A model choice affects the next round only. Never start a request from this picker.
                ModelPicker(model, "quiz", nextChoice, { nextChoice = it })
                LaunchedEffect(Unit) {
                    if (tv) {
                        withFrameNanos { }
                        first.requestFocus()
                    }
                }
            }
            if (short && page.record.recent.size > 1) {
                val scores = page.record.recent.take(4).reversed().joinToString("   ·   ")
                WpText(stringResource(Res.string.study_recent_rounds_inline, scores), 14f, c.text2)
            } else if (page.record.recent.size > 1) {
                WpText(stringResource(Res.string.study_recent_rounds), 15f * k, c.text2, weight = FontWeight.SemiBold)
                Row(Modifier.widthIn(max = if (tv) 760.dp else 440.dp).fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Bottom) {
                    page.record.recent.take(5).reversed().forEachIndexed { i, score ->
                        val hits = score.substringBefore('/').toIntOrNull() ?: return@forEachIndexed
                        val count = score.substringAfter('/').toIntOrNull()?.takeIf { it > 0 } ?: return@forEachIndexed
                        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Box(Modifier.fillMaxWidth().height((4 + 43 * k * hits / count).dp)
                                .background(if (i == minOf(page.record.recent.size, 5) - 1) c.text1 else c.selected, RoundedCornerShape(5.dp)))
                            WpText(score, 14f * k, c.text2, maxLines = 1)
                        }
                    }
                }
            }
        }, side = {
            if (missed.isNotEmpty()) {
                WpText(stringResource(Res.string.study_worth_another_look), (if (short) 20f else 24f) * k, c.text1,
                    Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                for ((number, item) in missed.withIndex()) key(number) {
                    val ref = page.sources[item.source]
                    Column(verticalArrangement = Arrangement.spacedBy(if (short) 6.dp else 10.dp)) {
                        WpText(skill(item.kind), 15f * k, c.text2, weight = FontWeight.Medium)
                        WpText(item.prompt, (if (wide) 24f else 19f) * k, c.text1, book = true, lineHeight = 1.3f)
                        WpText(item.correct.joinToString("  →  ") { item.options[it] }, 17f * k, c.text1, weight = FontWeight.Medium)
                        StudySourceActions(model, book, ref, item, refresh) { read(ref, total) }
                    }
                }
            } else {
                WpText(book.title, 19f * k, c.text2, maxLines = 2)
                WpText(stringResource(Res.string.study_quiz_all_correct), 24f * k, c.text1, book = true)
            }
        })
        return
    }
    key(at) {
        val q = page.questions[at]
        val source = page.sources[q.source]
        val ordered = q.kind == "Match" || q.kind == "Sequence"
        val recall = q.options.size == 1
        var picks by remember { mutableStateOf(emptyList<Int>()) }
        var revealed by remember { mutableStateOf(false) }
        var typing by remember { mutableStateOf(false) }
        val typed = rememberTextFieldState()
        val finished = page.results.getOrNull(at)
        val feedback = finished != null
        val next = remember { FocusRequester() }
        fun send(choice: List<Int>) {
            if (busy || feedback) return
            busy = true
            error = false
            scope.launch {
                try {
                    val update = checkNotNull(model.client).study(book.id,
                        StudyRequest("grade", session = page.session, index = at, picks = choice), tv)
                    if (update.session != page.session || update.results.size <= at) conflict = true
                    else { page = update; resetScroll() }
                } catch (cancelled: CancellationException) { throw cancelled }
                catch (_: Exception) { error = true }
                finally { busy = false }
            }
        }
        val proceed = {
            at = page.results.size
            resetScroll()
        }
        val header = if (request.noteId != null) stringResource(Res.string.study_quiz_practice) else stringResource(Res.string.study_quick_quiz)
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            if (wide) {
                val width = if (tv) 92.dp else 62.dp
                WpCover(book.title, dimensions = DpSize(width, width * 1.5f), radius = 7.dp) { CoverArt(model, book.id) }
            }
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                if (!short && request.noteId == null) WpText(book.title, 15f * k, c.text2, maxLines = 1)
                WpText(header, (if (short) 20f else if (wide) 39f else 26f) * k, c.text1,
                    Modifier.semantics { heading() }, weight = FontWeight.SemiBold, maxLines = 1)
            }
            if (at == 0 && !feedback && total < 3) {
                // A short reading window cannot fill any of the preset sizes.
                WpText(pluralStringResource(Res.plurals.study_questions, total, total), 15f * k, c.text2)
            } else if (at == 0 && page.chapter == null && request.noteId == null && !feedback) {
                listOf(3, 5, 10).forEach { size ->
                    val upTo = pluralStringResource(Res.plurals.study_up_to_questions, size, size)
                    WpChip("$size", (page.requested ?: request.count) == size, {
                        if (!busy && size != (page.requested ?: request.count)) change(request.copy(count = size, restart = true))
                    }, Modifier.semantics { contentDescription = upTo })
                }
            } else WpText(stringResource(Res.string.study_n_correct, page.results.count { it }), 16f * k, c.text2)
        }
        StudyMeter(at + 1, total)
        StudyMotion(model, at) {
            StudyColumns(main = {
                StudyBand(model, book, if (wide) Modifier.heightIn(min = if (tv) 300.dp else 210.dp) else Modifier) {
                    val position = if (q.ai) Res.string.study_quiz_position_ai else Res.string.study_quiz_position
                    WpText(stringResource(position, at + 1, total, skill(q.kind)), 15f * k, c.text2, weight = FontWeight.Medium)
                    WpText(q.prompt, (if (short || q.prompt.length > 130) 19f else if (wide) 30f else 26f) * k, c.text1,
                        Modifier.semantics { heading() }, book = true, lineHeight = 1.3f)
                    if (recall && (feedback || revealed)) {
                        WpText(stringResource(Res.string.study_answer), 15f * k, c.text2, weight = FontWeight.SemiBold)
                        WpText(q.options.first(), 21f * k, c.text1, book = true, lineHeight = 1.35f)
                    }
                }
                // Choices keep the other column, so their verdict sits under the question. A recall question
                // has nothing beside it, so its verdict goes there instead.
                if (finished != null && !recall) QuizFeedback(model, book, q, source, finished, false, page.results.size == total,
                    next, k, refresh, read = { read(source, at) }, proceed = proceed)
                else if (!feedback && !revealed && page.record.weak.contains(q.kind))
                    WpText(stringResource(Res.string.study_quiz_revisiting), 14f * k, c.text2)
            }, side = {
                when {
                    recall && finished != null -> QuizFeedback(model, book, q, source, finished, true, page.results.size == total,
                        next, k, refresh, read = { read(source, at) }, proceed = proceed)
                    recall && revealed -> {
                        if (typed.text.isNotBlank()) WpText(stringResource(Res.string.study_you_wrote, typed.text.toString()), 17f * k, c.text2)
                        WpText(stringResource(Res.string.study_did_you_remember), 17f * k, c.text1, weight = FontWeight.SemiBold)
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            WpButton(stringResource(Res.string.study_got_it), { send(listOf(0)) }, Modifier.focusRequester(next), enabled = !busy, icon = WpIcons.check)
                            WpButton(stringResource(Res.string.study_review), { send(listOf(1)) }, kind = ButtonKind.SECONDARY, enabled = !busy, icon = WpIcons.rotateCcw)
                        }
                    }
                    recall -> {
                        WpText(stringResource(Res.string.study_answer_from_memory), 16f * k, c.text2)
                        // Typing is a choice, never the way to answer. A TV has no keyboard to offer.
                        if (typing && !tv) WpField(typed, stringResource(Res.string.study_your_answer), Modifier.fillMaxWidth(), icon = null, lines = 3, autoFocus = true)
                        WpButton(stringResource(Res.string.study_reveal_answer), { manager.clearFocus(); revealed = true }, Modifier.focusRequester(first), icon = WpIcons.eye)
                        if (!typing && !tv) WpButton(stringResource(Res.string.study_type_answer), { typing = true }, kind = ButtonKind.SECONDARY, icon = WpIcons.type, compact = true)
                    }
                    else -> QuizChoices(q, picks, finished, busy, ordered, first, k, wide,
                        tap = { i ->
                            if (ordered) picks = if (i in picks) picks - i else picks + i
                            else { picks = listOf(i); send(picks) }
                        },
                        check = { send(picks) }, clear = { picks = emptyList() })
                }
                // StudyColumns measures its panes before composing them. Request focus in the pane,
                // once the selected answer or feedback control has joined the focus tree.
                LaunchedEffect(feedback, revealed) {
                    if (tv) (if (feedback || revealed) next else first).requestFocus()
                }
                if (error) {
                    WpText(stringResource(Res.string.study_sync_failed), 15f * k, c.text2)
                    WpButton(stringResource(Res.string.study_resume), { change(resumeQuiz()) }, kind = ButtonKind.SECONDARY)
                }
            })
        }
    }
}

private enum class Tile { Open, Picked, Right, Wrong, Spent }

/** Answers as large tiles. After grading they stay in place, locked, with the right answer marked. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun QuizChoices(
    q: Challenge, picks: List<Int>, finished: Boolean?, busy: Boolean, ordered: Boolean, first: FocusRequester,
    k: Float, wide: Boolean, tap: (Int) -> Unit, check: () -> Unit, clear: () -> Unit,
) {
    val graded = finished != null
    val binary = q.kind == "TrueFalse" && q.options.size == 2
    // After grading, an order is shown as it should be, each passage numbered by its place.
    val shown = if (graded && ordered) q.correct else q.options.indices.toList()
    @Composable
    fun tile(i: Int, n: Int, modifier: Modifier) {
        val placed = picks.indexOf(i)
        val state = when {
            !graded -> if (i in picks) Tile.Picked else Tile.Open
            ordered -> Tile.Right
            i in q.correct -> Tile.Right
            i in picks -> Tile.Wrong
            else -> Tile.Spent
        }
        val badge = when {
            ordered && graded -> "${q.correct.indexOf(i) + 1}"
            ordered && placed >= 0 -> "${placed + 1}"
            // An unplaced passage has no letter, which would read as a place in the order.
            ordered -> ""
            else -> ('A' + i).toString()
        }
        val note = when {
            ordered && graded && picks.isNotEmpty() && placed != q.correct.indexOf(i) -> stringResource(Res.string.study_you_put, placed + 1)
            ordered -> null
            state == Tile.Right && i in picks -> stringResource(Res.string.study_your_answer)
            state == Tile.Right -> stringResource(Res.string.study_answer)
            state == Tile.Wrong -> stringResource(Res.string.study_your_answer)
            else -> null
        }
        AnswerTile(q.options[i], badge, state, note, centered = binary, k = k, wide = wide,
            modifier = if (n == 0 && !graded) modifier.focusRequester(first) else modifier,
            onTap = if (graded) null else ({ if (!busy) tap(i) }))
    }
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (wp.isTv) 14.dp else 10.dp)) {
        if (binary) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(if (wp.isTv) 18.dp else 12.dp)) {
            shown.forEachIndexed { n, i -> tile(i, n, Modifier.weight(1f).fillMaxHeight()) }
        } else shown.forEachIndexed { n, i -> tile(i, n, Modifier.fillMaxWidth()) }
        if (ordered && !graded) FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpButton(stringResource(Res.string.study_check_order), check, enabled = picks.size == q.options.size && !busy)
            WpButton(stringResource(Res.string.study_clear), clear, kind = ButtonKind.SECONDARY, icon = WpIcons.rotateCcw, enabled = picks.isNotEmpty() && !busy)
        }
    }
}

@Composable
private fun AnswerTile(
    text: String, badge: String, state: Tile, note: String?, centered: Boolean, k: Float, wide: Boolean,
    modifier: Modifier, onTap: (() -> Unit)?,
) {
    val c = wp.colors
    val tv = wp.isTv
    val interaction = rememberInteraction()
    val lit = interaction.focused && onTap != null
    val ink = when {
        lit -> c.textOnPrimary
        state == Tile.Spent || state == Tile.Wrong -> c.text2
        else -> c.text1
    }
    val shape = RoundedCornerShape(if (tv) 24.dp else 18.dp)
    val described = when (state) {
        Tile.Right -> note ?: stringResource(Res.string.study_correct)
        Tile.Wrong -> stringResource(Res.string.study_your_answer_wrong)
        Tile.Picked -> stringResource(Res.string.study_selected)
        else -> null
    }
    val yours = stringResource(Res.string.study_your_answer)
    Row(modifier.heightIn(min = if (tv) 96.dp else if (centered) 72.dp else 56.dp).clip(shape)
        .semantics(mergeDescendants = true) {
            selected = state == Tile.Picked || note == yours
            described?.let { stateDescription = it }
        }
        .wpTap(interaction, onTap)
        .background(when {
            lit -> c.primary
            state == Tile.Picked -> c.selected
            state == Tile.Spent -> c.fill1.copy(alpha = c.fill1.alpha * 0.5f)
            else -> c.fill1
        })
        .then(if (state == Tile.Right && !lit) Modifier.border(2.dp, c.text1, shape) else Modifier)
        .padding(horizontal = if (tv) 26.dp else if (wide) 20.dp else 16.dp, vertical = if (tv) 18.dp else 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(14.dp, if (centered) Alignment.CenterHorizontally else Alignment.Start)) {
        if (!centered || state == Tile.Right || state == Tile.Wrong) {
            val mark = state == Tile.Right || state == Tile.Wrong
            Box(Modifier.size(if (tv) 48.dp else 32.dp).background(if (state == Tile.Right && !lit) c.text1 else ink.copy(alpha = 0.12f), CircleShape),
                contentAlignment = Alignment.Center) {
                when {
                    mark && badge.toIntOrNull() == null ->
                        WpIconView(if (state == Tile.Right) WpIcons.check else WpIcons.x, (if (tv) 24f else 17f), if (state == Tile.Right && !lit) c.canvas else ink)
                    else -> WpText(badge, 15f * k, if (state == Tile.Right && !lit) c.canvas else ink, weight = FontWeight.SemiBold)
                }
            }
        }
        WpText(text, (if (centered) 22f else if (wide) 19f else 17f) * k, ink,
            if (centered) Modifier else Modifier.weight(1f), lineHeight = 1.35f,
            weight = if (centered) FontWeight.SemiBold else FontWeight.Normal)
        if (note != null && !centered) WpText(note, 13f * k, if (lit) ink else c.text2, weight = FontWeight.Medium, maxLines = 1)
    }
}

/** Right after an answer: the verdict, why, and the passage it comes from. */
@Composable
private fun QuizFeedback(
    model: AppModel, book: AskBook, q: Challenge, source: StudySource, right: Boolean, recall: Boolean, last: Boolean,
    next: FocusRequester, k: Float, refresh: () -> Unit, read: () -> Unit, proceed: () -> Unit,
) {
    val c = wp.colors
    val tv = wp.isTv
    val ordered = q.kind == "Match" || q.kind == "Sequence"
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(if (tv) 28.dp else 22.dp)).background(c.fill1)
        .padding(if (tv) 28.dp else 18.dp), verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 12.dp)) {
        Row(Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Box(Modifier.size(if (tv) 44.dp else 30.dp).background(if (right) c.text1 else c.fill2, CircleShape), contentAlignment = Alignment.Center) {
                WpIconView(if (right) WpIcons.check else if (recall) WpIcons.rotateCcw else WpIcons.x, if (tv) 22f else 16f,
                    if (right) c.canvas else c.text1)
            }
            WpText(when {
                recall && right -> stringResource(Res.string.study_remembered)
                recall -> stringResource(Res.string.study_marked_for_review)
                right -> stringResource(Res.string.study_correct)
                else -> stringResource(Res.string.study_not_quite)
            }, 22f * k, c.text1, weight = FontWeight.SemiBold)
        }
        val why = q.why.trim().takeIf { !ordered && it.isNotBlank() && it != q.options.firstOrNull() && it != source.quote }
        why?.let { WpText(it.clipped(280), 18f * k, c.text2, book = true, lineHeight = 1.4f) }
        // The passage the answer comes from, unless the question already shows all of it.
        if (!ordered && !q.prompt.contains(source.quote)) Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min),
            horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            Box(Modifier.fillMaxHeight().width(3.dp).background(c.text3, CircleShape))
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                WpText(stringResource(Res.string.study_from_chapter, source.chapter), 13f * k, c.text3, weight = FontWeight.Medium)
                WpText("“${source.quote.clipped(240)}”", 17f * k, c.text1, book = true, italic = true, lineHeight = 1.42f)
            }
        }
        StudySourceActions(model, book, source, q, refresh, read)
        WpButton(if (last) stringResource(Res.string.study_see_results) else stringResource(Res.string.study_continue), proceed, Modifier.focusRequester(next), icon = WpIcons.arrowRight)
    }
}

@Composable
private fun StudySourceActions(model: AppModel, book: AskBook, ref: StudySource, q: Challenge, refresh: () -> Unit, read: () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val described = stringResource(Res.string.study_read_passage_in_chapter, ref.chapter)
        WpButton(stringResource(Res.string.study_chapter, ref.chapter), read, Modifier.semantics { contentDescription = described },
            kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
        // An ordering or matching answer spans several passages, so as a card it would cite only the first.
        if (!model.isTv && q.kind !in setOf("Sequence", "Match")) SaveStudyCard(model, book.id, AskAnswer("", title = stringResource(Res.string.study_review),
            facts = listOf(q.correct.joinToString("  →  ") { q.options[it] }), moments = listOf(ref.moment())), q.prompt.clipped(350), refresh)
    }
}

@Composable
private fun QuizScore(correct: Int, total: Int, still: Boolean) {
    val ink = wp.colors.text1
    val track = wp.colors.fill2
    val sweep = remember(correct, total, still) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(sweep) { if (!still) sweep.animateTo(1f, tween(Motion.EMPHASIS)) }
    val tv = wp.isTv
    Box(Modifier.size(if (tv) 152.dp else 88.dp), contentAlignment = Alignment.Center) {
        androidx.compose.foundation.Canvas(Modifier.fillMaxSize().padding(6.dp)) {
            val style = androidx.compose.ui.graphics.drawscope.Stroke(width = size.width / 13f, cap = androidx.compose.ui.graphics.StrokeCap.Round)
            drawCircle(track, style = style)
            drawArc(ink, -90f, 360f * sweep.value * correct / total, false, style = style)
        }
        WpText("${(100f * correct / total).roundToInt()}%", if (tv) 32f else 19f, ink, weight = FontWeight.SemiBold)
    }
}
