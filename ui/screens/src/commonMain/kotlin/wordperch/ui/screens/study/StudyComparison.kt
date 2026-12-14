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
import kotlinx.coroutines.CompletableDeferred
import wordperch.client.ApiException
import wordperch.study.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.notebook.SaveParagraphButton
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.settings.money
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.study_asking_model
import wordperch.ui.screens.resources.study_ch_short
import wordperch.ui.screens.resources.study_checking_comparison
import wordperch.ui.screens.resources.study_compare_failed
import wordperch.ui.screens.resources.study_explanations
import wordperch.ui.screens.resources.study_moment_n_of_m
import wordperch.ui.screens.resources.study_next_moment_from
import wordperch.ui.screens.resources.study_previous_moment_from
import wordperch.ui.screens.resources.study_read_source_from
import wordperch.ui.screens.resources.study_recaps
import wordperch.ui.screens.resources.study_save_to_notes
import wordperch.ui.screens.resources.study_stop
import wordperch.ui.screens.resources.study_usage_local
import wordperch.ui.screens.resources.study_usage_reused
import wordperch.ui.screens.resources.study_usage_server
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.study_compare_with
import wordperch.ui.screens.resources.study_compare_not_now
import wordperch.ui.screens.resources.study_compare_for_under
import wordperch.ui.screens.resources.study_compare_for_about
import wordperch.ui.screens.resources.study_compare_uses_plan
import wordperch.ui.screens.resources.study_compare_for_up_to
import wordperch.ui.screens.resources.study_compare_on_account
import wordperch.ui.screens.resources.study_compare_pays_plan
import wordperch.ui.screens.resources.study_compare_pays_credits
import wordperch.ui.screens.resources.study_compare_pays_account
import wordperch.ui.screens.resources.study_compare_detail
import wordperch.ui.screens.resources.study_usage_free_model
import wordperch.ui.screens.resources.study_usage_your_plan
import wordperch.ui.screens.resources.study_usage_your_credits
import wordperch.ui.screens.resources.study_compare_not_compared
import wordperch.ui.screens.resources.study_compare_used
import wordperch.ui.screens.resources.study_compare_request_limit
import wordperch.ui.screens.resources.study_compare_daily_limit
import wordperch.ui.screens.resources.study_compare_consent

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
    // A comparison the reader pays for waits here, prepared but unsent, until they confirm its cost (#67).
    var asking by remember(operation) { mutableStateOf<Pair<PreparedStudy, CompletableDeferred<Boolean>>?>(null) }
    val dismiss = remember { FocusRequester() }
    val currentClose by rememberUpdatedState(close)
    wordperch.ui.kit.BackLayer { currentClose() }
    LaunchedEffect(client, operation) {
        try {
            result = if (restored != null) client.restoreComparison(book.id, restored.plan, page, model.isTv)
                else client.compareStudy(book.id, request, plan, page, selected, operation, model.isTv, confirm = { prepared ->
                    val answer = CompletableDeferred<Boolean>()
                    asking = prepared to answer
                    try { answer.await() } finally { asking = null }
                }) { secondPlan = it }
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) {
            error = comparisonFailure((e as? ApiException)?.code)
        }
    }
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.55f else 1f
    val second = result
    val pending = error == null && second == null
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val title = if (page.mode == "explain") stringResource(Res.string.study_explanations) else stringResource(Res.string.study_recaps)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            if (page.mode == "recap" && book.title.isNotBlank() && !LocalShortPhone.current)
                WpText(book.title, 15f * k, c.text2, maxLines = 1)
            WpText(title, (if (LocalShortPhone.current) 21f else 26f) * k, c.text1,
                Modifier.semantics { heading() }, book = true)
        }
        WpButton(if (pending) stringResource(Res.string.study_stop) else stringResource(Res.string.common_done), close, Modifier.focusRequester(dismiss),
            kind = ButtonKind.SECONDARY, icon = WpIcons.x, compact = true)
    }
    // A TV can have semantic focus without the visible highlight if the button's
    // interaction collector has not mounted when the focus event is sent.
    LaunchedEffect(dismiss) {
        withFrameNanos { }
        dismiss.requestFocus()
    }
    val pendingCost = asking
    if (second == null && pendingCost != null && error == null) {
        ComparisonCost(pendingCost.first, { pendingCost.second.complete(true) }, { pendingCost.second.complete(false) })
    } else if (second == null) {
        WpText(error ?: if (restored != null) stringResource(Res.string.study_checking_comparison) else stringResource(Res.string.study_asking_model, selected.label), 16f * k, c.text2,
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
            secondIndex, { secondIndex = it }, refresh, ::cite, secondPlan?.takeIf { it.onAccount }?.let(::accountUsage))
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
    /** Where an answer from the reader's own account ran and who paid, in place of this server's line (#67). */
    account: String? = null,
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
    val nextFrom = stringResource(Res.string.study_next_moment_from, name)
    val usage = if (page.cached) stringResource(Res.string.study_usage_reused) else account ?: stringResource(Res.string.study_usage_server)
    StudyBand(model, book, compact = short) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            FlowRow(Modifier.weight(1f), maxItemsInEachRow = if (short) 2 else 1,
                horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(3.dp),
                itemVerticalAlignment = Alignment.CenterVertically) {
                WpText(name, (if (short) 16f else 18f) * k, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
                WpText(if (short && !page.cached && account == null) stringResource(Res.string.study_usage_local) else usage, 14f * k, c.text2)
            }
            if (short && answers.size > 1) {
                WpText("${index + 1} / ${answers.size}", 14f, c.text2)
                WpIconButton(WpIcons.chevronRight, nextFrom, { select((index + 1) % answers.size) })
            }
        }
        if (answers.size > 1 && !short) {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween, verticalAlignment = Alignment.CenterVertically) {
                WpIconButton(WpIcons.chevronLeft, stringResource(Res.string.study_previous_moment_from, name), { select((index + answers.size - 1) % answers.size) })
                WpText(stringResource(Res.string.study_moment_n_of_m, index + 1, answers.size), 15f * k, c.text2)
                WpIconButton(WpIcons.chevronRight, nextFrom, { select((index + 1) % answers.size) })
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
            val described = stringResource(Res.string.study_read_source_from, name, item.chapter)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                WpButton(stringResource(Res.string.study_ch_short, item.chapter), {
                    read(item)
                }, Modifier.semantics { contentDescription = described },
                    icon = WpIcons.bookOpen, kind = ButtonKind.SECONDARY, compact = true)
                if (line.canSave(page.mode)) SaveParagraphButton(model, book.id,
                    StudySave(operation, block, "note"), stringResource(Res.string.study_save_to_notes), refresh)
            }
        }
    }
}

