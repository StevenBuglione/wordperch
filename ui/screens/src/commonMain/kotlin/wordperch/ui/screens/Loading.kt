package wordperch.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpSkeleton
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.app_cant_load
import wordperch.ui.screens.resources.app_cant_reach_server
import wordperch.ui.screens.resources.app_change_server
import wordperch.ui.screens.resources.app_host_did_not_answer
import wordperch.ui.screens.resources.app_loading
import wordperch.ui.screens.resources.app_sign_in
import wordperch.ui.screens.resources.app_sign_in_again
import wordperch.ui.screens.resources.app_try_again
import wordperch.ui.screens.i18n.stringResource

/** The standard failure block with a retry, or a sign-in step when the session ended. */
@Composable
fun Failed(model: AppModel, failed: Load.Failed, retry: () -> Unit, modifier: Modifier = Modifier) {
    when {
        failed.signedOut -> Problem(WpIcons.lock, stringResource(Res.string.app_sign_in_again), failed.message, modifier,
            StateAction(stringResource(Res.string.app_sign_in), { model.signOut() }))
        failed.unreachable -> {
            val host = model.server?.substringAfter("://")?.substringBefore('/')
            Problem(
                WpIcons.serverOff, stringResource(Res.string.app_cant_reach_server),
                if (host != null) stringResource(Res.string.app_host_did_not_answer, host, failed.message) else failed.message,
                modifier,
                StateAction(stringResource(Res.string.app_try_again), retry, WpIcons.refreshCw),
                // A paired TV belongs to its server; only a reader's device can switch.
                if (model.isTv) null else StateAction(stringResource(Res.string.app_change_server), { model.forgetServer() }),
            )
        }
        failed.book != null -> Problem(WpIcons.circleAlert, failed.book.title, failed.message, modifier)
        else -> Problem(WpIcons.circleAlert, stringResource(Res.string.app_cant_load), failed.message, modifier,
            StateAction(stringResource(Res.string.app_try_again), retry, WpIcons.refreshCw))
    }
}

/** Placeholder rows while a page loads; they appear only after 300 ms, so a quick answer never flashes them. */
@Composable
fun Skeletons(count: Int = 6, label: String? = null) {
    if (!afterAMoment()) return
    val announced = label ?: stringResource(Res.string.app_loading)
    // Placeholders say what's happening to a screen reader, once, instead of nothing (#31).
    Column(Modifier.fillMaxWidth().clearAndSetSemantics {
        contentDescription = announced
        liveRegion = androidx.compose.ui.semantics.LiveRegionMode.Polite
    }) { repeat(count) { WpSkeleton() } }
}

/** False for the first 300 ms after this enters the screen, then true. */
@Composable
internal fun afterAMoment(): Boolean {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { kotlinx.coroutines.delay(300); shown = true }
    return shown
}
