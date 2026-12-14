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
    override fun toString() = "AccountSummary(slot=$slot, connected=$connected, needsReview=$needsReview)"
}

internal fun accountSummary(states: List<AccountState>): AccountSummary {
    val active = states.withIndex().filter { it.value in setOf(AccountState.PLAN, AccountState.IDENTITY, AccountState.KEY) }
    val expired = states.indexOf(AccountState.EXPIRED)
    val unknown = states.indexOf(AccountState.UNKNOWN)
    return when {
        expired >= 0 -> AccountSummary("Session expired", expired)
        unknown >= 0 -> AccountSummary("Check connection", unknown)
        active.size > 1 -> AccountSummary("${active.size} connected", active.first().index, true)
        active.isEmpty() -> AccountSummary("Sign in")
        else -> {
            val (slot, state) = active.single()
            AccountSummary(when (state) {
                AccountState.IDENTITY -> "Identity only"
                AccountState.KEY -> "Key saved"
                else -> "Plan connected"
            }, slot, true)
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
            Notice.CHECK_CHATGPT -> if (reply.state == AccountState.EXPIRED) "Finish sign-out" else "Review access"
            Notice.CHECK_KEYS, Notice.LOCAL_ONLY -> "Review keys"
            else -> continue
        }
        return AccountSummary(label, slot, needsReview = true)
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
                WpText("Preferred for account ${state.slot + 1} · $preferred", 14f, c.text2, lineHeight = 1.28f)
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
internal fun ProviderList(accounts: PersonalAccounts?, open: (Provider, Int) -> Unit) {
    val c = wp.colors
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText("Personal accounts", 14f, c.text2, Modifier.padding(start = 4.dp).semantics { heading() }, weight = FontWeight.SemiBold)
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill2)) {
            for ((index, provider) in Provider.entries.withIndex()) key(accounts, provider) {
                val manager = accounts?.takeIf { provider in it.supported && !it.sampleOnly }
                var summary by remember(manager) { mutableStateOf<AccountSummary?>(null) }
                LaunchedEffect(manager) {
                    if (manager == null) return@LaunchedEffect
                    summary = manager.overview(provider)
                }
                val state = summary ?: AccountSummary(when {
                    manager != null -> "Checking…"
                    provider == Provider.CLAUDE -> "External app"
                    provider == Provider.ANTIGRAVITY -> "Unavailable"
                    else -> "Preview only"
                })
                AccountRow(index, provider, provider.title, provider.summary + " · " + state.label, state) {
                    open(provider, state.slot)
                }
            }
        }
        WpText(if (accounts == null) "Account sign-in is available in the personal preview."
            else "Sign-in is optional. Connecting an account won’t start a reading request.",
            13f, c.text3, Modifier.padding(horizontal = 4.dp), lineHeight = 1.38f)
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
            else -> "To manage this account, open WordPerch Personal on a Linux desktop or the Android preview on a phone or tablet."
        }, 15f, c.text2, lineHeight = 1.4f)
        if (provider == Provider.CLAUDE && manager == null) {
            WpButton("Open Claude", { model.platform.openUrl("https://claude.ai/new") },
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
                WpText("Reading access", 16f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                WpText(if (passageReview) "Ask every time" else "Off", 15f, c.text2)
            }
            WpText(if (passageReview)
                "Only a highlight you approve goes to OpenAI. Private books, your notes and nearby text stay here."
                else "Books, notes and questions stay on your server. This connection can’t use voice or perform actions.",
                14f, c.text2, lineHeight = 1.4f)
            Disclosure("Model capabilities") {
                for (kind in Modality.entries) {
                    val from = kind in provider.maximum.input
                    val to = kind in provider.maximum.output
                    val direction = when {
                        passageReview -> if (kind == Modality.TEXT) "Explain highlights" else "Unavailable"
                        kind == Modality.VOICE && provider.maximum.liveVoice -> "Live conversation"
                        kind == Modality.VOICE && from && to -> "Recorded audio"
                        from && to -> "Input and output"
                        from -> "Input only"
                        to -> "Output only"
                        else -> "Unsupported"
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        WpText(when (kind) {
                            Modality.TEXT -> "Text"
                            Modality.IMAGE -> "Images"
                            Modality.VOICE -> "Voice"
                        }, 15f, c.text1, Modifier.weight(1f))
                        WpText(direction, 14f, c.text2, Modifier.weight(1.4f))
                    }
                }
                WpText(if (passageReview) "Requires a model that supports text input and output. No automatic requests or fallback."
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
    Row(Modifier.fillMaxWidth().wpTap(i, if (enabled) ({ expanded = !expanded }) else null)
        .semantics(mergeDescendants = true) { if (enabled) stateDescription = if (expanded) "Expanded" else "Collapsed" }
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
    val title = "Account ${current + 1}" + if (state == null) "" else " · Switch or add"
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
                    WpText("Account ${slot + 1}", 15f, c.text1, weight = FontWeight.Medium)
                    val info = status?.let { accountOverview(listOf(it)) }
                    WpText((info?.label ?: "Checking…") + (info?.preferredModel?.let { " · $it" } ?: ""),
                        14f, c.text2, lineHeight = 1.32f)
                }
            }
        }
        WpText("Each account or workspace has its own sign-in on this device.", 14f, c.text2, lineHeight = 1.35f)
    }
}

