package wordperch.ui.screens.settings

import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.study.ConsentChange
import wordperch.study.ConsentTerms
import wordperch.study.SpendBounds
import wordperch.study.providers.Provider
import wordperch.study.spendText
import wordperch.ui.kit.*

/** Per-request and per-day choices, in millionths of a dollar. A saved value outside them is added. */
internal val TASK_BOUNDS = listOf(10_000L, 20_000L, 50_000L, 100_000L)
internal val DAY_BOUNDS = listOf(100_000L, 200_000L, 500_000L, 1_000_000L)

private fun choices(preset: List<Long>, current: Long) = (preset + current).distinct().sorted()

/**
 * The one-time consent before WordPerch sends anything through a reader's own key (#17). It names the provider, says
 * the passages leave this server and for where, says who pays, and, where the provider reports a cost per request,
 * sets the spend bounds every request is held to. A provider that reports no cost gets no bound fields: the sheet
 * points to the provider's own limits page instead. With a consent already given it changes the bounds or withdraws
 * the consent. Withdrawing doesn't disable the key at the provider, and the sheet says where the reader does that.
 */
@Composable
internal fun ProviderConsentSheet(
    terms: ConsentTerms,
    busy: Boolean,
    message: String?,
    onAccept: (ConsentChange) -> Unit,
    onWithdraw: () -> Unit,
    onDismiss: () -> Unit,
    openUrl: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = wp.colors
    val given = terms.consent
    val metered = terms.metered
    var perTask by remember(terms) { mutableStateOf(given?.perTask ?: terms.defaults.perTask) }
    var daily by remember(terms) { mutableStateOf(given?.daily ?: terms.defaults.daily) }
    val bounds = SpendBounds(perTask, daily)
    val changed = given == null || metered && (given.perTask != perTask || given.daily != daily)
    val tasks = choices(TASK_BOUNDS, given?.perTask ?: terms.defaults.perTask)
    val days = choices(DAY_BOUNDS, given?.daily ?: terms.defaults.daily)
    val brand = Provider.entries.firstOrNull { it.name.equals(terms.provider, ignoreCase = true) }

    // The company, not the product: "OpenAI", not "OpenAI API".
    val company = terms.label.removeSuffix(" API")
    WpSheet(if (given == null) "Use your ${terms.label} key?" else "${terms.label} spending", modifier, onDismiss = onDismiss) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (brand != null) Brand(brand)
                WpText(when {
                    given == null -> "Nothing is sent until you allow it. You decide this once."
                    metered -> "You allowed this. Change the limits or stop at any time."
                    else -> "You allowed this. You can stop at any time."
                },
                    15f, c.text2, Modifier.weight(1f), lineHeight = 1.36f)
            }
            Fact("Your text leaves this server",
                "Only the passages you ask about leave, for ${terms.recipients.joinToString()}. ${terms.dataHandling}")
            Fact("You pay", terms.cost)
            if (metered) {
                Bound("Most per request", tasks, perTask, terms.currency) { perTask = it; if (daily < it) daily = days.first { d -> d >= it } }
                Bound("Most per day", days, daily, terms.currency) { daily = it; if (perTask > it) perTask = tasks.last { t -> t <= it } }
                WpText("WordPerch reserves the full request limit before sending, and counts a request whose cost isn’t confirmed at that limit. " +
                    "Over the day’s limit, nothing is sent.", 13f, c.text3, lineHeight = 1.38f)
            } else {
                Fact("Spending limit", "$company doesn’t report a cost for each request. " +
                    "Set a spending limit on your $company account’s limits page.")
                terms.limitsPage?.let { page -> WpButton("Open limits page", { openUrl(page) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY) }
            }
            message?.let { WpText(it, 14f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.36f) }
            if (given == null || metered) WpButton(if (given == null) "Allow $company" else "Save limits",
                { onAccept(if (metered) ConsentChange(perTask, daily, given?.revision) else ConsentChange(revision = given?.revision)) },
                Modifier.fillMaxWidth(), enabled = !busy && (!metered || bounds.valid) && changed)
            if (given == null) WpButton("Not now", onDismiss, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
            else WpButton("Stop using $company", onWithdraw, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
            WpButton("Manage keys", { openUrl(terms.keysPage) }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
            WpText("Stopping here, or removing the key from WordPerch, doesn’t disable it at $company. " +
                "Disable or delete it on $company’s keys page.", 13f, c.text3, lineHeight = 1.38f)
        }
    }
}

@Composable
private fun Fact(title: String, body: String) {
    val c = wp.colors
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        WpText(title, 15f, c.text1, weight = FontWeight.SemiBold)
        WpText(body, 14f, c.text2, lineHeight = 1.38f)
    }
}

@Composable
private fun Bound(title: String, options: List<Long>, selected: Long, currency: String, choose: (Long) -> Unit) {
    val c = wp.colors
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        WpText(title, 15f, c.text1, weight = FontWeight.SemiBold)
        WpSegmented(options.map { spendText(it, currency) }, options.indexOf(selected).coerceAtLeast(0), { choose(options[it]) },
            Modifier.fillMaxWidth())
    }
}
