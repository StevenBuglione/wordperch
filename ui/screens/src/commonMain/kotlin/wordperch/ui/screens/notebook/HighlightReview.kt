package wordperch.ui.screens.notebook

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
import wordperch.ui.screens.i18n.stringResource
import wordperch.study.*
import wordperch.study.providers.InferencePath
import wordperch.client.PersonalModel
import wordperch.client.explainPersonal
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.notes_answer_expired
import wordperch.ui.screens.resources.notes_back_to_notes
import wordperch.ui.screens.resources.notes_changed_detail
import wordperch.ui.screens.resources.notes_chapter_short
import wordperch.ui.screens.resources.notes_check_again
import wordperch.ui.screens.resources.notes_checking_access
import wordperch.ui.screens.resources.notes_choose_model
import wordperch.ui.screens.resources.notes_computer_intro
import wordperch.ui.screens.resources.notes_connection_changed
import wordperch.ui.screens.resources.notes_connection_checking
import wordperch.ui.screens.resources.notes_connection_ended
import wordperch.ui.screens.resources.notes_connection_failed
import wordperch.ui.screens.resources.notes_connection_live
import wordperch.ui.screens.resources.notes_connection_practice
import wordperch.ui.screens.resources.notes_connection_unavailable
import wordperch.ui.screens.resources.notes_detail_to_notice
import wordperch.ui.screens.resources.notes_explain_checking
import wordperch.ui.screens.resources.notes_explain_highlight
import wordperch.ui.screens.resources.notes_explain_unavailable
import wordperch.ui.screens.resources.notes_failed
import wordperch.ui.screens.resources.notes_failed_live
import wordperch.ui.screens.resources.notes_library_unavailable
import wordperch.ui.screens.resources.notes_limit_detail
import wordperch.ui.screens.resources.notes_live_intro
import wordperch.ui.screens.resources.notes_manage_connection
import wordperch.ui.screens.resources.notes_manage_usage
import wordperch.ui.screens.resources.notes_model_simulated
import wordperch.ui.screens.resources.notes_model_using_plan
import wordperch.ui.screens.resources.notes_my_computer
import wordperch.ui.screens.resources.notes_nothing_sent
import wordperch.ui.screens.resources.notes_open_sample
import wordperch.ui.screens.resources.notes_open_usage
import wordperch.ui.screens.resources.notes_original_passage
import wordperch.ui.screens.resources.notes_pending
import wordperch.ui.screens.resources.notes_pending_live
import wordperch.ui.screens.resources.notes_pending_personal
import wordperch.ui.screens.resources.notes_plan_limit
import wordperch.ui.screens.resources.notes_plan_model
import wordperch.ui.screens.resources.notes_practice_intro
import wordperch.ui.screens.resources.notes_practice_reader
import wordperch.ui.screens.resources.notes_practice_settings
import wordperch.ui.screens.resources.notes_practice_title
import wordperch.ui.screens.resources.notes_read_in_chapter
import wordperch.ui.screens.resources.notes_request_declined
import wordperch.ui.screens.resources.notes_request_ended
import wordperch.ui.screens.resources.notes_restore_explanation
import wordperch.ui.screens.resources.notes_save_to_notes
import wordperch.ui.screens.resources.notes_send_for_approval
import wordperch.ui.screens.resources.notes_stop
import wordperch.ui.screens.resources.notes_supporting_passage
import wordperch.ui.screens.resources.notes_unsupported_answer
import wordperch.ui.screens.resources.notes_using_plan
import wordperch.ui.screens.resources.notes_waiting_approval
import wordperch.ui.screens.resources.notes_your_explanation
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.study.AskBook
import wordperch.ui.screens.study.StudyBand
import wordperch.ui.screens.study.StudyMotion
import wordperch.ui.screens.study.temporaryStudyOutage

private fun AppModel.managePlanUsage() {
    runCatching { platform.openUrl("https://chatgpt.com/settings/usage") }
        .onFailure { notice = tr(Res.string.notes_open_usage) }
}

@Composable
internal fun NotesConnection(model: AppModel, live: Boolean) {
    val client = model.client ?: return
    val request = rememberLoad(client, model.session, live) { client.linkedDevices() }
    val link = (request.state as? Load.Ready)?.value?.singleOrNull {
        it.kind == if (live) "notes-chatgpt-lab" else "notes-fixture"
    }
    val ready = link?.online == true && !link.closed && link.choices.isNotEmpty()
    val c = wp.colors
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        WpText(stringResource(if (live) Res.string.notes_using_plan else Res.string.notes_practice_title), 21f, c.text1, weight = FontWeight.SemiBold)
        WpText(stringResource(when {
            request.state is Load.Failed -> Res.string.notes_connection_failed
            request.state !is Load.Ready -> Res.string.notes_connection_checking
            link?.closed == true -> Res.string.notes_connection_ended
            !ready -> Res.string.notes_connection_unavailable
            live -> Res.string.notes_connection_live
            else -> Res.string.notes_connection_practice
        }), 16f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.35f)
        if (!model.fromExplanation && (ready || link?.closed == true))
            WpButton(stringResource(if (ready) Res.string.notes_open_sample else Res.string.notes_back_to_notes), { model.tab("notebook") },
                Modifier.fillMaxWidth(), icon = WpIcons.notebookPen)
        if (request.state is Load.Failed) WpButton(stringResource(Res.string.notes_check_again), request.retry, kind = ButtonKind.SECONDARY)
        if (live) WpButton(stringResource(Res.string.notes_manage_usage), { model.managePlanUsage() }, kind = ButtonKind.SECONDARY, compact = true)
    }
}

