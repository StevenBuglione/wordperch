package wordperch.ui.screens.ai

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.foundation.layout.fillMaxSize
import kotlinx.coroutines.launch
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.client.AiConnection
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpModal
import wordperch.ui.kit.WpSheet
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpTap
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.ai_chatgpt_privacy
import wordperch.ui.screens.resources.ai_connect_none
import wordperch.ui.screens.resources.ai_connect_note
import wordperch.ui.screens.resources.ai_connect_title
import wordperch.ui.screens.resources.ai_connect_unreachable
import wordperch.ui.screens.resources.ai_free_cost
import wordperch.ui.screens.resources.ai_free_cost_note
import wordperch.ui.screens.resources.ai_free_privacy
import wordperch.ui.screens.resources.ai_free_privacy_note
import wordperch.ui.screens.resources.ai_free_qr
import wordperch.ui.screens.resources.ai_free_queue_note
import wordperch.ui.screens.resources.ai_free_same_agreement
import wordperch.ui.screens.resources.ai_free_save_failed
import wordperch.ui.screens.resources.ai_free_scan
import wordperch.ui.screens.resources.ai_free_title
import wordperch.ui.screens.resources.ai_openrouter_free
import wordperch.ui.screens.resources.ai_paid_router_cost
import wordperch.ui.screens.resources.ai_paid_router_privacy
import wordperch.ui.screens.resources.ai_sign_in
import wordperch.ui.screens.resources.ai_state_connected
import wordperch.ui.screens.resources.ai_state_needs_sign_in
import wordperch.ui.screens.resources.ai_state_not_connected
import wordperch.ui.screens.resources.ai_state_not_for_you
import wordperch.ui.screens.resources.ai_state_unavailable
import wordperch.ui.screens.resources.ai_use_free_models
import wordperch.ui.screens.resources.common_loading
import wordperch.ui.screens.resources.common_saving
import wordperch.ui.screens.resources.common_try_again
import wordperch.ui.screens.resources.options_consent_not_now
import wordperch.ui.screens.resources.settings_add_key
import wordperch.ui.screens.resources.settings_replace_key
import wordperch.ui.screens.resources.settings_sign_in_again

/** The three families a chat may use (#211), in the order the picker lists them. Nothing else is offered. */
internal enum class ProviderFamily(val label: String, val monogram: String, val providers: Set<String>) {
    // The monograms are the providers' own declared ones (#202); a connection's declaration wins when it has one.
    CLAUDE("Claude", "CL", setOf("claude")), // i18n-ignore: a provider's name and badge letters
    CHATGPT("ChatGPT", "CG", setOf("chatgpt", "codex", "openai")), // i18n-ignore: a provider's name and badge letters
    OPENROUTER("OpenRouter", "OR", setOf("openrouter")), // i18n-ignore: a provider's name and badge letters
}

/**
 * The connections the picker offers, grouped by family. A service the server offers that isn't one of the three
 * families never appears, whatever the server lists.
 */
internal fun List<AiConnection>.byFamily(): List<Pair<ProviderFamily, List<AiConnection>>> =
    ProviderFamily.entries.mapNotNull { f -> filter { it.provider in f.providers }.takeIf { it.isNotEmpty() }?.let { f to it } }

/** What a connection's row offers: its state in the reader's words, or null when there's nothing to do. */
internal fun AiConnection.pickerAction(): String? = when (state) {
    "connected" -> null
    "not_for_you" -> null
    "unavailable" -> null
    "needs_sign_in" -> tr(if (method == "api_key") Res.string.settings_replace_key else Res.string.settings_sign_in_again)
    else -> tr(if (method == "api_key") Res.string.settings_add_key else Res.string.ai_sign_in)
}

internal fun AiConnection.pickerState(): String = tr(when (state) {
    "connected" -> Res.string.ai_state_connected
    "not_for_you" -> Res.string.ai_state_not_for_you
    "unavailable" -> Res.string.ai_state_unavailable
    "needs_sign_in" -> Res.string.ai_state_needs_sign_in
    else -> Res.string.ai_state_not_connected
})

/**
 * What a row says it costs and where the text goes, for a chat (#211). OpenRouter follows the reader's Free models only
 * (on unless they turned it off, #207); ChatGPT's own line describes Talk, so a chat says what a question sends.
 */
internal fun AiConnection.chatLines(freeOnly: Boolean): Pair<String?, String?> = when {
    provider == "openrouter" && freeOnly -> FREE_COST to FREE_PRIVACY
    provider == "openrouter" -> PAID_ROUTER_COST to PAID_ROUTER_PRIVACY
    provider == "chatgpt" || provider == "codex" -> cost to tr(Res.string.ai_chatgpt_privacy)
    else -> cost to dataHandling
}

