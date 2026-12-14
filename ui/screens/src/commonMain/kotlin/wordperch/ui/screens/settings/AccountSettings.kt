package wordperch.ui.screens.settings

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.expandVertically
import androidx.compose.animation.shrinkVertically
import androidx.compose.foundation.background
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.launch
import wordperch.study.providers.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Session
import wordperch.ui.screens.presentOnChange
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_cancel
import wordperch.ui.screens.resources.common_off
import wordperch.ui.screens.resources.options_account_check_connection
import wordperch.ui.screens.resources.options_account_connected_count
import wordperch.ui.screens.resources.options_account_finish_sign_out
import wordperch.ui.screens.resources.options_account_identity_only
import wordperch.ui.screens.resources.options_account_key_saved
import wordperch.ui.screens.resources.options_account_number
import wordperch.ui.screens.resources.options_account_number_switch
import wordperch.ui.screens.resources.options_account_own_sign_in
import wordperch.ui.screens.resources.options_account_plan_connected
import wordperch.ui.screens.resources.options_account_preferred
import wordperch.ui.screens.resources.options_account_review_access
import wordperch.ui.screens.resources.options_account_review_keys
import wordperch.ui.screens.resources.options_account_session_expired
import wordperch.ui.screens.resources.options_account_sign_in
import wordperch.ui.screens.resources.options_capability_both
import wordperch.ui.screens.resources.options_capability_explain
import wordperch.ui.screens.resources.options_capability_input
import wordperch.ui.screens.resources.options_capability_live
import wordperch.ui.screens.resources.options_capability_output
import wordperch.ui.screens.resources.options_capability_recorded
import wordperch.ui.screens.resources.options_capability_requirement
import wordperch.ui.screens.resources.options_capability_unsupported
import wordperch.ui.screens.resources.options_check_again
import wordperch.ui.screens.resources.options_checking
import wordperch.ui.screens.resources.options_collapsed
import wordperch.ui.screens.resources.options_connect_eligible
import wordperch.ui.screens.resources.options_connect_openrouter
import wordperch.ui.screens.resources.options_continue_chatgpt
import wordperch.ui.screens.resources.options_dismiss_chatgpt_note
import wordperch.ui.screens.resources.options_dismiss_openrouter_note
import wordperch.ui.screens.resources.options_dismiss_warning
import wordperch.ui.screens.resources.options_end_practice
import wordperch.ui.screens.resources.options_expanded
import wordperch.ui.screens.resources.options_how_to_disconnect
import wordperch.ui.screens.resources.options_manage_keys
import wordperch.ui.screens.resources.options_manage_usage
import wordperch.ui.screens.resources.options_modality_images
import wordperch.ui.screens.resources.options_modality_text
import wordperch.ui.screens.resources.options_modality_voice
import wordperch.ui.screens.resources.options_model_capabilities
import wordperch.ui.screens.resources.options_open_claude
import wordperch.ui.screens.resources.options_practice_complete
import wordperch.ui.screens.resources.options_practice_explanation_title
import wordperch.ui.screens.resources.options_preparing_sample
import wordperch.ui.screens.resources.options_provider_manage_elsewhere
import wordperch.ui.screens.resources.options_reading_access
import wordperch.ui.screens.resources.options_reading_access_ask
import wordperch.ui.screens.resources.options_reading_access_local
import wordperch.ui.screens.resources.options_reading_access_passages
import wordperch.ui.screens.resources.options_remove_from_device
import wordperch.ui.screens.resources.options_removing_leaves_key
import wordperch.ui.screens.resources.options_review_connection
import wordperch.ui.screens.resources.options_sample_cancelled
import wordperch.ui.screens.resources.options_sample_close
import wordperch.ui.screens.resources.options_sample_connect_failed
import wordperch.ui.screens.resources.options_sample_eligible
import wordperch.ui.screens.resources.options_sample_live
import wordperch.ui.screens.resources.options_sample_models_failed
import wordperch.ui.screens.resources.options_sample_notes_plan
import wordperch.ui.screens.resources.options_sample_notes_practice
import wordperch.ui.screens.resources.options_sample_practice
import wordperch.ui.screens.resources.options_sample_revoked
import wordperch.ui.screens.resources.options_session_ended
import wordperch.ui.screens.resources.options_sign_out_revoke
import wordperch.ui.screens.resources.options_start_practice
import wordperch.ui.screens.resources.options_status_busy
import wordperch.ui.screens.resources.options_status_cancel_failed
import wordperch.ui.screens.resources.options_status_cancelled
import wordperch.ui.screens.resources.options_status_cancelling
import wordperch.ui.screens.resources.options_status_chatgpt_expired
import wordperch.ui.screens.resources.options_status_chatgpt_intro
import wordperch.ui.screens.resources.options_status_check_keys
import wordperch.ui.screens.resources.options_status_checking_device
import wordperch.ui.screens.resources.options_status_desktop_closed
import wordperch.ui.screens.resources.options_status_ending_practice
import wordperch.ui.screens.resources.options_status_failed
import wordperch.ui.screens.resources.options_status_finish_browser
import wordperch.ui.screens.resources.options_status_identity
import wordperch.ui.screens.resources.options_status_interrupted
import wordperch.ui.screens.resources.options_status_key
import wordperch.ui.screens.resources.options_status_key_expired
import wordperch.ui.screens.resources.options_status_local_only
import wordperch.ui.screens.resources.options_status_no_connection
import wordperch.ui.screens.resources.options_status_openrouter_intro
import wordperch.ui.screens.resources.options_status_plan
import wordperch.ui.screens.resources.options_status_plan_passages
import wordperch.ui.screens.resources.options_status_removing_key
import wordperch.ui.screens.resources.options_status_revoked
import wordperch.ui.screens.resources.options_status_revoking
import wordperch.ui.screens.resources.options_status_session_ended_models
import wordperch.ui.screens.resources.options_status_storage
import wordperch.ui.screens.resources.options_try_explain
import wordperch.ui.screens.resources.options_unavailable

