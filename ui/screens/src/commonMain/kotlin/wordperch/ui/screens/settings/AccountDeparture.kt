package wordperch.ui.screens.settings

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.withTimeoutOrNull
import wordperch.study.providers.*
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel

internal enum class Departure(val title: String, val action: String, val explanation: String) {
    SIGN_OUT("Before you sign out", "Sign out of WordPerch",
        "Signing out of WordPerch leaves your AI accounts unchanged. You can disconnect them here."),
    CHANGE_SERVER("Before you switch servers", "Continue",
        "Your AI connections stay on this device. You may need to return to this server to manage them."),
    DELETE_PROFILE("Before you delete your profile", "Review deletion",
        "Deleting your profile won’t revoke AI access. Disconnect these accounts now or you may lose access to their controls."),
}

internal data class AccountReview(val provider: Provider, val summary: AccountSummary) {
    val slot get() = summary.slot
    val title get() = if (provider == Provider.CHATGPT) "ChatGPT · Account ${slot + 1}" else provider.title
}

/** Read local status only. Bound the whole scan, even when the personal runtime has gone away.
 * Keep only display labels, never model choices or a provider response, in the sheet. */
internal suspend fun PersonalAccounts.reviewBeforeLeaving(): List<AccountReview> {
    if (sampleOnly) return emptyList()
    val slots = Provider.entries.filter { it in supported && it.removal != Removal.NOT_CONNECTED }
        .flatMap { provider -> provider.accountSlots.map { provider to it } }
    val results = mutableListOf<AccountReview>()
    var checked = 0
    val unknown = AccountSummary("Couldn’t check this device", needsReview = true)
    withTimeoutOrNull(3_000L) {
        for ((provider, slot) in slots) {
            val reply = localStatus(provider, slot)
            val summary = when {
                reply.notice in setOf(Notice.CHECK_CHATGPT, Notice.CHECK_KEYS, Notice.LOCAL_ONLY) ->
                    accountOverview(listOf(reply))
                reply.state == AccountState.UNKNOWN || reply.notice in setOf(Notice.FAILED, Notice.BUSY, Notice.UNAVAILABLE) -> unknown
                reply.state == AccountState.SIGNED_OUT -> null
                else -> accountSummary(listOf(reply.state))
            }
            if (summary != null) results += AccountReview(provider, summary.copy(slot = slot))
            checked++
        }
    }
    for ((provider, slot) in slots.drop(checked)) results += AccountReview(provider, unknown.copy(slot = slot))
    return results
}

internal class DepartureReview(
    val departure: Departure, val accounts: PersonalAccounts, private val finish: (DepartureReview) -> Unit,
) {
    var items by mutableStateOf<List<AccountReview>?>(null)
    var selected by mutableStateOf<AccountReview?>(null)
    var opened by mutableStateOf(false)

    fun proceed() = finish(this)

    fun back() {
        items = null
        selected = null
    }
}

@Composable
internal fun DepartureSheet(model: AppModel, review: DepartureReview, sheet: Modifier, close: () -> Unit) {
    val selected = review.selected
    val items = review.items
    val departure = review.departure
    val c = wp.colors
    // An account opened from the list is a page of this sheet: Back returns to the list.
    BackLayer(active = selected != null) { review.back() }
    WpSheet(selected?.title ?: departure.title, sheet) {
        key(selected) {
            Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()),
                verticalArrangement = Arrangement.spacedBy(14.dp)) {
                when {
                    selected != null -> {
                        AccountControls(model, selected.provider, review.accounts, welcome = {},
                            initialSlot = selected.slot, reviewOnly = true)
                    }
                    items == null -> WpText("Checking accounts on this device…", 15f, c.text2,
                        Modifier.semantics { liveRegion = LiveRegionMode.Polite })
                    else -> {
                        WpText(if (items.isEmpty()) "No remaining connections or reminders on this device." else departure.explanation,
                            15f, c.text2, Modifier.semantics { liveRegion = LiveRegionMode.Polite }, lineHeight = 1.4f)
                        if (items.isNotEmpty()) {
                            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(c.fill2)) {
                                items.forEachIndexed { index, item ->
                                    AccountRow(index, item.provider, item.title, item.summary.label, item.summary) {
                                        review.selected = item
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        // Keep the way out visible even on a short landscape phone with multiple accounts.
        when {
            selected != null -> WpButton("Back to accounts", review::back, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            items == null -> WpButton("Cancel", close, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
            else -> BoxWithConstraints(Modifier.fillMaxWidth()) {
                if (maxWidth >= 480.dp) {
                    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                        WpButton("Cancel", close, Modifier.weight(1f), kind = ButtonKind.SECONDARY)
                        WpButton(departure.action, review::proceed, Modifier.weight(1.6f))
                    }
                } else {
                    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        WpButton(departure.action, review::proceed, Modifier.fillMaxWidth())
                        WpButton("Cancel", close, Modifier.fillMaxWidth(), kind = ButtonKind.SECONDARY)
                    }
                }
            }
        }
    }
}
