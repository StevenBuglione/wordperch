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

/** The standard failure block with a retry, or a sign-in step when the session ended. */
@Composable
fun Failed(model: AppModel, failed: Load.Failed, retry: () -> Unit, modifier: Modifier = Modifier) {
    when {
        failed.signedOut -> Problem(WpIcons.lock, "Sign in again", failed.message, modifier, StateAction("Sign in", { model.signOut() }))
        failed.unreachable -> {
            val host = model.server?.substringAfter("://")?.substringBefore('/')
            Problem(
                WpIcons.serverOff, "Can't reach your server",
                if (host != null) "$host didn't answer. ${failed.message}" else failed.message,
                modifier,
                StateAction("Try again", retry, WpIcons.refreshCw),
                // A paired TV belongs to its server; only a reader's device can switch.
                if (model.isTv) null else StateAction("Change server", { model.forgetServer() }),
            )
        }
        failed.book != null -> Problem(WpIcons.circleAlert, failed.book.title, failed.message, modifier)
        else -> Problem(WpIcons.circleAlert, "Can't load this", failed.message, modifier, StateAction("Try again", retry, WpIcons.refreshCw))
    }
}

/** Placeholder rows while a page loads; they appear only after 300 ms, so a quick answer never flashes them. */
@Composable
fun Skeletons(count: Int = 6, label: String = "Loading") {
    if (!afterAMoment()) return
    // Placeholders say what's happening to a screen reader, once, instead of nothing (#31).
    Column(Modifier.fillMaxWidth().clearAndSetSemantics {
        contentDescription = label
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