/** Own the in-flight request in this view. Leaving cancels it, returning never creates a retry. */
@Composable
internal fun HighlightReview(
    model: AppModel, book: AskBook, note: String, source: StudySource, choices: List<TrialChoice>, refresh: () -> Unit,
    resetScroll: () -> Unit, restored: PreparedStudy?, read: (StudySource, PreparedStudy?) -> Unit,
    settings: (PreparedStudy?) -> Unit, personal: PersonalModel?, close: (Boolean) -> Unit,
) {
    val client = model.client ?: return
    val c = wp.colors
    val short = LocalShortPhone.current
    val target = if (personal != null) HighlightTarget.PERSONAL else HighlightTarget.from(choices.firstOrNull()?.id) ?: return
    val notes = target != HighlightTarget.PRACTICE
    val live = target.path == InferencePath.PLAN
    var picking by remember(choices) { mutableStateOf(notes && restored == null && personal == null) }
    var selected by remember(choices) { mutableStateOf(choices.firstOrNull()) }
    var outcome by remember { mutableStateOf<String?>(null) }
    var operation by remember { mutableStateOf(restored?.operationId ?: personal?.let { operationUuid() }) }
    var plan by remember { mutableStateOf(restored) }
    var result by remember { mutableStateOf<StudyPage?>(null) }
    var failed by remember { mutableStateOf(false) }
    var restoreAttempt by remember { mutableIntStateOf(0) }
    var checkAgain by remember { mutableStateOf(false) }
    val id = operation
    val answer = result
    val point = answer?.blocks?.withIndex()?.firstOrNull { it.value.ai && it.value.kind in setOf("Meaning", "Detail") } // i18n-ignore: block kinds
    val pending = id != null && answer == null && !failed
    val manage = { settings(plan.takeIf { answer != null }) }
    val focus = remember { FocusRequester() }
    val dismiss by rememberUpdatedState { close(operation != null) }
    wordperch.ui.kit.BackLayer { dismiss() }
    LaunchedEffect(id, restoreAttempt) {
        if (id == null) return@LaunchedEffect
        try {
            result = if (restored != null) client.restoreHighlight(book.id, restored, source)
                else if (personal != null) client.explainPersonal(book.id, note, source, personal, id) {
                    plan = it
                    selected = it.answerModel()
                }
                else client.explainOnComputer(book.id, note, source, requireNotNull(selected), id) { plan = it }
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) {
            checkAgain = restored != null && e.temporaryStudyOutage()
            failed = true
            if (notes && restored == null) try {
                outcome = client.linkedDevices().singleOrNull { it.trial?.operation == id }?.trial?.status
            } catch (e: CancellationException) { throw e }
            catch (_: Exception) { /* The reader still sees the conservative failure message. */ }
        }
        resetScroll()
    }
    val heading = stringResource(when {
        restored != null && failed -> Res.string.notes_explain_unavailable
        restored != null && pending -> Res.string.notes_explain_checking
        outcome == "limit" && live -> Res.string.notes_plan_limit
        outcome == "declined" -> Res.string.notes_request_declined
        outcome == "changed" -> Res.string.notes_connection_changed
        failed -> Res.string.notes_request_ended
        pending -> Res.string.notes_waiting_approval
        point?.value?.kind == "Detail" -> Res.string.notes_detail_to_notice
        point != null -> Res.string.notes_your_explanation
        answer != null -> Res.string.notes_original_passage
        picking -> Res.string.notes_choose_model
        else -> Res.string.notes_explain_highlight
    })
    val detail = when {
        checkAgain -> stringResource(Res.string.notes_library_unavailable)
        restored != null && failed -> stringResource(Res.string.notes_answer_expired)
        restored != null && pending -> stringResource(Res.string.notes_checking_access)
        outcome == "declined" -> stringResource(Res.string.notes_nothing_sent)
        outcome == "limit" && live -> stringResource(Res.string.notes_limit_detail)
        outcome == "changed" -> stringResource(Res.string.notes_changed_detail)
        failed && live -> stringResource(Res.string.notes_failed_live)
        failed -> stringResource(Res.string.notes_failed)
        pending && personal != null -> stringResource(Res.string.notes_pending_personal, personal.title, personal.slot + 1)
        pending && live -> stringResource(Res.string.notes_pending_live)
        pending -> stringResource(Res.string.notes_pending)
        answer != null && point == null -> stringResource(Res.string.notes_unsupported_answer)
        answer != null && target == HighlightTarget.PERSONAL -> stringResource(Res.string.notes_supporting_passage, source.chapter)
        answer != null && notes -> stringResource(if (live) Res.string.notes_model_using_plan else Res.string.notes_model_simulated,
            requireNotNull(selected).label)
        live -> stringResource(Res.string.notes_live_intro)
        notes -> stringResource(Res.string.notes_practice_intro)
        answer != null -> stringResource(Res.string.notes_practice_reader)
        else -> stringResource(Res.string.notes_computer_intro)
    }
    val title: @Composable () -> Unit = {
        WpText(heading, if (short) 22f else 25f, c.text1,
            Modifier.semantics { heading(); liveRegion = LiveRegionMode.Polite }, book = true, lineHeight = 1.12f)
    }
    StudyBand(model, book, compact = short) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            if (short) Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                title()
                if (point != null) WpText(detail, 15f, c.text2)
            } else if (target == HighlightTarget.PERSONAL) {
                WpIconView(ProviderIcons.openai, 20f, c.text1)
                WpText(stringResource(Res.string.notes_plan_model, selected?.label ?: personal?.title.orEmpty()), 15f, c.text2,
                    Modifier.weight(1f), weight = FontWeight.Medium)
            } else WpText(stringResource(if (live) Res.string.notes_using_plan else Res.string.notes_my_computer), 15f, c.text2, Modifier.weight(1f), weight = FontWeight.Medium)
            WpButton(stringResource(if (pending) Res.string.notes_stop else if (id == null) Res.string.common_cancel else Res.string.common_done), { dismiss() },
                Modifier.focusRequester(focus), kind = ButtonKind.SECONDARY, icon = WpIcons.x, compact = true)
        }
        if (!short) title()
        if (point != null && point.value.kind != "Detail") StudyMotion(model, point) {
            WpText(point.value.text, if (short) 19f else 22f, c.text1, book = true, lineHeight = 1.32f)
        }
        if (!short || point == null) WpText(detail, 15f, c.text2, lineHeight = 1.35f)
        val mark = answer?.blocks?.singleOrNull { it.ai && it.kind == "Detail" }?.text?.let { text ->
            source.quote.indexOf(text, ignoreCase = true).takeIf { it >= 0 }?.let { it until it + text.length }
        }
        WpText(source.quote, if (point == null) 19f else 17f, if (point == null) c.text1 else c.text2, book = true,
            lineHeight = 1.35f, marks = listOfNotNull(mark), mark = c.selected)
        if (id == null && live && short) WpText(stringResource(Res.string.notes_using_plan), 15f, c.text2)
        if (!pending) FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(if (short) 7.dp else 14.dp)) {
            if (id == null && notes) {
                if (picking) {
                    for (choice in choices) WpButton(choice.label, {
                        selected = choice
                        picking = false
                        resetScroll()
                    }, kind = ButtonKind.SECONDARY, compact = true)
                } else WpButton(requireNotNull(selected).label, { picking = true }, kind = ButtonKind.SECONDARY,
                    compact = true, icon = WpIcons.chevronRight)
            }
            if (id == null && !picking) WpButton(stringResource(Res.string.notes_send_for_approval), {
                if (operation == null) { operation = operationUuid(); resetScroll() }
            }, if (short && notes) Modifier else Modifier.fillMaxWidth(), icon = WpIcons.arrowRight)
            if (id != null) {
                if (checkAgain && restored != null) WpButton(stringResource(Res.string.notes_restore_explanation), {
                    checkAgain = false
                    failed = false
                    restoreAttempt++
                }, compact = true)
                val readIn = stringResource(Res.string.notes_read_in_chapter, source.chapter)
                WpButton(stringResource(Res.string.notes_chapter_short, source.chapter), {
                    read(source, plan.takeIf { answer != null })
                }, Modifier.semantics { contentDescription = readIn },
                    kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
                if (point != null && point.value.canSave("explain"))
                    SaveParagraphButton(model, book.id, StudySave(id, point.index, "note"), stringResource(Res.string.notes_save_to_notes), refresh)
            }
            // Keep the primary action in reach above the home indicator on a landscape phone.
            if (notes && short) ConnectionActions(model, live, outcome == "limit", manage)
        }
        if (!pending && notes && !short) FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp)) {
            ConnectionActions(model, live, outcome == "limit", manage)
        }
    }
    LaunchedEffect(focus) { withFrameNanos { }; focus.requestFocus() }
}

@Composable
private fun ConnectionActions(model: AppModel, live: Boolean, limited: Boolean, manage: () -> Unit) {
    if (live) WpButton(stringResource(Res.string.notes_manage_usage), { model.managePlanUsage() },
        kind = if (limited) ButtonKind.PRIMARY else ButtonKind.SECONDARY, compact = true)
    WpButton(stringResource(if (live) Res.string.notes_manage_connection else Res.string.notes_practice_settings), manage, kind = ButtonKind.SECONDARY, compact = true)
}
