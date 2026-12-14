package wordperch.ui.screens.reader

import wordperch.ui.tokens.Motion
import androidx.compose.animation.*
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusGroup
import androidx.compose.foundation.gestures.ScrollableState
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.dismiss
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.*
import wordperch.ui.kit.LocalSafeInsets
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_drawer_close

/** A phone's Page tools share one modal surface. Its background reaches the home indicator
 * while the controls respect the safe area. Landscape leaves a live preview beside the panel. */
@Composable
internal fun PageDrawer(
    title: String, open: Boolean, onClose: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val shown = remember { MutableTransitionState(false) }
    shown.targetState = open
    val still = wp.reduceMotion
    val close by rememberUpdatedState(onClose)
    val safe = LocalSafeInsets.current ?: WindowInsets.safeDrawing
    AnimatedVisibility(
        visibleState = shown, modifier = Modifier.fillMaxSize(),
        enter = fadeIn(tween(if (still) Motion.MICRO else Motion.FADE)), exit = fadeOut(tween(if (still) Motion.MICRO else Motion.QUICK)),
    ) {
        val c = wp.colors
        val focus = remember { FocusRequester() }
        // This layer always wins hit testing, including during the closing transition.
        Box(Modifier.fillMaxSize().background(c.scrim.copy(alpha = 0.32f))
            .pointerInput(open) { detectTapGestures { if (open) close() } })
        BoxWithConstraints(Modifier.fillMaxSize().windowInsetsPadding(safe.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))) {
            val wide = maxWidth > maxHeight && maxWidth >= 540.dp
            val shape = if (wide) RoundedCornerShape(26.dp) else RoundedCornerShape(topStart = 28.dp, topEnd = 28.dp)
            val dock = if (wide) Modifier.align(Alignment.CenterEnd).padding(12.dp)
                .width((maxWidth * 0.58f).coerceIn(324.dp, 410.dp)).windowInsetsPadding(safe.only(WindowInsetsSides.Bottom))
            else Modifier.align(Alignment.BottomCenter).fillMaxWidth()
                .heightIn(max = maxHeight * if (maxHeight < 570.dp) 0.91f else 0.78f)
            val motion = if (still) Modifier else Modifier.animateEnterExit(
                enter = slideInVertically(tween(Motion.STANDARD)) { it }, exit = slideOutVertically(tween(Motion.QUICK)) { it },
            )
            Column(
                dock.then(motion)
                    .semantics { paneTitle = title; dismiss { close(); true } }
                    .focusProperties { onExit = { cancelFocusChange() } }.focusGroup()
                    .pullToDismiss { if (open) close() }
                    .clip(shape).background(c.raised).border(1.dp, c.hairline, shape)
                    .windowInsetsPadding(safe.only(WindowInsetsSides.Bottom))
                    .padding(horizontal = 18.dp).padding(bottom = if (wide) 12.dp else 16.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                Box(Modifier.padding(top = 9.dp).size(36.dp, 4.dp).background(c.text4, CircleShape))
                Row(Modifier.fillMaxWidth().padding(top = 2.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically) {
                    WpText(title, 22f, c.text1, Modifier.weight(1f).semantics { heading() }, weight = FontWeight.SemiBold)
                    WpIconButton(WpIcons.x, stringResource(Res.string.reader_drawer_close, title), { if (open) close() }, Modifier.focusRequester(focus).size(44.dp))
                }
                content()
            }
            LaunchedEffect(open) { if (open) focus.requestFocus() }
        }
    }
}

/** The header stays still. Feather only edges where there is more to scroll. */
@Composable
internal fun Modifier.pageScrollEdges(scroll: ScrollableState): Modifier {
    val surface = wp.colors.raised
    return drawWithContent {
        drawContent()
        val edge = minOf(14.dp.toPx(), size.height / 4f)
        if (edge <= 0f) return@drawWithContent
        val clear = surface.copy(alpha = 0f)
        if (scroll.canScrollBackward) drawRect(
            Brush.verticalGradient(listOf(surface, clear), endY = edge), size = Size(size.width, edge))
        if (scroll.canScrollForward) drawRect(
            Brush.verticalGradient(listOf(clear, surface), startY = size.height - edge, endY = size.height),
            topLeft = Offset(0f, size.height - edge), size = Size(size.width, edge))
    }
}
