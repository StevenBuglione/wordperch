package wordperch.ui.screens

import kotlinx.coroutines.FlowPreview

import androidx.compose.foundation.lazy.itemsIndexed

import androidx.compose.ui.focus.focusRequester

import androidx.compose.ui.focus.FocusRequester

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.launch
import wordperch.client.DisplayBook
import wordperch.client.DisplayHome
import wordperch.client.Shelf
import wordperch.client.ShelfBook
import wordperch.ui.kit.ButtonKind
import wordperch.ui.kit.CoverSize
import wordperch.ui.kit.StateAction
import wordperch.ui.kit.WpButton
import wordperch.ui.kit.WpCard
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.WpField
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpLargeTitle
import wordperch.ui.kit.WpProgress
import wordperch.ui.kit.WpSkeleton
import wordperch.ui.kit.WpStateBlock
import wordperch.ui.kit.WpText
import wordperch.ui.kit.wp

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
        else -> Problem(WpIcons.circleAlert, "Can't load this", failed.message, modifier, StateAction("Try again", retry, WpIcons.refreshCw))
    }
}

/** Placeholder rows while a page loads; they appear only after 300 ms, so a quick answer never flashes them. */
@Composable
fun Skeletons(count: Int = 6) {
    if (!afterAMoment()) return
    Column(Modifier.fillMaxWidth()) { repeat(count) { WpSkeleton() } }
}

/** False for the first 300 ms after this enters the screen, then true. */
@Composable
internal fun afterAMoment(): Boolean {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { kotlinx.coroutines.delay(300); shown = true }
    return shown
}

@Composable
private fun SectionTitle(text: String) {
    WpText(text, wp.sizes.typeEchoSize, wp.colors.text1, Modifier.semantics { heading() }, weight = FontWeight.SemiBold)
}
