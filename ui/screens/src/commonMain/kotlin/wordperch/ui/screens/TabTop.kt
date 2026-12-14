package wordperch.ui.screens

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.rememberUpdatedState
import wordperch.ui.kit.wp

/**
 * Runs [top] each time the reader taps the tab that's already showing, on its root screen (#103).
 * Only the tab's own screens listen: a screen opened over it doesn't move.
 */
@Composable
internal fun OnTabTop(model: AppModel, top: suspend (still: Boolean) -> Unit) {
    val tab = model.currentTab ?: return
    val still = rememberUpdatedState(wp.reduceMotion)
    val action = rememberUpdatedState(top)
    LaunchedEffect(model, tab) {
        model.tabTops.collect { tapped -> if (tapped == tab && model.stack.size == 1) action.value(still.value) }
    }
}

/** A tab root's scroll, back at its start when the tab is tapped again. Rows across the screen use it too. */
@Composable
internal fun rememberTabScroll(model: AppModel): ScrollState {
    val scroll = rememberScrollState()
    OnTabTop(model) { still -> if (still) scroll.scrollTo(0) else scroll.animateScrollTo(0) }
    return scroll
}

@Composable
internal fun rememberTabList(model: AppModel): LazyListState = rememberLazyListState().also { it.followsTabTop(model) }

@Composable
internal fun rememberTabGrid(model: AppModel): LazyGridState = rememberLazyGridState().also { it.followsTabTop(model) }

@Composable
internal fun LazyListState.followsTabTop(model: AppModel) =
    OnTabTop(model) { still -> if (still) scrollToItem(0) else animateScrollToItem(0) }

@Composable
internal fun LazyGridState.followsTabTop(model: AppModel) =
    OnTabTop(model) { still -> if (still) scrollToItem(0) else animateScrollToItem(0) }
