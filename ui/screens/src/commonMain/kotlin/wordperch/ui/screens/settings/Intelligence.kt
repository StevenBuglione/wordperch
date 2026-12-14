package wordperch.ui.screens.settings

import wordperch.study.providers.supports
import wordperch.study.providers.supportsDefault
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.client.PersonalModel
import wordperch.study.*
import wordperch.study.providers.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.Session
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.study.StudyMotion
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_done
import wordperch.ui.screens.resources.options_automatic
import wordperch.ui.screens.resources.options_change_failed
import wordperch.ui.screens.resources.options_chatgpt_account
import wordperch.ui.screens.resources.options_choose_model
import wordperch.ui.screens.resources.options_compare
import wordperch.ui.screens.resources.options_compare_intro
import wordperch.ui.screens.resources.options_compare_intro_paid
import wordperch.ui.screens.resources.options_compare_title
import wordperch.ui.screens.resources.options_compare_with
import wordperch.ui.screens.resources.options_compare_with_service
import wordperch.ui.screens.resources.options_connect_account
import wordperch.ui.screens.resources.options_connect_account_tv
import wordperch.ui.screens.resources.options_default_note
import wordperch.ui.screens.resources.options_explain_chatgpt
import wordperch.ui.screens.resources.options_help_account_key
import wordperch.ui.screens.resources.options_help_account_key_any
import wordperch.ui.screens.resources.options_help_default
import wordperch.ui.screens.resources.options_help_no_account
import wordperch.ui.screens.resources.options_help_offline
import wordperch.ui.screens.resources.options_help_restricted
import wordperch.ui.screens.resources.options_model_unavailable
import wordperch.ui.screens.resources.options_model_unavailable_note
import wordperch.ui.screens.resources.options_models_privacy
import wordperch.ui.screens.resources.options_my_computer
import wordperch.ui.screens.resources.options_open_models_privacy
import wordperch.ui.screens.resources.options_practice_models
import wordperch.ui.screens.resources.options_scope_default
import wordperch.ui.screens.resources.options_scope_once
import wordperch.ui.screens.resources.options_scope_task
import wordperch.ui.screens.resources.options_set_up_chatgpt
import wordperch.ui.screens.resources.options_sources_only
import wordperch.ui.screens.resources.options_task_ask
import wordperch.ui.screens.resources.options_task_chapter_summary
import wordperch.ui.screens.resources.options_task_conversation
import wordperch.ui.screens.resources.options_task_explain
import wordperch.ui.screens.resources.options_task_quiz
import wordperch.ui.screens.resources.options_task_reading
import wordperch.ui.screens.resources.options_task_recap
import wordperch.ui.screens.resources.options_task_study_prompt
import wordperch.ui.screens.resources.options_task_word
import wordperch.ui.screens.resources.options_task_xray
import wordperch.ui.screens.resources.options_unavailable

internal fun taskName(id: String) = tr(when (id) {
    "ask" -> Res.string.options_task_ask
    "explain" -> Res.string.options_task_explain
    "recap" -> Res.string.options_task_recap
    "quiz" -> Res.string.options_task_quiz
    "xray" -> Res.string.options_task_xray
    "word" -> Res.string.options_task_word
    "chapter_summary" -> Res.string.options_task_chapter_summary
    "study_prompt" -> Res.string.options_task_study_prompt
    "conversation" -> Res.string.options_task_conversation
    else -> Res.string.options_task_reading
})

internal fun IntelligenceState.nameOf(id: String) = when (id) {
    "source" -> tr(Res.string.options_sources_only)
    "auto" -> tr(Res.string.options_automatic)
    else -> models.firstOrNull { it.id == id }?.label ?: tr(Res.string.options_unavailable)
}

