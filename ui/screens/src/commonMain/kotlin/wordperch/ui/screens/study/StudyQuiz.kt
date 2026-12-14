package wordperch.ui.screens.study

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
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

private fun skill(name: String) = when (name) {
    "Cloze" -> "Missing word"
    "TrueFalse" -> "True or false"
    "Cause" -> "Cause and effect"
    "Sequence" -> "Reading order"
    "Match" -> "Match chapters"
    "Choice" -> "Word choice"
    "Attribution" -> "Who said it?"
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
        WpText("This quiz changed on another device.", 21f * k, c.text1)
        WpButton("Continue", { change(resumeQuiz()) })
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
                        WpText(if (missed.isEmpty()) "Perfect round" else "Quiz complete", 16f * k, c.text2, weight = FontWeight.Medium)
                        WpText("${total - missed.size} of $total", 40f * k, c.text1, Modifier.semantics { heading() }, book = true)
                    }
                }
                FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    WpButton("Done", done, Modifier.focusRequester(first))
                    WpButton("Another round", {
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
                WpText("Recent rounds    $scores", 14f, c.text2)
            } else if (page.record.recent.size > 1) {
                WpText("Recent rounds", 15f * k, c.text2, weight = FontWeight.SemiBold)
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
                WpText("Worth another look", (if (short) 20f else 24f) * k, c.text1,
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
                WpText("You answered every question correctly.", 24f * k, c.text1, book = true)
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
        val header = if (request.noteId != null) "Practice" else "Quick quiz"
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
                WpText(if (total == 1) "1 question" else "$total questions", 15f * k, c.text2)
            } else if (at == 0 && page.chapter == null && request.noteId == null && !feedback) {
                listOf(3, 5, 10).forEach { size ->
                    WpChip("$size", (page.requested ?: request.count) == size, {
                        if (!busy && size != (page.requested ?: request.count)) change(request.copy(count = size, restart = true))
                    }, Modifier.semantics { contentDescription = "Up to $size questions" })
                }
            } else WpText("${page.results.count { it }} correct", 16f * k, c.text2)
        }
        StudyMeter(at + 1, total)
        StudyMotion(model, at) {
            StudyColumns(main = {
                StudyBand(model, book, if (wide) Modifier.heightIn(min = if (tv) 300.dp else 210.dp) else Modifier) {
                    val origin = if (q.ai) "  ·  AI" else ""
                    WpText("${at + 1} of $total   ·   ${skill(q.kind)}$origin", 15f * k, c.text2, weight = FontWeight.Medium)
                    WpText(q.prompt, (if (short || q.prompt.length > 130) 19f else if (wide) 30f else 26f) * k, c.text1,
                        Modifier.semantics { heading() }, book = true, lineHeight = 1.3f)
                    if (feedback || revealed) {
                        val result = q.correct.joinToString("  →  ") { q.options[it] }
                        WpText(when (finished) { true -> "Correct"; false -> "Worth another look"; null -> "Compare your answer" },
                            16f * k, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, weight = FontWeight.SemiBold)
                        WpText(result, 18f * k, c.text1, lineHeight = 1.4f)
                    }
                }
                if (!feedback && !revealed && page.record.weak.contains(q.kind))
                    WpText("Revisiting a skill from your last quiz", 14f * k, c.text2)
            }, side = {
                when {
                    feedback -> {
                        WpButton(if (page.results.size == total) "See results" else "Next question", {
                            at = page.results.size
                            resetScroll()
                        }, Modifier.focusRequester(next), icon = WpIcons.arrowRight)
                        if (q.why != q.options.firstOrNull()) WpText(q.why, 18f * k, c.text2, book = true, lineHeight = 1.4f)
                        StudySourceActions(model, book, source, q, refresh) { read(source, at) }
                    }
                    recall && revealed -> {
                        if (typed.text.isNotBlank()) WpText("You wrote “${typed.text}”", 17f * k, c.text2)
                        if (q.why != q.options.first()) WpText(q.why, 16f * k, c.text2, book = true)
                        Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            WpButton("Got it", { send(listOf(0)) }, Modifier.focusRequester(next), enabled = !busy)
                            WpButton("Review", { send(listOf(1)) }, kind = ButtonKind.SECONDARY, enabled = !busy)
                        }
                    }
                    recall -> {
                        if (!tv) WpField(typed, "Your answer, if you like", Modifier.fillMaxWidth(), icon = null, lines = 3)
                        WpButton("Reveal answer", { manager.clearFocus(); revealed = true }, Modifier.focusRequester(first))
                    }
                    else -> {
                        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(9.dp)) {
                            q.options.forEachIndexed { i, option ->
                                val interaction = rememberInteraction()
                                val selected = i in picks
                                val lit = interaction.focused
                                val ink = if (lit) c.textOnPrimary else c.text1
                                Row(Modifier.fillMaxWidth().then(if (i == 0) Modifier.focusRequester(first) else Modifier)
                                    .clip(RoundedCornerShape(18.dp)).semantics { this.selected = selected }
                                    .wpTap(interaction, {
                                        if (busy) return@wpTap
                                        if (ordered) picks = if (selected) picks - i else picks + i
                                        else { picks = listOf(i); send(picks) }
                                    }).background(when { lit -> c.primary; selected -> c.selected; else -> c.fill1 })
                                    .padding(if (tv) 24.dp else if (wide) 20.dp else 14.dp), verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                    Box(Modifier.size(if (tv) 48.dp else 31.dp).background(ink.copy(alpha = 0.12f), CircleShape),
                                        contentAlignment = Alignment.Center) {
                                        WpText(if (ordered && selected) "${picks.indexOf(i)+1}" else ('A' + i).toString(), 15f * k, ink)
                                    }
                                    WpText(option, (if (wide) 19f else 17f) * k, ink, Modifier.weight(1f), lineHeight = 1.35f)
                                }
                            }
                            if (ordered) WpButton("Check order", { send(picks) }, enabled = picks.size == q.options.size && !busy)
                        }
                    }
                }
                // StudyColumns measures its panes before composing them. Request focus in the pane,
                // once the selected answer or feedback control has joined the focus tree.
                LaunchedEffect(feedback, revealed) {
                    if (tv) (if (feedback || revealed) next else first).requestFocus()
                }
                if (error) {
                    WpText("Couldn’t sync this answer. Try again or resume the latest quiz.", 15f * k, c.text2)
                    WpButton("Resume", { change(resumeQuiz()) }, kind = ButtonKind.SECONDARY)
                }
            })
        }
    }
}

@Composable
private fun StudySourceActions(model: AppModel, book: AskBook, ref: StudySource, q: Challenge, refresh: () -> Unit, read: () -> Unit) {
    FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpButton("Chapter ${ref.chapter}", read,
            kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
        // An ordering or matching answer spans several passages, so as a card it would cite only the first.
        if (!model.isTv && q.kind !in setOf("Sequence", "Match")) SaveStudyCard(model, book.id, AskAnswer("", title = "Review",
            facts = listOf(q.correct.joinToString("  →  ") { q.options[it] }), moments = listOf(ref.moment())), q.prompt.take(350), refresh)
    }
}

@Composable
private fun QuizScore(correct: Int, total: Int, still: Boolean) {
    val ink = wp.colors.text1
    val track = wp.colors.fill2
    val sweep = remember(correct, total, still) { Animatable(if (still) 1f else 0f) }
    LaunchedEffect(sweep) { if (!still) sweep.animateTo(1f, tween(540)) }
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
