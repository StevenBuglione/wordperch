package wordperch.ui.screens.settings

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.launch
import wordperch.client.PluginViewOut
import wordperch.client.ViewNode
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.WpButton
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

/**
 * What installed plugins add to a screen. Each plugin returns parts from a fixed catalog, drawn
 * here with the kit, so a plugin cannot change how the app looks or run code in it. A slow or
 * failing plugin simply shows nothing.
 */
@Composable
fun PluginSlot(model: AppModel, slot: String, bookId: String? = null, modifier: Modifier = Modifier) {
    val client = model.client ?: return
    val views = rememberLoad(slot, bookId, client) { client.pluginViews(slot, bookId) }
    val ready = (views.state as? Load.Ready)?.value ?: return
    if (ready.isEmpty()) return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(wp.sizes.spaceGapStack.dp)) {
        for (view in ready) PluginView(model, view, Modifier.fillMaxWidth())
    }
}

@Composable
fun PluginView(model: AppModel, view: PluginViewOut, modifier: Modifier = Modifier) {
    val node = view.node
    if (node is ViewNode.Section) {
        WpCard(modifier, label = node.title) {
            for (child in node.children) Node(model, view.plugin, child)
            node.footnote?.let { WpText(it, wp.sizes.typeFootnoteSize, wp.colors.text4) }
        }
    } else {
        WpCard(modifier, label = view.pluginName) { Node(model, view.plugin, node) }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Node(model: AppModel, plugin: String, node: ViewNode) {
    val c = wp.colors
    val s = wp.sizes
    when (node) {
        is ViewNode.Section -> {
            WpText(node.title, s.typeLabelSize, c.text1, weight = FontWeight.SemiBold)
            for (child in node.children) Node(model, plugin, child)
        }
        is ViewNode.Text -> when (node.style) {
            "SECONDARY" -> WpText(node.text, s.typeSmallSize, c.text3)
            "FOOTNOTE" -> WpText(node.text, s.typeFootnoteSize, c.text4)
            else -> WpText(node.text, s.typeBodySize, c.text1, book = true, lineHeight = 1.4f)
        }
        is ViewNode.Row -> Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpText(node.label, s.typeSmallSize, c.text3, Modifier.weight(1f))
            WpText(node.value, s.typeSmallSize, c.text1, weight = FontWeight.Medium)
        }
        is ViewNode.Chips -> FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            for (label in node.labels) WpTag(label)
        }
        is ViewNode.Link -> WpButton(node.label, { model.platform.openUrl(node.url) }, kind = ButtonKind.SECONDARY, icon = WpIcons.externalLink)
        is ViewNode.Button -> {
            val scope = rememberCoroutineScope()
            WpButton(
                node.label,
                { scope.launch { runCatching { model.client?.callPlugin(plugin, node.endpoint, node.body) }.onFailure { model.notice = failure(it).message } } },
                kind = if (node.style == "PRIMARY") ButtonKind.PRIMARY else ButtonKind.SECONDARY,
            )
        }
        is ViewNode.Progress -> WpProgress(node.value.toFloat(), node.label, Modifier.fillMaxWidth())
    }
}