internal val FREE_COST: String get() = tr(Res.string.ai_free_cost)
internal val FREE_PRIVACY: String get() = tr(Res.string.ai_free_privacy)
internal val PAID_ROUTER_COST: String get() = tr(Res.string.ai_paid_router_cost)
internal val PAID_ROUTER_PRIVACY: String get() = tr(Res.string.ai_paid_router_privacy)

/** The reader's OpenRouter choice and their acceptance of its free models' terms, as the server keeps them (#207). */
internal suspend fun AppModel.freeTerms(): wordperch.study.IntelligencePreferences? {
    val client = client ?: return null
    return client.intelligence(false, null, (session as? wordperch.ui.screens.Session.Reader)?.profile?.id).settings
}

/** Free models may answer now: Free models only is off, or its terms are accepted. A failure counts as not yet. */
internal suspend fun AppModel.freeTermsAccepted(): Boolean =
    try { freeTerms()?.let { !it.openRouterFreeOnly || it.openRouterFreeAcceptedAt != null } ?: false }
    catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (_: Exception) { false }

/** Records the acceptance where Settings → OpenCode → OpenRouter does: one consent for every device (#207). */
internal suspend fun AppModel.acceptFreeTerms() {
    val client = client ?: error("No server")
    val reader = (session as? wordperch.ui.screens.Session.Reader)?.profile?.id
    val state = client.intelligence(false, null, reader)
    client.changeIntelligence(wordperch.study.IntelligenceChange(state.revision,
        state.settings.copy(openRouterFreeAcceptedAt = kotlin.time.Clock.System.now().epochSeconds)), reader)
}

/**
 * Connect another account (#211): Claude, ChatGPT and OpenRouter, each with what it costs and where the text goes,
 * as the provider itself declared. Choosing one continues in Settings, where its sign-in or key lives.
 */
