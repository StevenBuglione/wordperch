package wordperch.ui.screens.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.PluginViewOut
import wordperch.client.ViewNode
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.SettingTrailing
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpChip
import wordperch.ui.kit.WpSegmented
import wordperch.ui.kit.WpSettingsRow
import wordperch.ui.kit.WpCard
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpProgress
import wordperch.ui.kit.WpTag
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Load
import wordperch.ui.screens.failure
import wordperch.ui.screens.rememberLoad
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_plugin_link_spoken
import wordperch.ui.screens.resources.options_plugin_progress_spoken

/**
 * What installed plugins add to a screen. Each plugin returns parts from a fixed catalog, drawn
 * here with the kit, so a plugin cannot change how the app looks or run code in it (#107). A slow or
 * failing plugin simply shows nothing, and a part from a newer catalog than this app's is skipped.
 */
@Composable
fun PluginSlot(model: AppModel, slot: String, bookId: String? = null, modifier: Modifier = Modifier, href: String? = null) {
    val client = model.client ?: return
    val views = rememberLoad(slot, bookId, href, client) { client.pluginViews(slot, bookId, href) }
    val ready = (views.state as? Load.Ready)?.value ?: return
    if (ready.isEmpty()) return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(wp.sizes.spaceGapStack.dp)) {
        for (view in ready) PluginView(model, view, slot, Modifier.fillMaxWidth(), bookId, href)
    }
}

/**
 * One plugin view as a card. A button, switch or choice runs the view's own action on the server and shows the view it
 * answers with; a switch or choice shows its new state at once and goes back if the server refuses it.
 */
@Composable
fun PluginView(model: AppModel, view: PluginViewOut, slot: String, modifier: Modifier = Modifier, bookId: String? = null,
               href: String? = null, card: Boolean = true) {
    var current by remember(view) { mutableStateOf<PluginViewOut?>(view) }
    var busy by remember(view) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val shown = current ?: return
    val act = PluginAct(busy) { action, on, value, optimistic ->
        val client = model.client ?: return@PluginAct
        if (busy) return@PluginAct
        val before = current
        optimistic?.let { current = shown.copy(node = it) }
        busy = true
        scope.launch {
            try {
                current = client.actOnPluginView(shown, slot, action, on, value, bookId, href)
            } catch (e: Throwable) {
                current = before
                model.notice = failure(e).message
            } finally {
                busy = false
            }
        }
    }
    val node = shown.node
    val content: @Composable androidx.compose.foundation.layout.ColumnScope.() -> Unit = {
        if (node is ViewNode.Section) {
            for (child in node.children) Node(model, shown, child, act)
            node.footnote?.let { WpText(it, wp.sizes.typeFootnoteSize, wp.colors.text4) }
        } else Node(model, shown, node, act)
    }
    val label = (node as? ViewNode.Section)?.title ?: shown.pluginName
    if (card) WpCard(modifier, label = label, content = content)
    else Column(modifier, verticalArrangement = Arrangement.spacedBy(wp.sizes.spaceGapStack.dp), content = content)
}

/** Runs an action of the view; [optimistic] is the part's new state to show while the server answers. */
internal class PluginAct(val busy: Boolean, val run: (action: String, on: Boolean?, value: String?, optimistic: ViewNode?) -> Unit)

