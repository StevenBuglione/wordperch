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
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.options_consent_allow
import wordperch.ui.screens.resources.options_consent_disable
import wordperch.ui.screens.resources.options_consent_given
import wordperch.ui.screens.resources.options_consent_leaves
import wordperch.ui.screens.resources.options_consent_leaves_title
import wordperch.ui.screens.resources.options_consent_limit_title
import wordperch.ui.screens.resources.options_consent_metered
import wordperch.ui.screens.resources.options_consent_new
import wordperch.ui.screens.resources.options_consent_no_cost
import wordperch.ui.screens.resources.options_consent_not_now
import wordperch.ui.screens.resources.options_consent_open_limits
import wordperch.ui.screens.resources.options_consent_pay
import wordperch.ui.screens.resources.options_consent_per_day
import wordperch.ui.screens.resources.options_consent_per_request
import wordperch.ui.screens.resources.options_consent_reserve
import wordperch.ui.screens.resources.options_consent_save
import wordperch.ui.screens.resources.options_consent_spending
import wordperch.ui.screens.resources.options_consent_stop
import wordperch.ui.screens.resources.options_consent_title
import wordperch.ui.screens.resources.options_manage_keys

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
    val company = terms.label.removeSuffix(" API") // i18n-ignore: the provider's product name
    WpSheet(stringResource(if (given == null) Res.string.options_consent_title else Res.string.options_consent_spending, terms.label),
        modifier, onDismiss = onDismiss) {
        Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                if (brand != null) Brand(brand)
                WpText(stringResource(when {
                    given == null -> Res.string.options_consent_new
                    metered -> Res.string.options_consent_metered
                    else -> Res.string.options_consent_given
                }),
                    15f, c.text2, Modifier.weight(1f), lineHeight = 1.36f)
            }
            Fact(stringResource(Res.string.options_consent_leaves_title),
                stringResource(Res.string.options_consent_leaves, terms.recipients.joinToString(), terms.dataHandling))
            Fact(stringResource(Res.string.options_consent_pay), terms.cost)
            if (metered) {
                Bound(stringResource(Res.string.options_consent_per_request), tasks, perTask, terms.currency) { perTask = it; if (daily < it) daily = days.first { d -> d >= it } }
                Bound(stringResource(Res.string.options_consent_per_day), days, daily, terms.currency) { daily = it; if (perTask > it) perTask = tasks.last { t -> t <= it } }
                WpText(stringResource(Res.string.options_consent_reserve), 13f, c.text3, lineHeight = 1.38f)
            } else {
                Fact(stringResource(Res.string.options_consent_limit_title), stringResource(Res.string.options_consent_no_cost, company))
                terms.limitsPage?.let { page -> WpButton(stringResource(Res.string.options_consent_open_limits), { openUrl(page) }, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY) }
            }
            message?.let { WpText(it, 14f, c.text1, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.36f) }
            if (given == null || metered) WpButton(if (given == null) stringResource(Res.string.options_consent_allow, company)
                else stringResource(Res.string.options_consent_save),
                { onAccept(if (metered) ConsentChange(perTask, daily, given?.revision) else ConsentChange(revision = given?.revision)) },
                Modifier.fillMaxWidth(), enabled = !busy && (!metered || bounds.valid) && changed)
            if (given == null) WpButton(stringResource(Res.string.options_consent_not_now), onDismiss, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
            else WpButton(stringResource(Res.string.options_consent_stop, company), onWithdraw, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY, enabled = !busy)
            WpButton(stringResource(Res.string.options_manage_keys), { openUrl(terms.keysPage) }, Modifier.fillMaxWidth(), kind = ButtonKind.DIMMED)
            WpText(stringResource(Res.string.options_consent_disable, company), 13f, c.text3, lineHeight = 1.38f)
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
