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
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_check_again
import wordperch.ui.screens.resources.options_checking
import wordperch.ui.screens.resources.options_manage_usage
import wordperch.ui.screens.resources.options_outcome_cancelled
import wordperch.ui.screens.resources.options_outcome_completed
import wordperch.ui.screens.resources.options_outcome_failed
import wordperch.ui.screens.resources.options_outcome_incomplete
import wordperch.ui.screens.resources.options_outcome_refused
import wordperch.ui.screens.resources.options_outcome_started
import wordperch.ui.screens.resources.options_outcome_unknown
import wordperch.ui.screens.resources.options_plan_activity_check
import wordperch.ui.screens.resources.options_plan_activity_review
import wordperch.ui.screens.resources.options_processing_local
import wordperch.ui.screens.resources.options_processing_plan
import wordperch.ui.screens.resources.options_processing_practice
import wordperch.ui.screens.resources.options_processing_unverified
import wordperch.ui.screens.resources.options_receipt_mark_not_charged
import wordperch.ui.screens.resources.options_receipt_undo
import wordperch.ui.screens.resources.options_sources_only
import wordperch.ui.screens.resources.options_uncertain

internal val ModelReceipt.needsPlanReview get() = destination == "openai" && state == "unknown" && resolution == null

internal fun ModelReceipt.processingLabel() = tr(when (destination) {
    "openai" -> Res.string.options_processing_plan
    "notes-sample", "companion-practice" -> Res.string.options_processing_practice
    "local" -> Res.string.options_processing_local
    else -> Res.string.options_processing_unverified
})

internal fun ModelReceipt.outcome() = tr(when (state) {
    "completed" -> Res.string.options_outcome_completed
    "started" -> Res.string.options_outcome_started
    "cancelled" -> Res.string.options_outcome_cancelled
    "sources" -> Res.string.options_sources_only
    "unknown" -> Res.string.options_outcome_unknown
    "failed" -> Res.string.options_outcome_failed
    "refused" -> Res.string.options_outcome_refused
    else -> Res.string.options_outcome_incomplete
})

// Use a stable time zone when matching a plan receipt across devices.
internal fun ModelReceipt.planTime(): String {
    val iso = kotlin.time.Instant.fromEpochSeconds(time).toString()
    return iso.substringBeforeLast(':').replace('T', ' ') + " UTC" // i18n-ignore: a time zone, matched with ChatGPT's own records
}

@Composable
internal fun PlanActivity(review: List<ModelReceipt>, actions: ReceiptActions? = null, manage: () -> Unit) {
    val c = wp.colors
    val tap = rememberInteraction()
    Row(Modifier.fillMaxWidth().wpTap(tap, manage)
        .background(if (tap.focused || tap.hovered || tap.pressed) c.control else Color.Transparent)
        .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Brand(Provider.CHATGPT)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            WpText(stringResource(Res.string.options_manage_usage), 16f, c.text1, weight = FontWeight.SemiBold)
            WpText(stringResource(if (review.isEmpty()) Res.string.options_plan_activity_check
                else Res.string.options_plan_activity_review),
                14f, c.text2, lineHeight = 1.32f)
        }
        WpIconView(WpIcons.externalLink, 18f, c.text2)
    }
    if (review.isNotEmpty()) ActivityRows(review, reviewing = true, actions = actions)
}

/** What a reader can do about an uncertain receipt. Neither action sends anything to a model. */
internal class ReceiptActions(val check: (ModelReceipt) -> Unit, val resolve: (ModelReceipt, Boolean) -> Unit, val busy: String? = null)

/** Keep request state separate from billing. No disclosure or refresh dispatches another request. */
@Composable
internal fun ActivityRows(receipts: List<ModelReceipt>, reviewing: Boolean = false, actions: ReceiptActions? = null) {
    val c = wp.colors
    val mixed = receipts.any { it.destination != "local" }
    for ((index, r) in receipts.withIndex()) key(r.id) {
        if (index > 0 || reviewing) Box(Modifier.fillMaxWidth().padding(start = 48.dp).height(1.dp).background(c.hairline))
        val (icon, tint) = when (r.state) {
            "completed" -> WpIcons.circleCheck to c.position
            "started" -> WpIcons.history to c.position
            "sources" -> WpIcons.bookOpen to c.text2
            "cancelled", "refused" -> WpIcons.x to c.text3
            "failed" -> WpIcons.circleAlert to c.error
            else -> WpIcons.circleQuestionMark to c.text1
        }
        Column(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 13.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
            Row(Modifier.fillMaxWidth().semantics(mergeDescendants = true) {},
                horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                WpIconView(icon, 20f, tint)
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween,
                        verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        WpText(taskName(r.task), 16f, c.text1, Modifier.padding(end = 8.dp), weight = FontWeight.Medium)
                        WpText(if (r.destination == "openai") r.planTime() else startedAgo(r.time), 14f, c.text3)
                    }
                    WpText(r.receiptLine(mixed && !reviewing), 14f, c.text2, lineHeight = 1.32f)
                    comparisonLink(r, receipts)?.let { WpText(it, 14f, c.text2, lineHeight = 1.32f) }
                    if (r.uncertain && actions != null) WpText(stringResource(Res.string.options_uncertain), 14f, c.text1, lineHeight = 1.32f)
                }
            }
            if (actions != null && (r.uncertain || r.resolution == "not_charged")) Row(Modifier.padding(start = 32.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                val busy = actions.busy == r.id
                if (r.uncertain) {
                    WpButton(stringResource(if (busy) Res.string.options_checking else Res.string.options_check_again), { actions.check(r) }, kind = ButtonKind.SECONDARY,
                        compact = true, enabled = !busy)
                    WpButton(stringResource(Res.string.options_receipt_mark_not_charged), { actions.resolve(r, true) }, kind = ButtonKind.SECONDARY,
                        compact = true, enabled = !busy)
                } else WpButton(stringResource(Res.string.options_receipt_undo), { actions.resolve(r, false) }, kind = ButtonKind.SECONDARY, compact = true, enabled = !busy)
            }
        }
    }
}