private val Provider.icon get() = when (this) {
    Provider.CHATGPT -> ProviderIcons.openai
    Provider.CLAUDE -> ProviderIcons.claude
    Provider.OPENROUTER -> ProviderIcons.openrouter
    Provider.ANTIGRAVITY -> ProviderIcons.antigravity
}

@Composable
internal fun Brand(provider: Provider) {
    Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(wp.colors.control), Alignment.Center) {
        WpIconView(provider.icon, 24f, if (provider == Provider.CLAUDE) Color(0xFFD97757) else wp.colors.text1)
    }
}

/** A status read is local to this device and never refreshes a token. Keep
 * secondary accounts visible without disclosing an email or workspace name. */
internal data class AccountSummary(
    val label: String, val slot: Int = 0, val connected: Boolean = false, val needsReview: Boolean = false,
    val preferredModel: String? = null,
) {
    override fun toString() = "AccountSummary(slot=$slot, connected=$connected, needsReview=$needsReview)" // i18n-ignore: debugging text that never names an account
}

internal fun accountSummary(states: List<AccountState>): AccountSummary {
    val active = states.withIndex().filter { it.value in setOf(AccountState.PLAN, AccountState.IDENTITY, AccountState.KEY) }
    val expired = states.indexOf(AccountState.EXPIRED)
    val unknown = states.indexOf(AccountState.UNKNOWN)
    return when {
        expired >= 0 -> AccountSummary(tr(Res.string.options_account_session_expired), expired)
        unknown >= 0 -> AccountSummary(tr(Res.string.options_account_check_connection), unknown)
        active.size > 1 -> AccountSummary(tr(Res.string.options_account_connected_count, active.size), active.first().index, true)
        active.isEmpty() -> AccountSummary(tr(Res.string.options_account_sign_in))
        else -> {
            val (slot, state) = active.single()
            AccountSummary(tr(when (state) {
                AccountState.IDENTITY -> Res.string.options_account_identity_only
                AccountState.KEY -> Res.string.options_account_key_saved
                else -> Res.string.options_account_plan_connected
            }), slot, true)
        }
    }
}