private const val reviewConnection = "We couldn’t confirm that access ended. In ChatGPT, open Settings → Security and login → Sign in with ChatGPT and check WordPerch."

@Composable
private fun DisconnectHelp(model: AppModel) {
    WpButton("How to disconnect", {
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
            WpButton(if (live) "Sign out and revoke" else "End practice", { run(AccountAction.REVOKE) },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        } else {
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(22.dp)).background(c.control).padding(20.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    if (live) Brand(Provider.CHATGPT) else WpIconView(WpIcons.bookOpen, 26f, c.position)
                    WpText(when {
                        reply.ended -> if (live) "Session ended" else "Practice complete"
                        live -> "Try Explain with ChatGPT"
                        else -> "Practice an explanation"
                    }, 20f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                }
                WpText(when {
                    note == Notice.CHECK_CHATGPT -> reviewConnection
                    reply.ended && note == Notice.FAILED -> "Couldn’t load the models. No sample was sent. Close the preview and reopen it to try again."
                    reply.ended && live && note == Notice.REVOKED -> "ChatGPT confirmed revocation. You can close this window."
                    reply.ended -> "You can close this window. The sample and its answer will be discarded."
                    note == Notice.FAILED -> "Couldn’t connect. No sample was sent."
                    note == Notice.CANCELLED -> "Sign-in cancelled. No sample was sent."
                    reply.sample == AccountSample.NOTES_PLAN -> "Choose a model in Notes and review one fictional highlight. Only Allow once sends it to OpenAI using your ChatGPT plan or credits. The note stays on this computer."
                    reply.sample == AccountSample.NOTES_PRACTICE -> "Choose a model in Notes, check the highlight and save a simulated explanation. No sign-in or credits needed."
                    live -> "Choose a model for one fictional passage. Only Allow once uses your ChatGPT plan or credits. No personal books or notes are included."
                    else -> "Choose a sample model and review a request on this computer. No sign-in or credits needed."
                }, 15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
                if (note == Notice.CHECK_CHATGPT) DisconnectHelp(model)
                else if (!reply.ended) {
                    if (live) WpText("For eligible adults. This session stays in memory and signs out when the preview closes.", 14f, c.text2, lineHeight = 1.35f)
                    WpButton(if (live) "Continue with ChatGPT" else "Start practice", { run(AccountAction.CONNECT) },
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
    val status = when {
        busy != null && reply?.sample in setOf(AccountSample.PRACTICE, AccountSample.NOTES_PRACTICE) -> if (busy == AccountAction.REVOKE) "Ending practice…" else "Preparing your sample…"
        busy == AccountAction.CONNECT -> when {
            cancellation != null -> "Cancelling sign-in…"
            cancelFailed -> "Couldn’t confirm cancellation. Close the sign-in window or try Cancel again."
            else -> "Finish sign-in in your browser."
        }
        busy == AccountAction.REVOKE -> "Revoking this session…"
        busy == AccountAction.REMOVE -> "Removing the key…"
        (busy != null && !modelBusy) || reply == null -> "Checking this device…"
        reply.state == AccountState.UNKNOWN || note == Notice.UNAVAILABLE -> if (note == Notice.UNAVAILABLE)
            "The desktop link closed. Reopen WordPerch Personal to reconnect."
            else "Can’t verify local storage. Unlock your device or keyring and try again."
        note == Notice.REVOKED -> "Signed out. ChatGPT confirmed revocation of this session."
        note == Notice.CHECK_CHATGPT && canRemove -> "Sign-out was interrupted. Try again to revoke this session."
        note == Notice.CHECK_CHATGPT -> reviewConnection
        note == Notice.LOCAL_ONLY -> "Key removed from this device. Disable or delete it in OpenRouter to end provider access."
        note == Notice.CHECK_KEYS -> "We couldn’t verify the key. Check OpenRouter and disable the matching WordPerch key if present."
        note == Notice.FAILED -> "Couldn’t complete that action. Check your connection and try again."
        note == Notice.BUSY -> "Another account change is in progress. Check again in a moment."
        note == Notice.CANCELLED -> "Sign-in cancelled."
        note == Notice.MODEL_LIST_FAILED && reply.state == AccountState.SIGNED_OUT ->
            "Your session ended. Sign in again to see models."
        reply.state == AccountState.EXPIRED -> if (chat)
            "Your ChatGPT sign-in expired. Sign out and revoke, then connect again. Nothing from your books is sent until then."
            else "This key has expired. Remove it from this device before reconnecting."
        reply.state == AccountState.IDENTITY -> "Signed in, but ChatGPT didn’t allow WordPerch to use your plan."
        reply.state == AccountState.PLAN && accounts.passages != null ->
            "Choose a model, then use Explain with ChatGPT on a saved highlight. You approve each passage on this computer."
        reply.state == AccountState.PLAN -> "Connected to your ChatGPT plan. Nothing from your books is sent until you choose a model and approve a passage."
        reply.state == AccountState.KEY -> "Personal key saved on this device. Nothing from your books is sent with it yet."
        reviewOnly -> "No saved connection on this device."
        chat -> "Use your own ChatGPT plan. Eligible requests count toward your plan or credits."
        else -> "Creates a real personal key. Keep the $0.01 limit with no reset. No credits will be spent here."
    }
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
        busy == AccountAction.CONNECT -> WpButton("Cancel", {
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
            WpButton("Check again", { run(AccountAction.STATUS) }, Modifier.fillMaxWidth())
        note == Notice.CHECK_CHATGPT && !canRemove -> {
            DisconnectHelp(model)
            WpText("Dismissing this reminder won’t revoke access at ChatGPT.", 13f, c.text3, lineHeight = 1.38f)
            WpButton("Dismiss warning", { scope.launch { submit(AccountAction.STATUS, dismissWarning = true) } },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
        !canRemove && (note == Notice.CHECK_KEYS || note == Notice.LOCAL_ONLY) -> {
            WpButton("Manage keys", { model.platform.openUrl("https://openrouter.ai/settings/keys") }, Modifier.fillMaxWidth())
            WpText("Dismissing this reminder won’t disable a key at OpenRouter.", 13f, c.text3, lineHeight = 1.38f)
            WpButton("Dismiss warning", { scope.launch { submit(AccountAction.STATUS, dismissWarning = true) } },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
        canRemove -> {
            WpButton(if (chat) "Sign out and revoke" else "Remove from this device",
                { run(if (chat) AccountAction.REVOKE else AccountAction.REMOVE) },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !modelBusy)
            if (!chat) WpText("Removing the local copy leaves the key active at OpenRouter.", 13f, c.text3, lineHeight = 1.38f)
        }
        reviewOnly -> Unit
        else -> {
            WpText("For eligible adults. Your sign-in stays on this device. Connecting won’t send reading data.",
                13f, c.text3, lineHeight = 1.38f)
            WpButton(if (chat) "Continue with ChatGPT" else "Connect OpenRouter", { run(AccountAction.CONNECT) },
                Modifier.fillMaxWidth(), compact = true, icon = provider.icon)
        }
    }
    if (!reviewOnly && busy == null && reply != null) {
        if (canRemove) {
            WpButton(if (chat) "Manage usage" else "Manage keys", {
                model.platform.openUrl(if (chat) "https://chatgpt.com/settings/usage" else "https://openrouter.ai/settings/keys")
            }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
    }
}