/** Inline so switching models works inside both the notebook sheet and the reader's Ask panel. */
@Composable
internal fun ModelPicker(
    model: AppModel, task: String, choice: String?, onChoice: (String) -> Unit,
    original: PreparedStudy? = null, passages: Int = 0,
    highlightBook: String? = null, highlightQuote: String? = null,
    onSettings: (() -> Unit)? = null, onHighlight: ((List<TrialChoice>) -> Unit)? = null,
    onPersonal: ((PersonalModel) -> Unit)? = null,
    onCompare: ((ModelOption) -> Unit)? = null,
) {
    val client = model.client ?: return
    val display = model.session is Session.Display
    val readerId = (model.session as? Session.Reader)?.profile?.id
    val load = key(client, model.session, highlightBook) {
        rememberLoad { client.intelligence(display, highlightBook, readerId) }
    }
    val state = (load.state as? Load.Ready)?.value ?: return
    val eligible = state.models.filter { it.supports(task) }
        .sortedBy { state.settings.rank(it.id) }
    val answered = original?.answerModel()
    val resolved = answered?.id ?: state.resolvedId(task, choice)
    val alternatives = if (!state.bookPrivate && original?.comparisonAllowed == true && answered != null && onCompare != null)
        eligible.filter { it.id != answered.id }
        else emptyList()
    var comparing by remember(model.session, task) { mutableStateOf(false) }
    val tv = wp.isTv
    val settings = onSettings?.takeIf { !tv && !display && !state.bookPrivate && highlightBook != null }
    // Skip a one-item picker, but keep controls for a saved override or another available choice.
    val shortcut = settings?.takeIf { resolved == "source" && eligible.isEmpty() &&
        task !in state.settings.tasks && state.highlightChoices.isEmpty() }
    val c = wp.colors
    val button = remember { FocusRequester() }
    var expanded by remember(model.session, task) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    var preference by remember(model.session, task) { mutableIntStateOf(0) }
    fun dismiss() {
        expanded = false
        button.requestFocus()
    }
    // Open choices are one Back step above whatever holds the picker.
    wordperch.ui.kit.BackLayer(active = expanded) { dismiss() }
    val label = when {
        answered != null -> answered.label
        resolved == "source" -> stringResource(Res.string.options_sources_only)
        eligible.none { it.id == resolved } -> stringResource(Res.string.options_model_unavailable)
        else -> state.nameOf(resolved)
    }
    // An asynchronous capability check can be the last frame on a still screen.
    val surface = if (wp.reduceMotion) Modifier.presentOnChange(label, expanded, comparing) else Modifier
    val openSettings = stringResource(Res.string.options_open_models_privacy)
    FlowRow(surface, horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (shortcut != null && !expanded) WpButton(label, shortcut,
            Modifier.focusRequester(button).semantics { onClick(label = openSettings, action = null) },
            icon = WpIcons.settings, kind = ButtonKind.SECONDARY, compact = true)
        else WpButton(if (expanded && comparing) stringResource(Res.string.common_cancel)
            else if (expanded) stringResource(Res.string.common_done) else label, {
            if (expanded) dismiss() else {
                comparing = false
                problem = null
                preference = 0
                expanded = true
            }
        }, Modifier.focusRequester(button), icon = if (expanded) WpIcons.x else WpIcons.sparkles,
            kind = ButtonKind.DIMMED, compact = true)
        val options = state.highlightChoices
        val target = HighlightTarget.from(options.firstOrNull()?.id)
        if (!expanded && settings != null && onPersonal != null && readerId != null &&
            state.personalPassages && task == "explain" && options.isEmpty() && (highlightQuote?.length ?: 0) in 12..450) {
            val desktop = remember(model.server, readerId, model.platform) {
                model.server?.let { model.platform.accounts(it, readerId) }
            }
            val host = desktop?.passages
            if (desktop != null && host != null) {
                val plans = rememberLoad(desktop, readerId) {
                    Provider.CHATGPT.accountSlots.mapNotNull { slot ->
                        val status = desktop.localStatus(Provider.CHATGPT, slot)
                        status.preferredModel?.takeIf { status.state == AccountState.PLAN }?.let {
                            PersonalModel(readerId, slot, it, host)
                        }
                    }
                }
                val available = (plans.state as? Load.Ready)?.value
                if (available != null) {
                    if (available.isEmpty()) WpButton(stringResource(Res.string.options_set_up_chatgpt), settings,
                        kind = ButtonKind.SECONDARY, compact = true)
                    for (plan in available) WpButton(
                        if (available.size == 1) stringResource(Res.string.options_explain_chatgpt)
                            else stringResource(Res.string.options_chatgpt_account, plan.slot + 1),
                        { onPersonal(plan) }, icon = ProviderIcons.openai, compact = true)
                }
            }
        }
        if (!expanded && !display && !state.bookPrivate && highlightBook != null && onHighlight != null &&
            target != null && options.size in 1..32 && options.all(target::accepts) &&
            options.distinctBy { it.id }.size == options.size && options.distinctBy { it.label }.size == options.size) {
            val user = (model.session as? Session.Reader)?.profile?.id
            val desktop = remember(model.server, user, model.platform) {
                model.server?.let { server -> user?.let { model.platform.accounts(server, it) } }
            }
            val live = target == HighlightTarget.CHATGPT
            when {
                target == HighlightTarget.PRACTICE && options.size == 1 ->
                    WpButton(stringResource(Res.string.options_my_computer), { onHighlight(options) }, kind = ButtonKind.SECONDARY, compact = true)
                target != HighlightTarget.PRACTICE && desktop?.sampleOnly == true &&
                    highlightQuote == HighlightTarget.sampleQuote -> {
                    val expected = if (live) AccountSample.NOTES_PLAN else AccountSample.NOTES_PRACTICE
                    val status = rememberLoad(desktop, expected, user) {
                        desktop.perform(Provider.CHATGPT, AccountAction.STATUS)
                    }
                    val local = (status.state as? Load.Ready)?.value
                    if (local?.state == AccountState.PLAN && local.sample == expected && !local.ended)
                        WpButton(if (live) "ChatGPT" else stringResource(Res.string.options_practice_models), { onHighlight(options) },
                            kind = ButtonKind.SECONDARY, compact = true, icon = if (live) ProviderIcons.openai else WpIcons.bookOpen)
                }
            }
        }
        if (!expanded && alternatives.isNotEmpty()) WpButton(stringResource(Res.string.options_compare), {
            comparing = true
            expanded = true
        }, kind = ButtonKind.SECONDARY, compact = true)
    }
    if (!expanded) return
    if (comparing) {
        val first = remember { FocusRequester() }
        WpText(stringResource(Res.string.options_compare_title), if (tv) 30f else 19f, c.text1,
            Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
        // Each choice names the account it runs on; one the reader pays for asks with its cost before sending (#67).
        val paid = alternatives.any { !it.id.startsWith("local:") }
        WpText(pluralStringResource(if (paid) Res.plurals.options_compare_intro_paid else Res.plurals.options_compare_intro, passages, passages),
            if (tv) 23f else 15f, c.text2)
        alternatives.forEachIndexed { index, item ->
            val name = if (item.id.startsWith("local:")) stringResource(Res.string.options_compare_with, item.label)
                else stringResource(Res.string.options_compare_with_service, item.label, item.service)
            WpButton(name, {
                dismiss()
                onCompare?.invoke(item)
            }, Modifier.fillMaxWidth().then(if (index == 0) Modifier.focusRequester(first) else Modifier),
                kind = ButtonKind.SECONDARY, compact = true)
        }
        LaunchedEffect(Unit) { if (alternatives.isNotEmpty()) first.requestFocus() }
        return
    }
    StudyMotion(model, state.revision) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 16.dp else 10.dp)) {
            WpText(stringResource(Res.string.options_choose_model), if (tv) 30f else 19f, c.text1,
                Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            if (!tv && readerId != null && state.bookPrivate && highlightBook != null) {
                BookPrivacyControl(client, readerId, highlightBook, BookPrivacy(state.bookRevision, true)) {
                    if (!it.private) load.retry()
                }
            }
            val account = state.models.firstOrNull { it.id.startsWith("account:") && it.status == "ready" }
            val help = when {
                state.localState == "unconfigured" && account != null ->
                    if (account.service.isBlank()) stringResource(Res.string.options_help_account_key_any)
                    else stringResource(Res.string.options_help_account_key, account.service)
                state.localState == "restricted" -> stringResource(Res.string.options_help_restricted)
                state.localState == "unconfigured" -> null
                state.localState == "offline" -> stringResource(Res.string.options_help_offline)
                else -> stringResource(Res.string.options_help_default)
            }
            if (help != null) WpText(help, if (tv) 23f else 15f, c.text2)
            else ConnectAccountNote(model, stringResource(Res.string.options_help_no_account))
            if (resolved != "source" && eligible.none { it.id == resolved }) {
                WpText(stringResource(Res.string.options_model_unavailable_note),
                    if (tv) 23f else 15f, c.text2)
            }
            if (!display && (eligible.isNotEmpty() || task in state.settings.tasks)) {
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf(stringResource(Res.string.options_scope_once), stringResource(Res.string.options_scope_task, taskName(task)),
                        stringResource(Res.string.options_scope_default)).forEachIndexed { i, name ->
                        WpChip(name, i == preference, { if (!saving) preference = i })
                    }
                }
            }
            fun use(id: String) {
                if (saving) return
                if (preference == 0 || display) {
                    dismiss()
                    if (task == "ask" || id != resolved) onChoice(id)
                    return
                }
                val prefs = state.settings
                val target = preference
                val update = prefs.selectModel(if (target == 1) task else null, id)
                saving = true
                scope.launch {
                    try {
                        client.changeIntelligence(IntelligenceChange(state.revision, update), readerId)
                        load.refresh()
                        if (expanded) {
                            dismiss()
                            if (id != resolved && (target != 2 || task !in prefs.tasks)) onChoice(id)
                        }
                    } catch (e: CancellationException) { throw e }
                    catch (_: Throwable) { problem = tr(Res.string.options_change_failed); load.refresh() }
                    finally { saving = false }
                }
            }
            if (!display && preference != 2) ModelGuide(state, task, !saving, ::use)
            if (preference == 2 && task in state.settings.tasks) {
                WpText(stringResource(Res.string.options_default_note, taskName(task)),
                    if (tv) 23f else 15f, c.text2)
            }
            for (item in eligible) {
                if (preference == 2 && !item.supportsDefault()) continue
                val selected = item.id == resolved
                WpButton(item.label, { use(item.id) },
                    Modifier.fillMaxWidth().semantics { this.selected = selected },
                    kind = if (selected) ButtonKind.PRIMARY else ButtonKind.SECONDARY,
                    icon = if (selected) WpIcons.check else null, enabled = !saving)
            }
            WpButton(stringResource(Res.string.options_sources_only), { use("source") }, Modifier.fillMaxWidth().semantics { selected = resolved == "source" },
                kind = if (resolved == "source") ButtonKind.PRIMARY else ButtonKind.SECONDARY,
                icon = if (resolved == "source") WpIcons.check else WpIcons.bookOpen, enabled = !saving)
            if (settings != null) WpButton(stringResource(Res.string.options_models_privacy), settings, Modifier.fillMaxWidth(),
                kind = ButtonKind.SECONDARY, icon = WpIcons.settings, enabled = !saving)
            problem?.let { WpText(it, if (tv) 22f else 14f, c.error, Modifier.semantics { liveRegion = LiveRegionMode.Polite }) }
        }
    }
}


/**
 * "No AI account is connected", with a direct way to connect one (#207), so a feature never just goes missing.
 * A TV says where to do it instead, since accounts are added on a phone or the web.
 */
@androidx.compose.runtime.Composable
internal fun ConnectAccountNote(model: AppModel, words: String, modifier: Modifier = Modifier) {
    val c = wp.colors
    val tv = wp.isTv
    Column(modifier.fillMaxWidth().semantics(mergeDescendants = true) {}, verticalArrangement = Arrangement.spacedBy(if (tv) 12.dp else 8.dp)) {
        WpText(if (tv) stringResource(Res.string.options_connect_account_tv, words) else words,
            if (tv) 23f else 15f, c.text2, lineHeight = 1.45f)
        if (!tv) WpButton(stringResource(Res.string.options_connect_account), { model.connectAiAccount() }, kind = ButtonKind.SECONDARY, compact = true,
            icon = WpIcons.sparkles)
    }
}