internal suspend fun PersonalAccounts.localStatus(provider: Provider, slot: Int) = try {
    perform(provider, AccountAction.STATUS, slot)
} catch (e: CancellationException) {
    throw e
} catch (_: Exception) {
    AccountResult(AccountState.UNKNOWN)
}

internal fun accountOverview(slots: List<AccountResult>): AccountSummary {
    for ((slot, reply) in slots.withIndex()) {
        val label = when (reply.notice) {
            Notice.CHECK_CHATGPT -> if (reply.state == AccountState.EXPIRED) Res.string.options_account_finish_sign_out
                else Res.string.options_account_review_access
            Notice.CHECK_KEYS, Notice.LOCAL_ONLY -> Res.string.options_account_review_keys
            else -> continue
        }
        return AccountSummary(tr(label), slot, needsReview = true)
    }
    val summary = accountSummary(slots.map { it.state })
    // Never imply one account's choice applies to another or to a reading task.
    val active = slots.singleOrNull { it.connected }
    return if (summary.connected && active?.state == AccountState.PLAN)
        summary.copy(preferredModel = active.preferredModel) else summary
}

internal val Provider.accountSlots get() = if (this == Provider.CHATGPT) 0..2 else 0..0

internal suspend fun PersonalAccounts.overview(provider: Provider): AccountSummary =
    accountOverview(provider.accountSlots.map { localStatus(provider, it) })

@Composable
internal fun AccountRow(index: Int, provider: Provider, title: String, subtitle: String, state: AccountSummary, open: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    if (index > 0) Box(Modifier.fillMaxWidth().padding(start = 68.dp).height(1.dp).background(c.hairline))
    Row(Modifier.fillMaxWidth().wpTap(i, open)
        .background(if (i.focused || i.hovered) c.control else Color.Transparent)
        .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Brand(provider)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(title, 16f, c.text1, weight = FontWeight.SemiBold)
            WpText(subtitle, 14f,
                if (state.needsReview) c.text1 else c.text2, lineHeight = 1.28f)
            state.preferredModel?.let { preferred ->
                WpText(stringResource(Res.string.options_account_preferred, state.slot + 1, preferred), 14f, c.text2, lineHeight = 1.28f)
            }
        }
        // At large type the label already conveys the state. Keep the account number with its name.
        if (LocalDensity.current.fontScale <= 1.2f) {
            if (state.needsReview) WpIconView(WpIcons.circleAlert, 20f, c.text1)
            if (state.connected) WpIconView(WpIcons.circleCheck, 20f, c.position)
        }
        WpIconView(WpIcons.chevronRight, 16f, c.text3)
    }
}

