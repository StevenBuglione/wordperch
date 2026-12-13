package wordperch.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.study.ModelReceipt
import wordperch.study.providers.Provider
import wordperch.ui.kit.*
import wordperch.ui.screens.setup.startedAgo

internal val ModelReceipt.needsPlanReview get() = destination == "openai" && state == "unknown"

internal fun ModelReceipt.processingLabel() = when (destination) {
    "openai" -> "ChatGPT plan"
    "notes-sample", "companion-practice" -> "Practice"
    "local" -> "On this server"
    else -> "Service unverified"
}

internal fun ModelReceipt.outcome() = when (state) {
    "completed" -> "Completed"
    "started" -> "In progress"
    "cancelled" -> "Cancelled"
    "sources" -> "Sources only"
    "unknown" -> "Outcome unknown"
    "failed" -> "Failed"
    else -> "Incomplete"
}

// Use a stable time zone when matching a plan receipt across devices.
internal fun ModelReceipt.planTime(): String {
    val iso = kotlin.time.Instant.fromEpochSeconds(time).toString()
    return iso.substringBeforeLast(':').replace('T', ' ') + " UTC"
}

@Composable
internal fun PlanActivity(review: List<ModelReceipt>, manage: () -> Unit) {
    val c = wp.colors
    val tap = rememberInteraction()
    Row(Modifier.fillMaxWidth().wpTap(tap, manage)
        .background(if (tap.focused || tap.hovered || tap.pressed) c.control else Color.Transparent)
        .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Brand(Provider.CHATGPT)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText("Manage usage", 16f, c.text1, weight = FontWeight.SemiBold)
            WpText(if (review.isEmpty()) "Check your allowance and charges in ChatGPT."
                else "Your plan may have been used. Check ChatGPT before trying again.",
                14f, c.text2, lineHeight = 1.32f)
        }
        WpIconView(WpIcons.externalLink, 18f, c.text2)
    }
    if (review.isNotEmpty()) ActivityRows(review, reviewing = true)
}

/** Keep request state separate from billing. No disclosure or refresh dispatches another request. */
@Composable
internal fun ActivityRows(receipts: List<ModelReceipt>, reviewing: Boolean = false) {
    val c = wp.colors
    val mixed = receipts.any { it.destination != "local" }
    for ((index, r) in receipts.withIndex()) key(r.id) {
        if (index > 0 || reviewing) Box(Modifier.fillMaxWidth().padding(start = 48.dp).height(1.dp).background(c.hairline))
        val (icon, tint) = when (r.state) {
            "completed" -> WpIcons.circleCheck to c.position
            "started" -> WpIcons.history to c.position
            "sources" -> WpIcons.bookOpen to c.text2
            "cancelled" -> WpIcons.x to c.text3
            "failed" -> WpIcons.circleAlert to c.error
            else -> WpIcons.circleQuestionMark to c.text1
        }
        Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {}
            .padding(horizontal = 16.dp, vertical = 13.dp),
            horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
            WpIconView(icon, 20f, tint)
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                    verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    WpText(taskName(r.task), 16f, c.text1, Modifier.padding(end = 8.dp), weight = FontWeight.Medium)
                    WpText(if (r.destination == "openai") r.planTime() else startedAgo(r.time), 14f, c.text3)
                }
                val destination = if (mixed && !reviewing) r.processingLabel() + " · " else ""
                WpText(destination + r.model + " · " + r.outcome(), 14f, c.text2, lineHeight = 1.32f)
            }
        }
    }
}
