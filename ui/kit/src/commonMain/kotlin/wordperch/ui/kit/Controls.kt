package wordperch.ui.kit

import org.jetbrains.compose.resources.stringResource
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.kit_selected
import wordperch.ui.kit.resources.kit_not_selected
import wordperch.ui.kit.resources.kit_on
import wordperch.ui.kit.resources.kit_off
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.spring
import androidx.compose.foundation.Canvas
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.LayoutDirection
import wordperch.ui.tokens.Motion
import androidx.compose.runtime.remember
import androidx.compose.foundation.focusGroup
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

enum class ButtonKind { PRIMARY, SECONDARY, DIMMED }

/**
 * Kit "Button". On TV the focused button turns primary whatever its kind, as on tvOS; elsewhere
 * the kind alone sets the fill.
 */
@Composable
fun WpButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: ButtonKind = ButtonKind.PRIMARY,
    icon: WpIcon? = null,
    enabled: Boolean = true,
    /** Casts a shadow, for a primary action over artwork. */
    lifted: Boolean = false,
    /** Tighter padding, for a secondary action beside a wide one. */
    compact: Boolean = false,
) {
    val m = wp.metrics
    val c = wp.colors
    val i = rememberInteraction()
    val lit = if (wp.isTv) i.focused else kind == ButtonKind.PRIMARY
    val fill = if (lit) c.primary else c.control
    val ink = when {
        lit -> c.textOnPrimary
        kind == ButtonKind.DIMMED -> c.text3
        else -> c.text1
    }
    val shape = RoundedCornerShape(wp.sizes.controlRadius.dp)
    Row(
        modifier = modifier
            .wpTap(i, onClick, enabled = enabled)
            .height(m.buttonHeight.dp)
            .then(if (lifted) Modifier.shadow(if (wp.isTv) 24.dp else 16.dp, shape, ambientColor = Color.Black, spotColor = Color.Black) else Modifier)
            .clip(shape)
            .background(fill)
            .focusEdge(i, shape, onPrimary = lit)
            .padding(horizontal = (if (compact) m.buttonPadX * 0.72f else if (wp.isTv) 40f else m.buttonPadX + 1f).dp),
        horizontalArrangement = Arrangement.spacedBy((if (compact) 6f else m.buttonGap).dp, Alignment.CenterHorizontally),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (icon != null) WpIconView(icon, m.buttonIcon, ink)
        WpText(label, if (compact && wp.isPhone) 15f else wp.sizes.typeLabelSize, ink, weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** A round icon-only button, used for the mic, back and close controls. */
@Composable
fun WpIconButton(icon: WpIcon, label: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    val i = rememberInteraction()
    val c = wp.colors
    val lit = wp.isTv && i.focused
    Box(
        modifier = modifier
            .semantics { contentDescription = label }
            .wpTap(i, onClick)
            .size(wp.sizes.controlHeight.dp)
            .clip(CircleShape)
            .background(if (lit) c.primary else c.control),
        contentAlignment = Alignment.Center,
    ) { WpIconView(icon, wp.metrics.buttonIcon, if (lit) c.textOnPrimary else c.text1) }
}

/**
 * A ring marks keyboard focus on controls whose fill does not change. TV's focus is the white fill alone, unless
 * Accessibility asks for a bold ring, which is thicker and shows everywhere.
 */
@Composable
internal fun Modifier.focusEdge(i: Interaction, shape: androidx.compose.ui.graphics.Shape, onPrimary: Boolean): Modifier {
    if (!i.focused || (wp.isTv && !wp.a11y.boldRing)) return this
    val width = if (!wp.a11y.boldRing) 2.dp else if (wp.isTv) 5.dp else 4.dp
    val edge = border(width, wp.colors.focusRing, shape)
    // Primary and focusRing have the same color in every theme. Separate the
    // ring from the fill without changing layout, hit targets or TV focus motion.
    return if (onPrimary) edge.border(width + 2.dp, wp.colors.textOnPrimary, shape) else edge
}

/** A count with thousands grouped, as the prototype writes it: 4,881. */
fun grouped(n: Int): String = n.toString().reversed().chunked(3).joinToString(",").reversed()

/** Kit "Chip": a filter with an optional count. */
@Composable
fun WpChip(
    label: String, selected: Boolean, onClick: () -> Unit, modifier: Modifier = Modifier, count: Int? = null,
    /** Off TV, tap a full 48 dp tall area around the chip, for a row that scrolls or wraps tightly and so would cut it short. */
    fullTouch: Boolean = false,
) {
    val m = wp.metrics
    val c = wp.colors
    val i = rememberInteraction()
    val lit = wp.isTv && i.focused
    val shape = RoundedCornerShape(m.chipRadius.dp)
    val state = stringResource(if (selected) Res.string.kit_selected else Res.string.kit_not_selected)
    if (fullTouch && !wp.isTv) {
        Box(modifier.semantics { stateDescription = state }
            .wpTap(i, onClick, role = Role.Tab).heightIn(min = 48.dp), contentAlignment = Alignment.Center) {
            ChipFace(label, selected, count, Modifier, i, lit, shape)
        }
        return
    }
    ChipFace(label, selected, count, modifier.semantics { stateDescription = state }
        .wpTap(i, onClick, role = Role.Tab), i, lit, shape)
}

@Composable
private fun ChipFace(label: String, selected: Boolean, count: Int?, modifier: Modifier, i: Interaction, lit: Boolean,
    shape: RoundedCornerShape) {
    val m = wp.metrics
    val c = wp.colors
    Row(
        modifier = modifier
            .height(m.chipHeight.dp)
            .clip(shape)
            .background(if (lit) c.primary else if (selected) c.selected else c.fill2)
            .focusEdge(i, shape, onPrimary = lit)
            // The phone prototype's chips are tighter than the kit's, so all four library views fit.
            .padding(horizontal = (if (wp.isPhone) 14f else m.chipPadX).dp),
        horizontalArrangement = Arrangement.spacedBy((if (wp.isPhone) 6f else m.chipGap).dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        val ink = if (lit) c.textOnPrimary else if (selected) c.text1 else c.text2
        // The prototype sets every chip semibold at 15 pt off TV; only the ink marks the selected one.
        val size = if (wp.isTv) wp.sizes.typeLabelSize else 15f
        WpText(label, size, ink, weight = FontWeight.SemiBold, maxLines = 1)
        if (count != null) WpText(grouped(count), size, if (lit) c.textOnPrimary else c.text3, maxLines = 1)
    }
}

/** A label in a chip's shape that does nothing when touched, such as a plugin's tags. */
@Composable
fun WpTag(label: String, modifier: Modifier = Modifier) {
    val m = wp.metrics
    val c = wp.colors
    Box(modifier.height(m.chipHeight.dp).clip(RoundedCornerShape(m.chipRadius.dp)).background(c.fill2)
        .padding(horizontal = (if (wp.isPhone) 14f else m.chipPadX).dp), contentAlignment = Alignment.Center) {
        WpText(label, if (wp.isTv) wp.sizes.typeLabelSize else 15f, c.text2, weight = FontWeight.Medium, maxLines = 1)
    }
}

/**
 * Kit "Switch". TV has no switch: the row shows the value as text and toggles on select, as in
 * tvOS Settings.
 */
@Composable
fun WpSwitch(checked: Boolean, modifier: Modifier = Modifier) {
    val c = wp.colors
    if (wp.isTv) {
        WpText(stringResource(if (checked) Res.string.kit_on else Res.string.kit_off), wp.sizes.typeLabelSize, c.text2, modifier)
        return
    }
    val m = wp.metrics
    val inset = (m.switchHeight - m.switchKnob) / 2
    Box(
        modifier = modifier
            .width(m.switchWidth.dp)
            .height(m.switchHeight.dp)
            .clip(CircleShape)
            .background(if (checked) c.primary else c.control)
            .padding(inset.dp),
        contentAlignment = if (checked) Alignment.CenterEnd else Alignment.CenterStart,
    ) {
        Box(Modifier.size(m.switchKnob.dp).clip(CircleShape).background(if (checked) c.textOnPrimary else c.text1))
    }
}

/**
 * Kit "Segmented": one choice among a few. Each segment keeps its full padding when there is room; in a
 * narrow column the padding tightens so every label stays whole rather than the last one being cut.
 */
@Composable
fun WpSegmented(options: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    if (options.isEmpty()) return
    val m = wp.metrics
    val c = wp.colors
    // A remote or keyboard moving onto the control lands on the chosen option, not just the nearest one.
    val requesters = remember(options.size) { List(options.size) { androidx.compose.ui.focus.FocusRequester() } }
    val segment: @Composable (Int, String, Dp) -> Unit = { index, option, padX ->
        val i = rememberInteraction()
        val on = index == selected
        val lit = wp.isTv && i.focused
        val state = stringResource(if (on) Res.string.kit_selected else Res.string.kit_not_selected)
        Box(
            modifier = Modifier
                .focusRequester(requesters[index])
                .semantics { stateDescription = state }
                .wpTap(i, { onSelect(index) }, role = Role.Tab)
                .height(m.segmentHeight.dp)
                .clip(RoundedCornerShape(m.segmentRadius.dp))
                .background(if (lit) c.primary else if (i.hovered) c.fill1 else Color.Transparent)
                .padding(horizontal = padX),
            contentAlignment = Alignment.Center,
        ) {
            WpText(
                option, wp.sizes.typeLabelSize, if (lit) c.textOnPrimary else if (on) c.text1 else c.text3,
                weight = if (on) FontWeight.SemiBold else FontWeight.Medium, maxLines = 1,
            )
        }
    }
    SubcomposeLayout(
        modifier
            .focusProperties { onEnter = { requesters.getOrNull(selected)?.requestFocus() } }
            .focusGroup()
            .height(m.segmentedHeight.dp)
            .clip(RoundedCornerShape(m.segmentedRadius.dp))
            .background(c.fill2)
            .padding(m.segmentedInset.dp),
    ) { constraints ->
        val gap = 4.dp.roundToPx()
        // Labels at their widest (selected weight), to know how much room the padding has.
        val labels = subcompose("labels") {
            options.forEach { WpText(it, wp.sizes.typeLabelSize, c.text1, weight = FontWeight.SemiBold, maxLines = 1) }
        }.map { it.measure(Constraints()).width }
        val full = m.segmentPadX.dp.roundToPx()
        val gaps = gap * (options.size - 1)
        val width = (labels.sum() + full * 2 * options.size + gaps).coerceIn(constraints.minWidth, constraints.maxWidth)
        val available = (width - gaps).coerceAtLeast(0)
        val equal = available / options.size >= labels.max() + 4.dp.roundToPx()
        val spare = (available - labels.sum()).coerceAtLeast(0)
        val widths = IntArray(options.size) { i ->
            when {
                equal -> available / options.size
                spare > 0 -> labels[i] + spare / options.size
                else -> (available.toLong() * labels[i] / labels.sum().coerceAtLeast(1)).toInt()
            }
        }
        widths[widths.lastIndex] += available - widths.sum()
        val padX = (spare / (2 * options.size)).coerceAtMost(full)
        val placeables = subcompose("segments") {
            options.forEachIndexed { index, option ->
                val pad = minOf(padX, ((widths[index] - labels[index]) / 2).coerceAtLeast(0))
                segment(index, option, pad.toDp())
            }
        }.mapIndexed { i, part ->
            part.measure(Constraints(minWidth = widths[i], maxWidth = widths[i], maxHeight = constraints.maxHeight))
        }
        val height = constraints.maxHeight.takeIf { constraints.hasBoundedHeight } ?: placeables.maxOf { it.height }
        val selection = selected.takeIf { it in options.indices }?.let { index ->
            val target = widths.take(index).sum() + gap * index
            subcompose("selection") {
                val spec = if (wp.reduceMotion) snap<Float>() else spring(Motion.SETTLE, Motion.SELECTION)
                val left = animateFloatAsState(target.toFloat(), spec)
                val span = animateFloatAsState(widths[index].toFloat(), spec)
                Canvas(Modifier) {
                    val x = if (layoutDirection == LayoutDirection.Ltr) left.value else size.width - left.value - span.value
                    drawRoundRect(c.selected, Offset(x, 0f), Size(span.value, size.height), CornerRadius(size.height / 2f))
                }
            }.single().measure(Constraints.fixed(width, height))
        }
        layout(width, height) {
            selection?.place(0, 0)
            var x = 0
            placeables.forEach { it.placeRelative(x, (height - it.height) / 2); x += it.width + gap }
        }
    }
}