/** The prepared comparison's account and cost, and the one button that sends it (#67). Nothing is sent before. */
@Composable
private fun ComparisonCost(plan: PreparedStudy, confirm: () -> Unit, decline: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val k = if (tv) 1.55f else 1f
    val focus = remember { FocusRequester() }
    Column(Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        verticalArrangement = Arrangement.spacedBy(if (tv) 14.dp else 8.dp)) {
        WpText(stringResource(Res.string.study_compare_with, plan.model.toString()), 19f * k, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        WpText(comparisonDetail(plan), 15f * k, c.text2)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            WpButton(comparisonConfirm(plan), confirm, Modifier.focusRequester(focus), compact = true)
            WpButton(stringResource(Res.string.study_compare_not_now), decline, kind = ButtonKind.SECONDARY, compact = true)
        }
    }
    LaunchedEffect(plan.operationId) { withFrameNanos { }; focus.requestFocus() }
}

/** The confirm button for an estimate: "Compare for ~$0.0020", or "Compare for under $0.0001" below what [money] shows. */
private fun compareFor(amount: Long, currency: String) =
    // money(50, …) is the smallest amount money() writes as a figure, its "less than" floor.
    if (amount in 1 until 50) tr(Res.string.study_compare_for_under, money(50, currency))
    else tr(Res.string.study_compare_for_about, money(amount, currency))

private val PreparedStudy.plan get() = billing.endsWith("-plan")

/** The confirm button: what the reader pays, in their own terms. */
internal fun comparisonConfirm(plan: PreparedStudy): String {
    val cost = plan.cost
    val currency = cost?.currency
    return when {
        plan.plan -> tr(Res.string.study_compare_uses_plan, plan.recipient)
        currency != null && cost.estimate != null -> compareFor(cost.estimate!!, currency)
        currency != null && cost.ceiling != null -> tr(Res.string.study_compare_for_up_to, money(cost.ceiling!!, currency))
        else -> tr(Res.string.study_compare_on_account, plan.recipient)
    }
}

/** Who gets the passages and who pays, before the reader confirms. */
internal fun comparisonDetail(plan: PreparedStudy): String {
    val cost = plan.cost
    val currency = cost?.currency
    val pays = when {
        plan.plan -> tr(Res.string.study_compare_pays_plan, plan.recipient)
        currency != null && cost.ceiling != null ->
            tr(Res.string.study_compare_pays_credits, plan.recipient, money(cost.ceiling!!, currency))
        else -> tr(Res.string.study_compare_pays_account, plan.recipient)
    }
    return tr(Res.string.study_compare_detail, plan.recipient, pays)
}

/** An answer's line once it ran on the reader's own account. */
internal fun accountUsage(plan: PreparedStudy): String = when {
    plan.cost?.free == true -> tr(Res.string.study_usage_free_model, plan.recipient)
    plan.plan -> tr(Res.string.study_usage_your_plan, plan.recipient)
    else -> tr(Res.string.study_usage_your_credits, plan.recipient)
}

/** Why there's no second answer. The first always stays. */
internal fun comparisonFailure(code: String?): String = when (code) {
    "intelligence_confirmation_required" -> tr(Res.string.study_compare_not_compared)
    "intelligence_comparison_used" -> tr(Res.string.study_compare_used)
    "intelligence_comparison_limit" -> tr(Res.string.study_compare_request_limit)
    "intelligence_limit_spend" -> tr(Res.string.study_compare_daily_limit)
    "remote_provider_consent_required" -> tr(Res.string.study_compare_consent)
    else -> tr(Res.string.study_compare_failed)
}
