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
    CLAUDE("Claude", "C", setOf("claude")),
    CHATGPT("ChatGPT", "G", setOf("chatgpt", "codex", "openai")),
    OPENROUTER("OpenRouter", "O", setOf("openrouter")),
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

/** OpenRouter's free models through OpenCode: no cost, and they may keep what they are sent. */
internal val AiConnection.freeRoute: Boolean get() = provider == "openrouter" && harness == "opencode"

/**
 * Connect another account (#211): Claude, ChatGPT and OpenRouter, each with what it costs and where the text goes,
 * as the provider itself declared. Choosing one continues in Settings, where its sign-in or key lives.
 */
@Composable
internal fun ProviderPicker(model: AppModel, onClose: () -> Unit) {
    val c = wp.colors
    val client = model.client ?: return
    val load = rememberLoad(client, model.session) { client.aiConnections() }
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
                                ProviderRow(family, connection) { onClose(); model.connectAiAccount(connection.provider) }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun ProviderRow(family: ProviderFamily, connection: AiConnection, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    val action = connection.pickerAction()
    val tappable = connection.state != "not_for_you"
    val free = connection.freeRoute
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp))
        .then(if (tappable) Modifier.wpTap(i, onClick, role = Role.Button) else Modifier)
        .background(if (tappable && (i.hovered || i.focused)) c.fill2 else Color.Transparent).padding(12.dp),
        verticalAlignment = Alignment.Top, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Box(Modifier.size(36.dp).clip(CircleShape).background(c.control), contentAlignment = Alignment.Center) {
            WpText(family.monogram, 15f, c.text1, weight = FontWeight.Bold)
        }
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            // The family's name, and the service's own when it differs: "ChatGPT · OpenAI API".
            val title = if (connection.label == family.label) family.label else "${family.label} · ${connection.label}"
            WpText(if (free) "OpenRouter · free models" else title, 16f, c.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
            WpText(connection.pickerState(), 13f, if (connection.state == "connected") c.text2 else c.text3)
            connection.cost?.let { WpText(it, 13f, c.text2, lineHeight = 1.35f) }
            connection.dataHandling?.let { WpText(it, 13f, if (free) c.accent("amber") ?: c.text2 else c.text3, lineHeight = 1.35f) }
            if (connection.state == "not_for_you") connection.reason?.let { WpText(it, 13f, c.text3, lineHeight = 1.35f) }
        }
        if (action != null) WpText(action, 14f, c.text1, weight = FontWeight.SemiBold)
        else if (tappable) WpIconView(WpIcons.chevronRight, 16f, c.text2)
    }
}

/** Where the reader's acknowledgement of the free-model notice is kept, per reader on this device. */
internal fun freeNoticeKey(reader: String?) = "ai.freeNotice." + (reader ?: "display")

/**
 * The notice before a chat first uses a free model (#211): free models cost nothing, answer one request at a time,
 * and may keep what they are sent. The reader agrees once; until then nothing is sent to one.
 */
@Composable
internal fun FreeModelNotice(onUse: () -> Unit, onCancel: () -> Unit) {
    val c = wp.colors
    val tv = wp.isTv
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
                    WpText("Each answer still says what was sent and where. You can pick another model any time.", if (tv) 22f else 13f, c.text3)
                    Row(Modifier.fillMaxWidth().padding(top = 4.dp), horizontalArrangement = Arrangement.spacedBy(10.dp, Alignment.End)) {
                        WpButton("Not now", onCancel, kind = ButtonKind.SECONDARY, compact = !tv)
                        WpButton("Use free models", onUse, compact = !tv)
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