@Composable
internal fun ProviderDetail(model: AppModel, provider: Provider, accounts: PersonalAccounts?, initialSlot: Int, welcome: () -> Unit) {
    if (model.session !is Session.Reader || model.isTv) return
    val c = wp.colors
    val manager = accounts?.takeIf { provider in it.supported }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill2).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        if (provider != Provider.CHATGPT || manager == null) Row(
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)
        ) {
            Brand(provider)
            WpText(provider.summary, 17f, c.text1, weight = FontWeight.SemiBold)
        }
        if (manager != null) AccountControls(model, provider, manager, welcome, initialSlot)
        else WpText(when {
            provider.removal == Removal.NOT_CONNECTED -> provider.details
            else -> stringResource(Res.string.options_provider_manage_elsewhere)
        }, 15f, c.text2, lineHeight = 1.4f)
        if (provider == Provider.CLAUDE && manager == null) {
            WpButton(stringResource(Res.string.options_open_claude), { model.platform.openUrl("https://claude.ai/new") },
                Modifier.fillMaxWidth(), icon = provider.icon)
        }
    }

    if (provider.maximum != Modalities()) {
        val passageReview = provider == Provider.CHATGPT && manager?.passages != null
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill2).padding(horizontal = 16.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Row(Modifier.padding(top = 16.dp), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(9.dp)) {
                WpIconView(WpIcons.lock, 17f, c.text2)
                WpText(stringResource(Res.string.options_reading_access), 16f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                WpText(stringResource(if (passageReview) Res.string.options_reading_access_ask else Res.string.common_off), 15f, c.text2)
            }
            WpText(stringResource(if (passageReview) Res.string.options_reading_access_passages
                else Res.string.options_reading_access_local),
                14f, c.text2, lineHeight = 1.4f)
            Disclosure(stringResource(Res.string.options_model_capabilities)) {
                for (kind in Modality.entries) {
                    val from = kind in provider.maximum.input
                    val to = kind in provider.maximum.output
                    val direction = stringResource(when {
                        passageReview -> if (kind == Modality.TEXT) Res.string.options_capability_explain else Res.string.options_unavailable
                        kind == Modality.VOICE && provider.maximum.liveVoice -> Res.string.options_capability_live
                        kind == Modality.VOICE && from && to -> Res.string.options_capability_recorded
                        from && to -> Res.string.options_capability_both
                        from -> Res.string.options_capability_input
                        to -> Res.string.options_capability_output
                        else -> Res.string.options_capability_unsupported
                    })
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        WpText(stringResource(when (kind) {
                            Modality.TEXT -> Res.string.options_modality_text
                            Modality.IMAGE -> Res.string.options_modality_images
                            Modality.VOICE -> Res.string.options_modality_voice
                        }), 15f, c.text1, Modifier.weight(1f))
                        WpText(direction, 14f, c.text2, Modifier.weight(1.4f))
                    }
                }
                WpText(if (passageReview) stringResource(Res.string.options_capability_requirement)
                    else provider.details, 14f, c.text3, lineHeight = 1.38f)
            }
        }
    }
}