@Composable
internal fun ProviderPicker(model: AppModel, onClose: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val load = rememberLoad(client, model.session) { client.aiConnections() }
    // Whether OpenRouter is on free models: the row says what it costs either way. Unknown reads as the default, on.
    val terms = rememberLoad(client, model.session, "terms") { model.freeTerms() }
    val freeOnly = (terms.state as? Load.Ready)?.value?.openRouterFreeOnly ?: true
    WpModal(onClose) {
        Box(if (wp.isPhone) Modifier.fillMaxWidth() else Modifier.widthIn(max = 480.dp)) {
            WpSheet(stringResource(Res.string.ai_connect_title), Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    WpText(stringResource(Res.string.ai_connect_note),
                        14f, c.text2, Modifier.padding(bottom = 8.dp))
                    when (val state = load.state) {
                        is Load.Loading -> WpText(stringResource(Res.string.common_loading), 15f, c.text2)
                        is Load.Failed -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            WpText(stringResource(Res.string.ai_connect_unreachable), 15f, c.text2, Modifier.weight(1f))
                            WpButton(stringResource(Res.string.common_try_again), load.retry, kind = ButtonKind.SECONDARY, compact = true)
                        }
                        is Load.Ready -> {
                            val families = state.value.connections.byFamily()
                            if (families.isEmpty()) WpText(stringResource(Res.string.ai_connect_none), 15f, c.text2)
                            for ((family, connections) in families) for (connection in connections) {
                                ProviderRow(family, connection, freeOnly) { onClose(); model.connectAiAccount(connection.provider) }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ProviderRow(family: ProviderFamily, connection: AiConnection, freeOnly: Boolean, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val action = connection.pickerAction()
    val tappable = connection.state != "not_for_you"
    val free = connection.provider == "openrouter" && freeOnly
    val (cost, privacy) = connection.chatLines(freeOnly)
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
        .then(if (tappable) Modifier.wpTap(i, onClick, role = Role.Button) else Modifier)
        .background(if (tappable && (i.hovered || i.focused)) c.fill2 else Color.Transparent).padding(12.dp),
        verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        ProviderBadge(connection.monogram ?: family.monogram)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            // The family's name, and the service's own when it differs: "ChatGPT · OpenAI API".
            val title = if (connection.label == family.label) family.label else "${family.label} · ${connection.label}"
            WpText(if (free) stringResource(Res.string.ai_openrouter_free) else title, 16f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            WpText(connection.pickerState(), 13f, if (connection.state == "connected") c.text2 else c.text3)
            cost?.let { WpText(it, 13f, c.text2, lineHeight = 1.35f) }
            privacy?.let { WpText(it, 13f, if (free) c.accent("amber") ?: c.text2 else c.text3, lineHeight = 1.35f) }
            if (connection.state == "not_for_you") connection.reason?.let { WpText(it, 13f, c.text3, lineHeight = 1.35f) }
        }
        if (action != null) WpText(action, 14f, c.text1, weight = FontWeight.SemiBold)
        else if (tappable) WpIconView(WpIcons.chevronRight, 16f, c.text2)
    }
}

/**
 * A provider's badge: its declared monogram (#202), "CL", "CG", "OR", set in WordPerch's own accent rather than a
 * provider's brand colour or logo.
 */
@Composable
internal fun ProviderBadge(monogram: String, size: Float = 36f) {
    val c = wp.colors
    val ink = c.accent("tide") ?: c.text1
    Box(Modifier.size(size.dp).clip(RoundedCornerShape((size * 0.28f).dp)).background(ink.copy(alpha = 0.16f)),
        contentAlignment = Alignment.Center) {
        WpText(monogram.take(2).uppercase(), size * 0.36f, ink, weight = FontWeight.Bold, maxLines = 1)
    }
}

/**
 * The notice before a chat first uses a free model (#211): free models cost nothing, answer one request at a time,
 * and may keep what they are sent. It is the same consent as Settings → OpenCode → OpenRouter's free models' terms
 * (#207), kept on the server: a reader who accepted there, on any device, never sees it, and Use free models records
 * it there. A TV can't accept: it shows a code that opens the terms on the reader's phone, and carries on once they
 * accept there.
 */
@Composable
internal fun FreeModelNotice(model: AppModel, onAccepted: () -> Unit, onCancel: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
    val scope = rememberCoroutineScope()
    var saving by remember { mutableStateOf(false) }
    var problem by remember { mutableStateOf<String?>(null) }
    if (tv) LaunchedEffect(Unit) {
        while (true) {
            kotlinx.coroutines.delay(3000)
            if (model.freeTermsAccepted()) { onAccepted(); return@LaunchedEffect }
        }
    }
    val onUse: () -> Unit = {
        if (!saving) {
            saving = true
            scope.launch {
                try { model.acceptFreeTerms(); onAccepted() }
                catch (e: kotlinx.coroutines.CancellationException) { throw e }
                catch (_: Exception) { problem = tr(Res.string.ai_free_save_failed) }
                finally { saving = false }
            }
        }
    }
    WpModal(onCancel) {
        Box(when {
            wp.isPhone -> Modifier.fillMaxWidth()
            tv -> Modifier.widthIn(max = 900.dp)
            else -> Modifier.widthIn(max = 460.dp)
        }) {
            WpSheet(stringResource(Res.string.ai_free_title), Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
                    val size = if (tv) 26f else 15f
                    Notice(WpIcons.circleCheck, stringResource(Res.string.ai_free_cost_note), size)
                    Notice(WpIcons.hourglass, stringResource(Res.string.ai_free_queue_note), size)
                    Notice(WpIcons.eye, stringResource(Res.string.ai_free_privacy_note), size, warn = true)
                    WpText(stringResource(Res.string.ai_free_same_agreement), if (tv) 22f else 13f, c.text3)
                    problem?.let { WpText(it, if (tv) 22f else 13f, c.error) }
                    if (tv) {
                        WpText(stringResource(Res.string.ai_free_scan), 22f, c.text2)
                        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Box(Modifier.size(260.dp).clip(RoundedCornerShape(24.dp)).background(Color(0xFFF5F5F7)).padding(20.dp),
                                contentAlignment = Alignment.Center) {
                                wordperch.ui.kit.WpQrCode(wordperch.ui.screens.settings.freeTermsLink(model.server.orEmpty()),
                                    stringResource(Res.string.ai_free_qr), Modifier.fillMaxSize())
                            }
                        }
                        WpButton(stringResource(Res.string.options_consent_not_now), onCancel, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
                    } else Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                        WpButton(stringResource(Res.string.options_consent_not_now), onCancel, kind = ButtonKind.SECONDARY, compact = true)
                        WpButton(stringResource(if (saving) Res.string.common_saving else Res.string.ai_use_free_models), onUse, compact = true,
                            enabled = !saving)
                    }
                }
            }
        }
    }
}

@Composable
private fun Notice(icon: wordperch.ui.kit.WpIcon, text: String, size: Float, warn: Boolean = false) {
    val c = wp.colors
    val ink = if (warn) c.accent("amber") ?: c.text1 else c.text1
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.Top) {
        WpIconView(icon, size + 2f, ink)
        WpText(text, size, c.text1, Modifier.weight(1f), lineHeight = 1.4f)
    }
}
