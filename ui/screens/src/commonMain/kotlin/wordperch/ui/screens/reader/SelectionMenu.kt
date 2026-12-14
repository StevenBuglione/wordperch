package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.WpIcon
import wordperch.ui.kit.WpIconView
import wordperch.ui.kit.WpIcons
import wordperch.ui.kit.WpText
import wordperch.ui.kit.rememberInteraction
import wordperch.ui.kit.wp
import wordperch.ui.kit.wpGlass
import wordperch.ui.kit.wpTap
import kotlin.math.roundToInt

/** One action on a selected passage: what it says, its icon, and what it does. */
internal class SelectionAction(val label: String, val icon: WpIcon, val run: () -> Unit)

/**
 * What a long press on the page offers (#211): Highlight, Note, Ask, Explain and Word, in one row of glass that floats
 * just above the selected paragraph, or below it when there's no room above, so it never covers the words chosen. Where
 * the paragraph isn't known (a page laid out in columns), it floats above where the reader pressed.
 * A row too wide for the screen scrolls sideways. A tap anywhere else closes it.
 */
@Composable
internal fun SelectionMenu(actions: List<SelectionAction>, passage: androidx.compose.ui.geometry.Rect?, pressAt: Offset, onDismiss: () -> Unit) {
    val c = wp.colors
    val density = LocalDensity.current
    var origin by remember { mutableStateOf(Offset.Zero) }
    var menuWidth by remember { mutableStateOf(0) }
    BoxWithConstraints(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }
        .pointerInput(Unit) { detectTapGestures { onDismiss() } }) {
        val gap = with(density) { 28.dp.toPx() }
        val height = with(density) { 52.dp.toPx() }
        val edge = with(density) { 16.dp.toPx() }
        val widthPx = with(density) { maxWidth.toPx() }
        val heightPx = with(density) { maxHeight.toPx() }
        val gap2 = with(density) { 14.dp.toPx() }
        val top = with(density) { 72.dp.toPx() }
        val at = if (pressAt.isSpecified()) pressAt - origin else Offset(widthPx / 2, heightPx / 2)
        val box = passage?.translate(-origin)
        val y = when {
            box != null && box.top - gap2 - height > top -> box.top - gap2 - height
            box != null && box.bottom + gap2 + height < heightPx - edge -> box.bottom + gap2
            box != null -> at.y - gap - height
            at.y - gap - height > top -> at.y - gap - height
            else -> at.y + gap
        }.coerceIn(edge, heightPx - height - edge)
        val centre = box?.center?.x ?: at.x
        val x = (centre - menuWidth / 2f).coerceIn(edge, (widthPx - menuWidth - edge).coerceAtLeast(edge))
        Row(Modifier.offset { IntOffset(x.roundToInt(), y.roundToInt()) }
            .widthIn(max = maxWidth - 32.dp).onSizeChanged { menuWidth = it.width }
            .clip(CircleShape).wpGlass(CircleShape).padding(5.dp)
            .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.CenterVertically) {
            for (action in actions) {
                val i = rememberInteraction()
                Row(Modifier.height(42.dp).clip(CircleShape)
                    .background(if (i.focused || i.hovered || i.pressed) c.selected else Color.Transparent)
                    .wpTap(i, action.run, role = Role.Button).semantics { contentDescription = action.label }
                    .padding(horizontal = 14.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp), verticalAlignment = Alignment.CenterVertically) {
                    WpIconView(action.icon, 18f, c.text1)
                    WpText(action.label, 15f, c.text1, weight = FontWeight.SemiBold, maxLines = 1)
                }
            }
        }
    }
}

private fun Offset.isSpecified() = x.isFinite() && y.isFinite()