@Composable
private fun Disclosure(label: String, brand: Provider? = null, enabled: Boolean = true,
                       content: @Composable ColumnScope.(() -> Unit) -> Unit) {
    var expanded by remember(enabled) { mutableStateOf(false) }
    val i = rememberInteraction()
    val c = wp.colors
    val state = stringResource(if (expanded) Res.string.options_expanded else Res.string.options_collapsed)
    Row(Modifier.fillMaxWidth().wpTap(i, if (enabled) ({ expanded = !expanded }) else null)
        .semantics(mergeDescendants = true) { if (enabled) stateDescription = state }
        .clip(RoundedCornerShape(10.dp)).background(if (i.focused || i.hovered) c.control else Color.Transparent)
        .heightIn(min = 48.dp).padding(horizontal = if (brand == null) 8.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        if (brand == null) WpText(label, 15f, c.text1, Modifier.weight(1f), weight = FontWeight.Medium)
        else {
            Brand(brand)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText(brand.summary, 17f, c.text1, weight = FontWeight.SemiBold)
                WpText(label, 14f, c.text2, lineHeight = 1.32f)
            }
        }
        if (enabled) WpIconView(if (expanded) WpIcons.chevronDown else WpIcons.chevronRight, 16f, c.text3)
    }
    AnimatedVisibility(expanded,
        enter = if (wp.reduceMotion) EnterTransition.None else expandVertically(expandFrom = Alignment.Top),
        exit = if (wp.reduceMotion) ExitTransition.None else shrinkVertically(shrinkTowards = Alignment.Top)) {
        Column(Modifier.padding(bottom = 16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            content { expanded = false }
        }
    }
}

@Composable
private fun Workspaces(accounts: PersonalAccounts, current: Int, state: AccountResult?, choose: (Int) -> Unit) {
    val c = wp.colors
    val title = stringResource(if (state == null) Res.string.options_account_number else Res.string.options_account_number_switch, current + 1)
    Disclosure(title, Provider.CHATGPT, enabled = state != null) { close ->
        if (state == null) return@Disclosure
        val states = remember(accounts, current, state) { mutableStateMapOf(current to state) }
        LaunchedEffect(accounts, current, state) {
            for (slot in 0..2) if (slot != current) states[slot] = accounts.localStatus(Provider.CHATGPT, slot)
        }
        for (slot in 0..2) key(slot) {
            val i = rememberInteraction()
            val active = slot == current
            val status = states[slot]
            Row(Modifier.fillMaxWidth().wpTap(i, { close(); choose(slot) }, enabled = status != null)
                .semantics { selected = active }.clip(RoundedCornerShape(12.dp))
                .background(if (i.focused || i.hovered || active) c.control else Color.Transparent)
                .heightIn(min = 48.dp).padding(horizontal = 12.dp, vertical = 8.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                WpIconView(if (active) WpIcons.check else WpIcons.user, 18f, c.text2)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    WpText(stringResource(Res.string.options_account_number, slot + 1), 15f, c.text1, weight = FontWeight.Medium)
                    val info = status?.let { accountOverview(listOf(it)) }
                    WpText(listOfNotNull(info?.label ?: stringResource(Res.string.options_checking), info?.preferredModel).joinToString(" · "),
                        14f, c.text2, lineHeight = 1.32f)
                }
            }
        }
        WpText(stringResource(Res.string.options_account_own_sign_in), 14f, c.text2, lineHeight = 1.35f)
    }
}

@Composable
private fun DisconnectHelp(model: AppModel) {
    WpButton(stringResource(Res.string.options_how_to_disconnect), {
        model.platform.openUrl("https://help.openai.com/en/articles/20001542-using-your-chatgpt-plan-in-other-apps-and-sites")
    }, Modifier.fillMaxWidth())
}

/** Only the disposable launcher offers this sample. The normal bridge has no approval method. */
@Composable
internal fun PersonalSample(model: AppModel, accounts: PersonalAccounts, welcome: () -> Unit,
                            content: @Composable (AccountSample) -> Unit) {
    AccountControls(model, Provider.CHATGPT, accounts, welcome, sample = content)
}

@Composable
internal fun AccountControls(model: AppModel, provider: Provider, accounts: PersonalAccounts, welcome: () -> Unit,
                            initialSlot: Int = 0, sample: (@Composable (AccountSample) -> Unit)? = null,
                            reviewOnly: Boolean = false) {
    val chat = provider == Provider.CHATGPT
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var slot by remember(accounts, provider) { mutableIntStateOf(initialSlot) }
    var result by remember(accounts, slot) { mutableStateOf<AccountResult?>(null) }
    var busy by remember { mutableStateOf<AccountAction?>(null) }
    var cancellation by remember { mutableStateOf<Deferred<Boolean>?>(null) }
    var cancelFailed by remember { mutableStateOf(false) }
    val session = model.session

    suspend fun submit(action: AccountAction, dismissWarning: Boolean = false, choice: String? = null) {
        if (session !== model.session || busy != null) return
        busy = action
        try {
            val reply = when {
                choice != null -> accounts.preferPlanModel(slot, choice)
                dismissWarning -> accounts.acknowledgeRevocationWarning(provider, slot)
                else -> accounts.perform(provider, action, slot)
            }
            if (session === model.session) {
                result = reply
                if (reply.notice == Notice.FIRST_PLAN && reply.state == AccountState.PLAN) welcome()
            }
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { result = AccountResult(AccountState.UNKNOWN, Notice.FAILED) }
        finally { busy = null; cancellation = null; cancelFailed = false }
    }
    DisposableEffect(accounts, slot) {
        val activeSlot = slot
        onDispose {
            if (busy == AccountAction.CONNECT && cancellation == null) model.cancelSignIn(accounts, provider, activeSlot)
        }
    }
    LaunchedEffect(accounts, slot) { submit(AccountAction.STATUS) }
    fun run(action: AccountAction) { scope.launch { submit(action) } }
    val reply = result
    val note = reply?.notice
    val canRemove = reply?.connected == true || reply?.state == AccountState.EXPIRED
    if (sample != null && reply != null && busy == null && reply.sample != AccountSample.NONE &&
        reply.state in setOf(AccountState.PLAN, AccountState.SIGNED_OUT)) {
        val live = reply.sample == AccountSample.PLAN || reply.sample == AccountSample.NOTES_PLAN
        if (reply.state == AccountState.PLAN) {
            sample(reply.sample)
            WpButton(stringResource(if (live) Res.string.options_sign_out_revoke else Res.string.options_end_practice), { run(AccountAction.REVOKE) },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        } else {
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(c.control).padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (live) Brand(Provider.CHATGPT) else WpIconView(WpIcons.bookOpen, 26f, c.position)
                    WpText(stringResource(when {
                        reply.ended -> if (live) Res.string.options_session_ended else Res.string.options_practice_complete
                        live -> Res.string.options_try_explain
                        else -> Res.string.options_practice_explanation_title
                    }), 20f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                }
                WpText(stringResource(when {
                    note == Notice.CHECK_CHATGPT -> Res.string.options_review_connection
                    reply.ended && note == Notice.FAILED -> Res.string.options_sample_models_failed
                    reply.ended && live && note == Notice.REVOKED -> Res.string.options_sample_revoked
                    reply.ended -> Res.string.options_sample_close
                    note == Notice.FAILED -> Res.string.options_sample_connect_failed
                    note == Notice.CANCELLED -> Res.string.options_sample_cancelled
                    reply.sample == AccountSample.NOTES_PLAN -> Res.string.options_sample_notes_plan
                    reply.sample == AccountSample.NOTES_PRACTICE -> Res.string.options_sample_notes_practice
                    live -> Res.string.options_sample_live
                    else -> Res.string.options_sample_practice
                }), 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
                if (note == Notice.CHECK_CHATGPT) DisconnectHelp(model)
                else if (!reply.ended) {
                    if (live) WpText(stringResource(Res.string.options_sample_eligible), 14f, c.text2, lineHeight = 1.35f)
                    WpButton(stringResource(if (live) Res.string.options_continue_chatgpt else Res.string.options_start_practice), { run(AccountAction.CONNECT) },
                        Modifier.fillMaxWidth(), compact = true, icon = if (live) ProviderIcons.openai else WpIcons.bookOpen)
                }
            }
        }
        return
    }
    val modelBusy = busy == AccountAction.LIST_MODELS || busy == AccountAction.PREFER_MODEL || busy == AccountAction.CLEAR_MODEL
    if (chat && !reviewOnly && sample == null) {
        Workspaces(accounts, slot, reply.takeIf { busy == null }) { if (busy == null) slot = it }
    }
    val status = stringResource(when {
        busy != null && reply?.sample in setOf(AccountSample.PRACTICE, AccountSample.NOTES_PRACTICE) ->
            if (busy == AccountAction.REVOKE) Res.string.options_status_ending_practice else Res.string.options_preparing_sample
        busy == AccountAction.CONNECT -> when {
            cancellation != null -> Res.string.options_status_cancelling
            cancelFailed -> Res.string.options_status_cancel_failed
            else -> Res.string.options_status_finish_browser
        }
        busy == AccountAction.REVOKE -> Res.string.options_status_revoking
        busy == AccountAction.REMOVE -> Res.string.options_status_removing_key
        (busy != null && !modelBusy) || reply == null -> Res.string.options_status_checking_device
        reply.state == AccountState.UNKNOWN || note == Notice.UNAVAILABLE -> if (note == Notice.UNAVAILABLE)
            Res.string.options_status_desktop_closed
            else Res.string.options_status_storage
        note == Notice.REVOKED -> Res.string.options_status_revoked
        note == Notice.CHECK_CHATGPT && canRemove -> Res.string.options_status_interrupted
        note == Notice.CHECK_CHATGPT -> Res.string.options_review_connection
        note == Notice.LOCAL_ONLY -> Res.string.options_status_local_only
        note == Notice.CHECK_KEYS -> Res.string.options_status_check_keys
        note == Notice.FAILED -> Res.string.options_status_failed
        note == Notice.BUSY -> Res.string.options_status_busy
        note == Notice.CANCELLED -> Res.string.options_status_cancelled
        note == Notice.MODEL_LIST_FAILED && reply.state == AccountState.SIGNED_OUT ->
            Res.string.options_status_session_ended_models
        reply.state == AccountState.EXPIRED -> if (chat)
            Res.string.options_status_chatgpt_expired
            else Res.string.options_status_key_expired
        reply.state == AccountState.IDENTITY -> Res.string.options_status_identity
        reply.state == AccountState.PLAN && accounts.passages != null ->
            Res.string.options_status_plan_passages
        reply.state == AccountState.PLAN -> Res.string.options_status_plan
        reply.state == AccountState.KEY -> Res.string.options_status_key
        reviewOnly -> Res.string.options_status_no_connection
        chat -> Res.string.options_status_chatgpt_intro
        else -> Res.string.options_status_openrouter_intro
    })
    WpText(status, 15f, c.text1, Modifier.presentOnChange(status, busy).semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
    if (!reviewOnly && chat && sample == null && accounts.supportsPlanModels && reply?.state == AccountState.PLAN &&
        (busy == null || modelBusy)) {
        PlanModelPicker(reply, busy,
            show = { run(AccountAction.LIST_MODELS) },
            clear = { run(AccountAction.CLEAR_MODEL) },
            hide = { result = reply.copy(models = null, notice = Notice.NONE) },
            prefer = { choice -> scope.launch { submit(AccountAction.PREFER_MODEL, choice = choice) } })
    }
    when {
        busy == AccountAction.CONNECT -> WpButton(stringResource(Res.string.common_cancel), {
            if (busy == AccountAction.CONNECT && cancellation == null) {
                val request = model.cancelSignIn(accounts, provider, slot)
                cancellation = request
                scope.launch {
                    if (!request.await() && cancellation === request) {
                        cancellation = null
                        cancelFailed = true
                    }
                }
            }
        }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = cancellation == null)
        busy != null && !modelBusy || reply == null -> WpSkeleton(Modifier.fillMaxWidth().height(46.dp))
        reply.state == AccountState.UNKNOWN || note == Notice.BUSY || note == Notice.UNAVAILABLE ||
            (reviewOnly && !canRemove && note == Notice.FAILED) ->
            WpButton(stringResource(Res.string.options_check_again), { run(AccountAction.STATUS) }, Modifier.fillMaxWidth())
        note == Notice.CHECK_CHATGPT && !canRemove -> {
            DisconnectHelp(model)
            WpText(stringResource(Res.string.options_dismiss_chatgpt_note), 13f, c.text3, lineHeight = 1.38f)
            WpButton(stringResource(Res.string.options_dismiss_warning), { scope.launch { submit(AccountAction.STATUS, dismissWarning = true) } },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
        !canRemove && (note == Notice.CHECK_KEYS || note == Notice.LOCAL_ONLY) -> {
            WpButton(stringResource(Res.string.options_manage_keys), { model.platform.openUrl("https://openrouter.ai/settings/keys") }, Modifier.fillMaxWidth())
            WpText(stringResource(Res.string.options_dismiss_openrouter_note), 13f, c.text3, lineHeight = 1.38f)
            WpButton(stringResource(Res.string.options_dismiss_warning), { scope.launch { submit(AccountAction.STATUS, dismissWarning = true) } },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
        canRemove -> {
            WpButton(stringResource(if (chat) Res.string.options_sign_out_revoke else Res.string.options_remove_from_device),
                { run(if (chat) AccountAction.REVOKE else AccountAction.REMOVE) },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !modelBusy)
            if (!chat) WpText(stringResource(Res.string.options_removing_leaves_key), 13f, c.text3, lineHeight = 1.38f)
        }
        reviewOnly -> Unit
        else -> {
            WpText(stringResource(Res.string.options_connect_eligible),
                13f, c.text3, lineHeight = 1.38f)
            WpButton(stringResource(if (chat) Res.string.options_continue_chatgpt else Res.string.options_connect_openrouter), { run(AccountAction.CONNECT) },
                Modifier.fillMaxWidth(), compact = true, icon = provider.icon)
        }
    }
    if (!reviewOnly && busy == null && reply != null) {
        if (canRemove) {
            WpButton(stringResource(if (chat) Res.string.options_manage_usage else Res.string.options_manage_keys), {
                model.platform.openUrl(if (chat) "https://chatgpt.com/settings/usage" else "https://openrouter.ai/settings/keys")
            }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
    }
}
