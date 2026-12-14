package wordperch.ui.screens.reader

import androidx.compose.foundation.background
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.sp
import androidx.compose.ui.unit.IntSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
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
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.common_back
import wordperch.ui.screens.resources.reader_more

/** One action on a selected passage: what it says, its icon, and what it does. */
internal class SelectionAction(val label: String, val icon: WpIcon, val run: () -> Unit)

/** How the selection menu lays out at the width and text size it has. */
internal enum class SelectionLayout { ALL, MORE, LIST }

/**
 * Whether every action fits as an icon over its label, as iOS's edit menu draws them; else all but the last with a More
 * button that pages to the rest; else, at the largest text sizes, a list with one action per line. [widest] is the
 * widest label as drawn, [room] the row's inner width, both in the same unit.
 */
internal fun selectionLayout(count: Int, widest: Float, room: Float, pad: Float, more: Float): SelectionLayout = when {
    widest + pad <= room / count -> SelectionLayout.ALL
    count > 2 && widest + pad <= (room - more) / (count - 1) -> SelectionLayout.MORE
    else -> SelectionLayout.LIST
}

/**
 * What a long press on the page offers (#211): Highlight, Note, Ask, Explain and Word, as a strip of glass that floats
 * just above the selected paragraph, or below it when there's no room above, so it never covers the words chosen. Where
 * the paragraph isn't known (a page laid out in columns), it floats above where the reader pressed.
 * Each action is an icon over its label, and the strip never scrolls: where five don't fit, Word waits behind More; at
 * the largest text sizes the actions stack as a list. A tap anywhere else closes it.
 */
@Composable
internal fun SelectionMenu(actions: List<SelectionAction>, passage: androidx.compose.ui.geometry.Rect?, pressAt: Offset, onDismiss: () -> Unit) {
    val c = wp.colors
    val density = LocalDensity.current
    var origin by remember { mutableStateOf(Offset.Zero) }
    var menuSize by remember { mutableStateOf(IntSize.Zero) }
    var paged by remember(actions) { mutableStateOf(false) }
    val measurer = rememberTextMeasurer()
    val labelStyle = TextStyle(fontSize = LABEL.sp, fontFamily = wp.ui, fontWeight = FontWeight.SemiBold)
    BoxWithConstraints(Modifier.fillMaxSize().onGloballyPositioned { origin = it.positionInRoot() }
        .pointerInput(Unit) { detectTapGestures { onDismiss() } }) {
        val room = (maxWidth - 16.dp).coerceAtMost(420.dp)
        val widest = remember(actions, labelStyle, density) {
            actions.maxOfOrNull { measurer.measure(it.label, labelStyle, maxLines = 1).size.width } ?: 0
        }
        val layout = with(density) { selectionLayout(actions.size, widest.toFloat(), (room - 8.dp).toPx(), 6.dp.toPx(), 48.dp.toPx()) }
        val gap = with(density) { 28.dp.toPx() }
        val height = menuSize.height.toFloat().takeIf { it > 0f } ?: with(density) { 60.dp.toPx() }
        val edge = with(density) { 8.dp.toPx() }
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
        }.coerceIn(edge, (heightPx - height - edge).coerceAtLeast(edge))
        val centre = box?.center?.x ?: at.x
        val x = (centre - menuSize.width / 2f).coerceIn(edge, (widthPx - menuSize.width - edge).coerceAtLeast(edge))
        val place = Modifier.offset { IntOffset(x.roundToInt(), y.roundToInt()) }.onSizeChanged { menuSize = it }
        if (layout == SelectionLayout.LIST) {
            Column(place.widthIn(max = room).width(IntrinsicSize.Max).clip(RoundedCornerShape(20.dp)).wpGlass(RoundedCornerShape(20.dp))
                .padding(6.dp)) {
                for (action in actions) ListAction(action, Modifier.fillMaxWidth())
            }
            return@BoxWithConstraints
        }
        val shown = when {
            layout == SelectionLayout.ALL -> actions
            paged -> actions.drop(actions.size - 1)
            else -> actions.take(actions.size - 1)
        }
        val cell = if (layout == SelectionLayout.ALL) (room - 8.dp) / actions.size else (room - 8.dp - 48.dp) / (actions.size - 1)
        Row(place.clip(RoundedCornerShape(22.dp)).wpGlass(RoundedCornerShape(22.dp)).padding(4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            if (layout == SelectionLayout.MORE && paged) PageButton(WpIcons.chevronLeft, stringResource(Res.string.common_back)) { paged = false }
            for (action in shown) StripAction(action, Modifier.width(cell))
            if (layout == SelectionLayout.MORE && !paged) PageButton(WpIcons.ellipsis, stringResource(Res.string.reader_more)) { paged = true }
        }
    }
}

private const val LABEL = 12f

/** One action in the strip: its icon over its label, as iOS's edit menu draws them. */
@Composable
private fun StripAction(action: SelectionAction, modifier: Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Column(modifier.clip(RoundedCornerShape(18.dp))
        .background(if (i.focused || i.hovered || i.pressed) c.selected else Color.Transparent)
        .wpTap(i, action.run, role = Role.Button).semantics(mergeDescendants = true) { contentDescription = action.label }
        .padding(horizontal = 2.dp, vertical = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(4.dp)) {
        WpIconView(action.icon, 20f, c.text1)
        WpText(action.label, LABEL, c.text1, Modifier.clearAndSetSemantics { }, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** More, or Back from the actions behind it. */
@Composable
private fun PageButton(icon: WpIcon, label: String, onClick: () -> Unit) {
    val c = wp.colors
    val i = rememberInteraction()
    Box(Modifier.width(48.dp).height(56.dp).clip(RoundedCornerShape(18.dp))
        .background(if (i.focused || i.hovered || i.pressed) c.selected else Color.Transparent)
        .wpTap(i, onClick, role = Role.Button).semantics { contentDescription = label }, contentAlignment = Alignment.Center) {
        WpIconView(icon, 20f, c.text1)
    }
}

/** One action on its own line, for text too large for the strip. */
@Composable
private fun ListAction(action: SelectionAction, modifier: Modifier) {
    val c = wp.colors
    val i = rememberInteraction()
    Row(modifier.heightIn(min = 48.dp).clip(RoundedCornerShape(14.dp))
        .background(if (i.focused || i.hovered || i.pressed) c.selected else Color.Transparent)
        .wpTap(i, action.run, role = Role.Button).semantics(mergeDescendants = true) { contentDescription = action.label }
        .padding(horizontal = 14.dp, vertical = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
        // The icon grows with the text it sits beside.
        WpIconView(action.icon, 20f * LocalDensity.current.fontScale.coerceIn(1f, 2f), c.text1)
        WpText(action.label, 16f, c.text1, Modifier.clearAndSetSemantics { }, weight = FontWeight.SemiBold)
    }
}

private fun Offset.isSpecified() = x.isFinite() && y.isFinite()
