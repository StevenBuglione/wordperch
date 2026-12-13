package wordperch.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import wordperch.study.providers.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Session

private val Provider.icon get() = when (this) {
    Provider.CHATGPT -> ProviderIcons.openai
    Provider.CLAUDE -> ProviderIcons.claude
    Provider.OPENROUTER -> ProviderIcons.openrouter
    Provider.ANTIGRAVITY -> ProviderIcons.antigravity
}

@Composable
private fun Brand(provider: Provider) {
    Box(Modifier.size(40.dp).clip(RoundedCornerShape(12.dp)).background(wp.colors.control), Alignment.Center) {
        WpIconView(provider.icon, 24f, if (provider == Provider.CLAUDE) Color(0xFFD97757) else wp.colors.text1)
    }
}

@Composable
internal fun ProviderList(accounts: PersonalAccounts?, open: (Provider) -> Unit) {
    val c = wp.colors
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        WpText("AI accounts", 13f, c.text3, Modifier.padding(start = 4.dp).semantics { heading() }, weight = FontWeight.SemiBold)
        Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = .06f))) {
            for ((index, provider) in Provider.entries.withIndex()) {
                val i = rememberInteraction()
                if (index > 0) Box(Modifier.fillMaxWidth().padding(start = 68.dp).height(1.dp).background(c.text1.copy(alpha = .07f)))
                Row(Modifier.fillMaxWidth().wpTap(i, { open(provider) })
                    .background(if (i.focused || i.hovered) c.control else Color.Transparent)
                    .padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Brand(provider)
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        WpText(provider.title, 16f, c.text1, weight = FontWeight.SemiBold)
                        WpText(provider.summary, 13f, c.text3)
                    }
                    WpText(if (accounts?.supported?.contains(provider) == true) "Manage" else "Details", 13f, c.text3)
                    WpIconView(WpIcons.chevronRight, 16f, c.text4)
                }
            }
        }
        WpText(if (accounts == null) "Explore model support. Sign-in is available in the personal preview."
            else "Account preview only. Books, notes and questions stay on your server.",
            13f, c.text3, Modifier.padding(horizontal = 4.dp), lineHeight = 1.38f)
    }
}

@Composable
internal fun ProviderDetail(model: AppModel, provider: Provider, accounts: PersonalAccounts?, welcome: () -> Unit) {
    if (model.session !is Session.Reader || model.isTv) return
    val c = wp.colors
    val manager = accounts?.takeIf { provider in it.supported }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(Color.White.copy(alpha = .06f)).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Brand(provider)
            WpText(provider.summary, 17f, c.text1, weight = FontWeight.SemiBold)
        }
        if (manager != null) AccountControls(model, provider, manager, welcome)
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
        Column(verticalArrangement = Arrangement.spacedBy(9.dp)) {
            WpText("Provider capabilities", 13f, c.text3, Modifier.padding(start = 4.dp).semantics { heading() }, weight = FontWeight.SemiBold)
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(Color.White.copy(alpha = .06f)).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp)) {
                for (kind in Modality.entries) {
                    val from = kind in provider.maximum.input
                    val to = kind in provider.maximum.output
                    val direction = when {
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
                        WpText(direction, 14f, c.text3)
                    }
                }
            }
            WpText(if (provider.removal == Removal.NOT_CONNECTED) "Availability varies by model. Reading requests are off."
                else provider.details, 13f, c.text3, Modifier.padding(horizontal = 4.dp), lineHeight = 1.38f)
        }
    }
}

/** Only the disposable launcher offers this sample. The normal bridge has no approval method. */
@Composable
internal fun PersonalSample(model: AppModel, accounts: PersonalAccounts, welcome: () -> Unit,
                            content: @Composable (AccountSample) -> Unit) {
    AccountControls(model, Provider.CHATGPT, accounts, welcome, content)
}

