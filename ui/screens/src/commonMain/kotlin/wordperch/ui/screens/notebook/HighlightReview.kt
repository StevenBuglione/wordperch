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
import wordperch.study.*
import wordperch.study.providers.InferencePath
import wordperch.client.PersonalModel
import wordperch.client.explainPersonal
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.LocalShortPhone
import wordperch.ui.screens.reader.operationUuid
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.study.AskBook
import wordperch.ui.screens.study.StudyBand
import wordperch.ui.screens.study.StudyMotion
import wordperch.ui.screens.study.temporaryStudyOutage

private fun AppModel.managePlanUsage() {
    runCatching { platform.openUrl("https://chatgpt.com/settings/usage") }
        .onFailure { notice = "Open ChatGPT settings to review usage." }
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
        WpText(if (live) "Using ChatGPT plan" else "Notes practice", 21f, c.text1, weight = FontWeight.SemiBold)
        WpText(when {
            request.state is Load.Failed -> "Couldn’t check this connection."
            request.state !is Load.Ready -> "Checking your connection…"
            link?.closed == true -> "This one-time request has ended. You can close the preview or return to your notes."
            !ready -> "This connection isn’t available. End this session and open a new preview."
            live -> "Choose Explain in the sample note, then ChatGPT. Review the model and passage before using your plan."
            else -> "Choose Explain in the sample note, then Practice models. The answer is simulated."
        }, 16f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.35f)
        if (!model.fromExplanation && (ready || link?.closed == true))
            WpButton(if (ready) "Open sample note" else "Back to Notes", { model.tab("notebook") },
                Modifier.fillMaxWidth(), icon = WpIcons.notebookPen)
        if (request.state is Load.Failed) WpButton("Check again", request.retry, kind = ButtonKind.SECONDARY)
        if (live) WpButton("Manage usage", { model.managePlanUsage() }, kind = ButtonKind.SECONDARY, compact = true)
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
    val point = answer?.blocks?.withIndex()?.firstOrNull { it.value.ai && it.value.kind in setOf("Meaning", "Detail") }
    val pending = id != null && answer == null && !failed
    val manage = { settings(plan.takeIf { answer != null }) }
    val focus = remember { FocusRequester() }
    val dismiss by rememberUpdatedState { close(operation != null) }
    DisposableEffect(model) {
        val back = { dismiss() }
        model.closeModelChoices = back
        onDispose { if (model.closeModelChoices === back) model.closeModelChoices = null }
    }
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
    val heading = when {
        restored != null && failed -> "Explanation unavailable"
        restored != null && pending -> "Checking your explanation…"
        outcome == "limit" && live -> "Plan limit reached"
        outcome == "declined" -> "Request declined"
        outcome == "changed" -> "Connection changed"
        failed -> "Request ended"
        pending -> "Waiting for approval"
        point?.value?.kind == "Detail" -> "A detail to notice"
        point != null -> "Your explanation"
        answer != null -> "Original passage"
        picking -> "Choose a model"
        else -> "Explain this highlight?"
    }
    val detail = when {
        checkAgain -> "Your library is temporarily unavailable. You can reopen this answer without asking a model."
        restored != null && failed -> "This answer expired or couldn’t be verified. No new request was sent to a model."
        restored != null && pending -> "Checking access to your previous answer."
        outcome == "declined" -> "Nothing was sent to the model."
        outcome == "limit" && live -> "Check your ChatGPT usage before trying again. No other account was used."
        outcome == "changed" -> "The account or model changed. Check your connection before trying again."
        failed && live -> "No verified explanation came back. A sent request may have used plan allowance. WordPerch won’t retry."
        failed -> "The request was declined, expired or couldn’t be verified. No other model was used."
        pending && personal != null -> "${personal.title} · Account ${personal.slot + 1}. Review this passage in WordPerch Personal. Stopping after approval may still use your plan."
        pending && live -> "Approve once in WordPerch Personal. After dispatch, stopping may still use your ChatGPT plan or credits."
        pending -> "Check this passage in WordPerch Personal. Choose Allow once or Cancel."
        answer != null && point == null -> "The passage didn’t support the returned explanation."
        answer != null && target == HighlightTarget.PERSONAL -> "Supporting passage  ·  Chapter ${source.chapter}"
        answer != null && notes -> requireNotNull(selected).label + if (live) "  ·  Using ChatGPT plan" else "  ·  Simulated answer"
        live -> "Only this fictional passage goes to OpenAI after approval. This uses your ChatGPT plan or credits. Your note stays private."
        notes -> "Try an explanation with a simulated model. Your note stays private. No account or credits needed."
        answer != null -> "Practice reader · No charge"
        else -> "Only this passage goes to the practice reader on your computer. Your note stays private. No account or credits needed."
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
                WpText("ChatGPT plan  ·  ${selected?.label ?: personal?.title.orEmpty()}", 15f, c.text2,
                    Modifier.weight(1f), weight = FontWeight.Medium)
            } else WpText(if (live) "Using ChatGPT plan" else "My computer", 15f, c.text2, Modifier.weight(1f), weight = FontWeight.Medium)
            WpButton(if (pending) "Stop" else if (id == null) "Cancel" else "Done", { dismiss() },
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
        if (id == null && live && short) WpText("Using ChatGPT plan", 15f, c.text2)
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
            if (id == null && !picking) WpButton("Send for approval", {
                if (operation == null) { operation = operationUuid(); resetScroll() }
            }, if (short && notes) Modifier else Modifier.fillMaxWidth(), icon = WpIcons.arrowRight)
            if (id != null) {
                if (checkAgain && restored != null) WpButton("Restore explanation", {
                    checkAgain = false
                    failed = false
                    restoreAttempt++
                }, compact = true)
                WpButton("Ch. ${source.chapter}", {
                    read(source, plan.takeIf { answer != null })
                }, Modifier.semantics { contentDescription = "Read passage in chapter ${source.chapter}" },
                    kind = ButtonKind.SECONDARY, icon = WpIcons.bookOpen, compact = true)
                if (point != null && point.value.canSave("explain"))
                    SaveParagraphButton(model, book.id, StudySave(id, point.index, "note"), "Save to Notes", refresh)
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
    if (live) WpButton("Manage usage", { model.managePlanUsage() },
        kind = if (limited) ButtonKind.PRIMARY else ButtonKind.SECONDARY, compact = true)
    WpButton(if (live) "Manage connection" else "Practice settings", manage, kind = ButtonKind.SECONDARY, compact = true)
}
