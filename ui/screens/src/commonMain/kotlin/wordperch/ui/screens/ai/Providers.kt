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

/** The three families a chat may use (#211), in the order the picker lists them. Nothing else is offered. */
internal enum class ProviderFamily(val label: String, val monogram: String, val providers: Set<String>) {
    // The monograms are the providers' own declared ones (#202); a connection's declaration wins when it has one.
    CLAUDE("Claude", "CL", setOf("claude")),
    CHATGPT("ChatGPT", "CG", setOf("chatgpt", "codex", "openai")),
    OPENROUTER("OpenRouter", "OR", setOf("openrouter")),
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
    "needs_sign_in" -> if (method == "api_key") "Replace key" else "Sign in again"
    else -> if (method == "api_key") "Add key" else "Sign in"
}

internal fun AiConnection.pickerState(): String = when (state) {
    "connected" -> "Connected"
    "not_for_you" -> "Not available for you"
    "unavailable" -> "Unavailable right now"
    "needs_sign_in" -> "Needs you to sign in again"
    else -> "Not connected"
}

/**
 * What a row says it costs and where the text goes, for a chat (#211). OpenRouter follows the reader's Free models only
 * (on unless they turned it off, #207); ChatGPT's own line describes Talk, so a chat says what a question sends.
 */
internal fun AiConnection.chatLines(freeOnly: Boolean): Pair<String?, String?> = when {
    provider == "openrouter" && freeOnly -> FREE_COST to FREE_PRIVACY
    provider == "openrouter" -> PAID_ROUTER_COST to PAID_ROUTER_PRIVACY
    provider == "chatgpt" || provider == "codex" -> cost to "Sends the passage you choose and your question to OpenAI."
    else -> cost to dataHandling
}

internal const val FREE_COST = "Free models · nothing is charged"
internal const val FREE_PRIVACY = "Free models may keep and use what you send, including book passages."
internal const val PAID_ROUTER_COST = "Billed to your own OpenRouter key, within the limits you set."
internal const val PAID_ROUTER_PRIVACY = "Zero-retention models only. Sends the passage you choose and your question to OpenRouter."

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
            WpSheet("Connect an account", Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    WpText("Your sign-in or key stays on your server. Each answer says which account it used and what was sent.",
                        14f, c.text2, Modifier.padding(bottom = 8.dp))
                    when (val state = load.state) {
                        is Load.Loading -> WpText("Loading…", 15f, c.text2)
                        is Load.Failed -> Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                            WpText("Couldn’t reach your server.", 15f, c.text2, Modifier.weight(1f))
                            WpButton("Try again", load.retry, kind = ButtonKind.SECONDARY, compact = true)
                        }
                        is Load.Ready -> {
                            val families = state.value.connections.byFamily()
                            if (families.isEmpty()) WpText("Your server’s owner hasn’t turned on Claude, ChatGPT or OpenRouter.", 15f, c.text2)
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
            WpText(if (free) "OpenRouter · free models" else title, 16f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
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
                catch (_: Exception) { problem = "Couldn’t save that. Check your connection and try again." }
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
            WpSheet("Before you use a free model", Modifier.fillMaxWidth()) {
                Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(if (tv) 18.dp else 12.dp)) {
                    val size = if (tv) 26f else 15f
                    Notice(WpIcons.circleCheck, "Free through OpenRouter. Nothing is charged to you.", size)
                    Notice(WpIcons.hourglass, "It answers one request at a time, so an answer may wait its turn.", size)
                    Notice(WpIcons.eye, "The free model’s provider may keep the passages, notes and questions WordPerch sends, " +
                        "and use them to improve its service. Don’t use it for anything you’d keep private.", size, warn = true)
                    WpText("This is the same agreement as in Settings, for all your devices. You can withdraw it there, " +
                        "and pick another model any time.", if (tv) 22f else 13f, c.text3)
                    problem?.let { WpText(it, if (tv) 22f else 13f, c.error) }
                    if (tv) {
                        WpText("Scan with your phone to agree there. Nothing to type here.", 22f, c.text2)
                        Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                            Box(Modifier.size(260.dp).clip(RoundedCornerShape(24.dp)).background(Color(0xFFF5F5F7)).padding(20.dp),
                                contentAlignment = Alignment.Center) {
                                wordperch.ui.kit.WpQrCode(wordperch.ui.screens.settings.freeTermsLink(model.server.orEmpty()),
                                    "Code to scan with your phone's camera", Modifier.fillMaxSize())
                            }
                        }
                        WpButton("Not now", onCancel, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
                    } else Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                        WpButton("Not now", onCancel, kind = ButtonKind.SECONDARY, compact = true)
                        WpButton(if (saving) "Saving…" else "Use free models", onUse, compact = true, enabled = !saving)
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