@Composable
private fun AccountControls(model: AppModel, provider: Provider, accounts: PersonalAccounts, welcome: () -> Unit,
                            sample: (@Composable (AccountSample) -> Unit)? = null) {
    val chat = provider == Provider.CHATGPT
    val c = wp.colors
    val scope = rememberCoroutineScope()
    var slot by remember { mutableIntStateOf(0) }
    var result by remember(slot) { mutableStateOf<AccountResult?>(null) }
    var busy by remember { mutableStateOf<AccountAction?>(null) }
    var stopping by remember { mutableStateOf(false) }
    val session = model.session

    suspend fun submit(action: AccountAction) {
        if (session !== model.session || busy != null) return
        busy = action
        try {
            val reply = accounts.perform(provider, action, slot)
            if (session === model.session) {
                result = reply
                if (reply.notice == Notice.FIRST_PLAN && reply.state == AccountState.PLAN) welcome()
            }
        } catch (e: CancellationException) { throw e }
        catch (_: Exception) { result = AccountResult(AccountState.UNKNOWN, Notice.FAILED) }
        finally { busy = null; stopping = false }
    }
    DisposableEffect(accounts, slot) {
        onDispose { if (busy == AccountAction.CONNECT) model.cancelSignIn(accounts, provider, slot) }
    }
    LaunchedEffect(accounts, slot) { submit(AccountAction.STATUS) }
    fun run(action: AccountAction) { scope.launch { submit(action) } }
    val reply = result
    val note = reply?.notice
    val canRemove = reply?.connected == true || reply?.state == AccountState.EXPIRED
    if (sample != null && reply != null && busy == null && reply.sample != AccountSample.NONE &&
        reply.state != AccountState.UNKNOWN && reply.state != AccountState.IDENTITY) {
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
                    note == Notice.CHECK_CHATGPT -> "Remote revocation is unconfirmed. Check connected apps in ChatGPT settings."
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
                if (!reply.ended) {
                    if (live) WpText("For eligible adults. This session stays in memory and signs out when the preview closes.", 14f, c.text2, lineHeight = 1.35f)
                    WpButton(if (live) "Continue with ChatGPT" else "Start practice", { run(AccountAction.CONNECT) },
                        Modifier.fillMaxWidth(), compact = true, icon = if (live) ProviderIcons.openai else WpIcons.bookOpen)
                }
            }
        }
        return
    }
    val status = when {
        busy != null && reply?.sample in setOf(AccountSample.PRACTICE, AccountSample.NOTES_PRACTICE) -> if (busy == AccountAction.REVOKE) "Ending practice…" else "Preparing your sample…"
        busy == AccountAction.CONNECT -> if (stopping) "Cancelling sign-in…" else "Finish sign-in in your browser."
        busy == AccountAction.REVOKE -> "Revoking this session…"
        busy == AccountAction.REMOVE -> "Removing the key…"
        busy != null || reply == null -> "Checking this device…"
        reply.state == AccountState.UNKNOWN -> if (note == Notice.UNAVAILABLE)
            "The desktop link closed. Reopen WordPerch Personal to reconnect."
            else "Can’t verify local storage. Unlock your device or keyring and try again."
        note == Notice.REVOKED -> "Signed out. ChatGPT confirmed revocation of this session."
        note == Notice.CHECK_CHATGPT -> "Remote revocation is unconfirmed. Check connected apps in ChatGPT settings."
        note == Notice.LOCAL_ONLY -> "Key removed from this device. Disable or delete it in OpenRouter to end provider access."
        note == Notice.CHECK_KEYS -> "Connection incomplete. Check OpenRouter for a newly issued key and disable it."
        note == Notice.FAILED -> "Couldn’t complete that action. Check your connection and try again."
        note == Notice.BUSY -> "Another account change is in progress. Check again in a moment."
        note == Notice.CANCELLED -> "Sign-in cancelled."
        reply.state == AccountState.EXPIRED -> if (chat)
            "Session expired. Sign out and revoke before reconnecting. No reading requests are enabled."
            else "This key has expired. Remove it from this device before reconnecting."
        reply.state == AccountState.IDENTITY -> "Signed in with identity access only. No plan permission."
        reply.state == AccountState.PLAN -> "Plan permission granted. No reading requests are enabled."
        reply.state == AccountState.KEY -> "Personal key saved on this device. Reading requests are off."
        chat -> "Use your own ChatGPT plan. Eligible requests count toward your plan or credits."
        else -> "Creates a real personal key. Keep the $0.01 limit with no reset. No credits will be spent here."
    }
    WpText(status, 15f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
    when {
        busy == AccountAction.CONNECT -> WpButton("Cancel", {
            stopping = true
            scope.launch {
                try { accounts.perform(provider, AccountAction.CANCEL, slot) }
                catch (e: CancellationException) { throw e }
                catch (_: Exception) { stopping = false }
            }
        }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !stopping)
        busy != null || reply == null -> WpSkeleton(Modifier.fillMaxWidth().height(46.dp))
        reply.state == AccountState.UNKNOWN || note == Notice.BUSY ->
            WpButton("Check again", { run(AccountAction.STATUS) }, Modifier.fillMaxWidth())
        note == Notice.CHECK_KEYS || note == Notice.LOCAL_ONLY -> {
            WpButton("Manage keys", { model.platform.openUrl("https://openrouter.ai/settings/keys") }, Modifier.fillMaxWidth())
            WpButton("Done", { run(AccountAction.STATUS) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
        canRemove -> {
            WpButton(if (chat) "Sign out and revoke" else "Remove from this device",
                { run(if (chat) AccountAction.REVOKE else AccountAction.REMOVE) },
                Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            if (!chat) WpText("Removing the local copy leaves the key active at OpenRouter.", 13f, c.text3, lineHeight = 1.38f)
        }
        else -> {
            WpText("Account preview for eligible adults. WordPerch saves the connection securely on this device. No books or notes are sent.",
                13f, c.text3, lineHeight = 1.38f)
            WpButton(if (chat) "Continue with ChatGPT" else "Connect OpenRouter", { run(AccountAction.CONNECT) },
                Modifier.fillMaxWidth(), compact = true, icon = provider.icon)
        }
    }
    if (busy == null && reply != null) {
        if (canRemove || note == Notice.CHECK_CHATGPT) {
            WpButton(if (chat) "Manage usage" else "Manage keys", {
                model.platform.openUrl(if (chat) "https://chatgpt.com/settings/usage" else "https://openrouter.ai/settings/keys")
            }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
        }
        if (chat && reply.state != AccountState.UNKNOWN && sample == null) {
            WpText("ChatGPT account or workspace", 13f, c.text3)
            WpSegmented(listOf("1", "2", "3"), slot, { slot = it }, Modifier.fillMaxWidth())
        }
    }
}
