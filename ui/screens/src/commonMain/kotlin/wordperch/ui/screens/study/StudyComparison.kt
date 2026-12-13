package wordperch.ui.screens.study

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import wordperch.study.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.notebook.SaveParagraphButton
import wordperch.ui.screens.reader.operationUuid

/** One explicit choice creates one operation. Resizing or switching answers only changes presentation. */
@Composable
internal fun StudyComparison(
    model: AppModel, book: AskBook, request: StudyRequest, page: StudyPage, plan: PreparedStudy,
    selected: ModelOption, refresh: () -> Unit, restored: ComparisonReturn?,
    read: (StudySource, ComparisonReturn?) -> Unit, close: () -> Unit,
) {
    val client = model.client ?: return
    val primary = plan.answerModel() ?: return
    val operation = remember(plan.operationId, selected.id) { restored?.plan?.operationId ?: operationUuid() }
    var secondPlan by remember(operation) { mutableStateOf(restored?.plan) }
    var result by remember(operation) { mutableStateOf<StudyPage?>(null) }
    var error by remember(operation) { mutableStateOf<String?>(null) }
    var showOther by remember(operation) { mutableStateOf(restored?.showOther ?: true) }
    var firstIndex by remember(operation) { mutableIntStateOf(restored?.firstIndex ?: 0) }
    var secondIndex by remember(operation) { mutableIntStateOf(restored?.secondIndex ?: 0) }
    val dismiss = remember { FocusRequester() }
    val currentClose by rememberUpdatedState(close)
    DisposableEffect(model) {
        val back = { currentClose() }
        model.closeModelChoices = back
        onDispose { if (model.closeModelChoices === back) model.closeModelChoices = null }
    }
    LaunchedEffect(client, operation) {
        try {
            result = if (restored != null) client.restoreComparison(book.id, restored.plan, page, model.isTv)
                else client.compareStudy(book.id, request, plan, page, selected, operation, model.isTv) { secondPlan = it }
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) {
            error = "Couldn’t verify a second answer. Your original is still here."
        }
    }
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.55f else 1f
    val second = result
    val pending = error == null && second == null
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val title = if (page.mode == "explain") "Explanations" else "Recaps"
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            if (page.mode == "recap" && book.title.isNotBlank() && !LocalShortPhone.current)
                WpText(book.title, 15f * k, c.text2, maxLines = 1)
            WpText(title, (if (LocalShortPhone.current) 21f else 26f) * k, c.text1,
                Modifier.semantics { heading() }, book = true)
        }
        WpButton(if (pending) "Stop" else "Done", close, Modifier.focusRequester(dismiss),
            kind = ButtonKind.SECONDARY, icon = WpIcons.x, compact = true)
    }
    // A TV can have semantic focus without the visible highlight if the button's
    // interaction collector has not mounted when the focus event is sent.
    LaunchedEffect(dismiss) {
        withFrameNanos { }
        dismiss.requestFocus()
    }
    if (second == null) {
        WpText(error ?: if (restored != null) "Checking your comparison…" else "Asking ${selected.label}…", 16f * k, c.text2,
            Modifier.semantics { liveRegion = LiveRegionMode.Polite })
    }
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val gap = if (tv) 28.dp else 16.dp
        val wide = maxWidth >= if (tv) 1040.dp else 660.dp
        fun cite(source: StudySource) = read(source, secondPlan?.takeIf { second != null }?.let {
            ComparisonReturn(it, selected, firstIndex, secondIndex, showOther)
        })
        @Composable fun firstAnswer() = ComparisonAnswer(model, book, primary.label, page, plan.operationId,
            firstIndex, { firstIndex = it }, refresh, ::cite)
        @Composable fun otherAnswer(other: StudyPage) = ComparisonAnswer(model, book, selected.label, other, operation,
            secondIndex, { secondIndex = it }, refresh, ::cite)
        if (second != null && wide) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap)) {
                Box(Modifier.weight(1f)) { firstAnswer() }
                Box(Modifier.weight(1f)) { StudyMotion(model, operation) { otherAnswer(second) } }
            }
        } else Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(gap)) {
            if (second != null) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpChip(primary.label, !showOther, { showOther = false })
                WpChip(selected.label, showOther, { showOther = true })
            }
            StudyMotion(model, second != null && showOther) {
                if (second != null && showOther) otherAnswer(second) else firstAnswer()
            }
        }
    }
}

@Composable
private fun ComparisonAnswer(
    model: AppModel, book: AskBook, name: String, page: StudyPage, operation: String,
    index: Int, select: (Int) -> Unit, refresh: () -> Unit, read: (StudySource) -> Unit,
) {
    val c = wp.colors
    val k = if (wp.isTv) 1.55f else 1f
    val answers = page.blocks.withIndex().filter { it.value.ai && it.value.kind != "Question" }
    val (block, line) = answers.getOrNull(index) ?: return
    val source = page.sources[line.sources.first()]
    val detail = line.kind == "Detail"
    val text = if (detail) source.quote else line.text
    val highlight = if (detail) text.indexOf(line.text, ignoreCase = true).takeIf { it >= 0 }
        ?.let { it until it + line.text.length } else null
    val short = LocalShortPhone.current
    val usage = if (page.cached) "Reused · No new request" else "On this server · No charge"
    StudyBand(model, book, compact = short) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            FlowRow(Modifier.weight(1f), maxItemsInEachRow = if (short) 2 else 1,
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(3.dp),
                itemVerticalAlignment = Alignment.CenterVertically) {
                WpText(name, (if (short) 16f else 18f) * k, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                WpText(if (short && !page.cached) "Local · No charge" else usage, 14f * k, c.text2)
            }
            if (short && answers.size > 1) {
                WpText("${index + 1} / ${answers.size}", 14f, c.text2)
                WpIconButton(WpIcons.chevronRight, "Next moment from $name", { select((index + 1) % answers.size) })
            }
        }
        if (answers.size > 1 && !short) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                WpIconButton(WpIcons.chevronLeft, "Previous moment from $name", { select((index + answers.size - 1) % answers.size) })
                WpText("Moment ${index + 1} of ${answers.size}", 15f * k, c.text2)
                WpIconButton(WpIcons.chevronRight, "Next moment from $name", { select((index + 1) % answers.size) })
            }
            StudyMeter(index + 1, answers.size)
        }
        StudyMotion(model, line) {
            WpText(text, (if (short) 18f else if (text.length > 200) 19f else 22f) * k,
                c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, book = true,
                lineHeight = if (short) 1.24f else 1.32f, marks = listOfNotNull(highlight), mark = c.selected)
        }
        for (citation in line.sources.distinct()) {
            val item = page.sources[citation]
            if (!detail && !short) WpText("“${item.quote}”", 16f * k, c.text2, book = true, lineHeight = 1.35f, maxLines = 4)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpButton("Ch. ${item.chapter}", {
                    read(item)
                }, Modifier.semantics { contentDescription = "Read $name’s source in chapter ${item.chapter}" },
                    icon = WpIcons.bookOpen, kind = ButtonKind.SECONDARY, compact = true)
                if (line.canSave(page.mode)) SaveParagraphButton(model, book.id,
                    StudySave(operation, block, "note"), "Save to Notes", refresh)
            }
        }
    }
}
