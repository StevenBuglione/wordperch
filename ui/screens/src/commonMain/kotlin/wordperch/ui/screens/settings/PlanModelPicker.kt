package wordperch.ui.screens.settings

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.study.providers.*
import wordperch.ui.kit.*

/** The account preference stays on this device. Changing it never starts a reading task. */
@Composable
internal fun PlanModelPicker(
    reply: AccountResult, busy: AccountAction?, show: () -> Unit, hide: () -> Unit, clear: () -> Unit, prefer: (String) -> Unit,
) {
    val c = wp.colors
    val trigger = remember { FocusRequester() }
    var restore by remember { mutableStateOf(false) }
    val header = rememberInteraction()
    val menu = reply.models
    val chosen = menu?.rows?.firstOrNull { it.selected }?.title ?: reply.preferredModel
    val missing = menu != null && chosen != null && menu.rows.none { it.selected }
    val caption = when {
        busy == AccountAction.LIST_MODELS -> "Checking this account with ChatGPT…"
        busy == AccountAction.PREFER_MODEL -> "Saving on this device…"
        busy == AccountAction.CLEAR_MODEL -> "Clearing on this device…"
        missing -> "Your saved model is unavailable. Choose another or clear the preference."
        menu != null && menu.rows.isEmpty() -> "ChatGPT returned no visible models for this account."
        menu != null -> "For this account on this device. Choosing a model won’t start a request."
        reply.notice == Notice.MODEL_LIMIT -> "ChatGPT reported a limit. Check Manage usage before trying again."
        reply.notice == Notice.MODEL_ACCESS -> "This account can’t list models. Check your plan or switch accounts."
        reply.notice == Notice.MODEL_LIST_FAILED -> "Couldn’t check models. Try again when you’re connected."
        reply.notice == Notice.MODEL_LIST_CHANGED -> "This list is out of date. Check available models again."
        reply.notice == Notice.MODEL_SAVED -> "Preference saved for this account on this device."
        reply.notice == Notice.MODEL_CLEARED -> "Preference cleared. Your reading settings are unchanged."
        else -> "Check available models with ChatGPT. No book text or notes are sent."
    }
    LaunchedEffect(busy, menu) {
        if (restore && busy == null && menu == null) {
            restore = false
            trigger.requestFocus()
        }
    }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(14.dp)).background(c.control)
        .then(if (wp.reduceMotion) Modifier else Modifier.animateContentSize())) {
        Row(Modifier.fillMaxWidth().focusRequester(trigger)
            .wpTap(header, if (menu == null) show else hide, enabled = busy == null)
            .semantics { stateDescription = if (menu != null) "Expanded" else "Collapsed" }
            .background(if (header.focused || header.hovered) c.control else Color.Transparent)
            .heightIn(min = 56.dp).padding(horizontal = 14.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            WpIconView(WpIcons.sparkles, 19f, c.position)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                WpText("Preferred model", 15f, c.text1, weight = FontWeight.SemiBold)
                WpText(chosen ?: "No preference", 14f, c.text2, lineHeight = 1.3f)
            }
            WpIconView(if (menu == null) WpIcons.chevronRight else WpIcons.chevronDown, 17f, c.text2)
        }
        WpText(caption, 14f, c.text2, Modifier.padding(start = 14.dp, end = 14.dp, bottom = 12.dp)
            .semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.35f)
        if (menu != null) {
            @Composable fun option(title: String, choice: String, active: Boolean) {
                val interaction = rememberInteraction()
                Row(Modifier.fillMaxWidth().wpTap(interaction, {
                    restore = interaction.focused
                    if (active) hide() else prefer(choice)
                }, enabled = busy == null).semantics { selected = active }
                    .background(if (interaction.focused || interaction.hovered || active) c.control else Color.Transparent)
                    .heightIn(min = 48.dp).padding(horizontal = 14.dp, vertical = 10.dp),
                    verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                    WpText(title, 15f, c.text1, Modifier.weight(1f), lineHeight = 1.3f,
                        weight = if (active) FontWeight.SemiBold else FontWeight.Normal)
                    if (active) WpIconView(WpIcons.check, 20f, c.position)
                }
            }
            for (row in menu.rows) key(row.choice) { option(row.title, row.choice, row.selected) }
        }
        if (reply.preferredModel != null) {
            val reset = rememberInteraction()
            Row(Modifier.fillMaxWidth().wpTap(reset, {
                restore = reset.focused
                clear()
            }, enabled = busy == null)
                .background(if (reset.focused || reset.hovered) c.control else Color.Transparent)
                .heightIn(min = 48.dp).padding(horizontal = 14.dp, vertical = 10.dp),
                verticalAlignment = Alignment.CenterVertically) {
                WpText("Clear preference", 15f, c.text1, weight = FontWeight.Medium)
            }
        }
    }
}