/** What VoiceOver and TalkBack read for a part: the plugin's own label, or its visible words (#107). */
internal fun ViewNode.spoken(): String? = when (this) {
    is ViewNode.Section -> title
    is ViewNode.Text -> text
    is ViewNode.Row -> "$label, $value"
    is ViewNode.Chips -> labels.joinToString(", ")
    is ViewNode.Link -> tr(Res.string.options_plugin_link_spoken, label)
    is ViewNode.Button -> label
    is ViewNode.Progress -> tr(Res.string.options_plugin_progress_spoken, label, (value.coerceIn(0.0, 1.0) * 100).toInt())
    is ViewNode.ActionButton -> accessibilityLabel ?: label
    is ViewNode.Toggle -> accessibilityLabel ?: label
    is ViewNode.Choice -> accessibilityLabel ?: label
    ViewNode.Unsupported -> null
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Node(model: AppModel, view: PluginViewOut, node: ViewNode, act: PluginAct) {
    val c = wp.colors
    val s = wp.sizes
    when (node) {
        is ViewNode.Section -> {
            WpText(node.title, s.typeLabelSize, c.text1, weight = FontWeight.SemiBold)
            for (child in node.children) Node(model, view, child, act)
        }
        is ViewNode.Text -> when (node.style) {
            "SECONDARY" -> WpText(node.text, s.typeSmallSize, c.text3)
            "FOOTNOTE" -> WpText(node.text, s.typeFootnoteSize, c.text4)
            else -> WpText(node.text, s.typeBodySize, c.text1, book = true, lineHeight = 1.4f)
        }
        is ViewNode.Row -> Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) { contentDescription = node.spoken().orEmpty() },
            horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText(node.label, s.typeSmallSize, c.text3, Modifier.weight(1f))
            WpText(node.value, s.typeSmallSize, c.text1, weight = FontWeight.Medium)
        }
        is ViewNode.Chips -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (label in node.labels) WpTag(label)
        }
        // A TV has no browser, so a link isn't offered there.
        is ViewNode.Link -> if (!wp.isTv) WpButton(node.label, { model.platform.openUrl(node.url) }, kind = ButtonKind.SECONDARY,
            icon = WpIcons.externalLink, modifier = Modifier.semantics { contentDescription = node.spoken().orEmpty() })
        is ViewNode.Button -> {
            // The older button calls one of the plugin's own endpoints (plugin API 1.0); newer views use an action.
            val scope = rememberCoroutineScope()
            WpButton(
                node.label,
                { scope.launch { runCatching { model.client?.callPlugin(view.plugin, node.endpoint, node.body) }.onFailure { model.notice = failure(it).message } } },
                kind = if (node.style == "PRIMARY") ButtonKind.PRIMARY else ButtonKind.SECONDARY,
            )
        }
        is ViewNode.Progress -> WpProgress(node.value.toFloat(), node.label,
            Modifier.fillMaxWidth().semantics(mergeDescendants = true) { contentDescription = node.spoken().orEmpty() })
        is ViewNode.ActionButton -> WpButton(node.label, { act.run(node.action, null, null, null) },
            kind = if (node.style == "PRIMARY") ButtonKind.PRIMARY else ButtonKind.SECONDARY, enabled = !act.busy,
            modifier = Modifier.semantics { contentDescription = node.spoken().orEmpty() })
        is ViewNode.Toggle -> WpSettingsRow(node.label, SettingTrailing.Switch(node.on),
            Modifier.semantics(mergeDescendants = true) {
                contentDescription = node.spoken().orEmpty()
                toggleableState = ToggleableState(node.on)
            },
            description = node.description,
            onClick = { act.run(node.action, !node.on, null, node.copy(on = !node.on)) })
        is ViewNode.Choice -> Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            val picked = node.options.firstOrNull { it.value == node.selected }
            WpText(node.label, s.typeLabelSize, c.text1, weight = FontWeight.Medium,
                modifier = Modifier.semantics { contentDescription = node.spoken().orEmpty(); stateDescription = picked?.label.orEmpty() })
            fun pick(value: String) { if (value != node.selected) act.run(node.action, null, value, node.copy(selected = value)) }
            val labels = node.options.map { it.label }
            // A few short options read as one control; more, or longer ones, wrap as chips.
            if (labels.size <= 3 && labels.sumOf { it.length } <= 30) {
                WpSegmented(labels, node.options.indexOf(picked).coerceAtLeast(0), { pick(node.options[it].value) })
            } else FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                for (option in node.options) WpChip(option.label, option.value == node.selected, { pick(option.value) })
            }
        }
        ViewNode.Unsupported -> Unit
    }
}
