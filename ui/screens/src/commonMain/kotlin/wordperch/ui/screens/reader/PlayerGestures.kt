package wordperch.ui.screens.reader

import androidx.compose.animation.core.*
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.awaitHorizontalTouchSlopOrCancellation
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import wordperch.ui.kit.*
import wordperch.ui.screens.AppModel
import wordperch.ui.tokens.Motion
import kotlin.math.roundToInt
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.i18n.UiLocale
import wordperch.ui.screens.i18n.Words
import wordperch.ui.screens.i18n.number
import wordperch.ui.screens.i18n.tr
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_gestures_canceled
import wordperch.ui.screens.resources.reader_gestures_original_position
import wordperch.ui.screens.resources.reader_gestures_playback_speed
import wordperch.ui.screens.resources.reader_gestures_reading_position
import wordperch.ui.screens.resources.reader_gestures_show_progress
import wordperch.ui.screens.resources.reader_gestures_release_to_jump
import wordperch.ui.screens.resources.reader_gestures_release_to_keep
import wordperch.ui.screens.resources.reader_gestures_remote_hint
import wordperch.ui.screens.resources.reader_gestures_slide_to_cancel
import wordperch.ui.screens.resources.reader_percent

/** The timeline describes its own unit. Page seeks by chapter, Focus by text, Listen by time. */
internal class SeekTarget(
    val label: (Float) -> String,
    val move: (Float) -> Unit,
    val step: Float = 0.025f,
    val preview: (Float?) -> Unit = {},
) {
    fun advance(from: Float, direction: Int) = (from + direction * step).coerceIn(0f, 1f)
}

/** Prefixes are in source units (characters or words). Blank paragraphs have no hit area. */
internal class ReadingAxis(lengths: List<Int>) {
    private val edges = lengths.runningFold(0) { sum, n -> sum + n.coerceAtLeast(0) }
    val total = edges.last()
    fun fraction(index: Int, offset: Int): Float {
        if (total == 0) return 0f
        val i = index.coerceIn(edges.indices)
        val end = edges.getOrElse(i + 1) { total }
        return (edges[i] + offset.coerceIn(0, end - edges[i])).toFloat() / total
    }
    fun locate(fraction: Float): Pair<Int, Int>? {
        if (total == 0) return null
        val position = (fraction.coerceIn(0f, 1f) * total).toInt().coerceIn(0, total - 1)
        var lo = 0
        var hi = edges.lastIndex
        while (lo + 1 < hi) {
            val mid = (hi + lo) / 2
            if (edges[mid] <= position) lo = mid else hi = mid
        }
        return lo to position - edges[lo]
    }
}

internal fun percent(value: Float) = tr(Res.string.reader_percent, (Words.locale ?: UiLocale("en")).number((value.coerceIn(0f, 1f) * 100).roundToInt()))

internal class PaceSteps(val labels: List<String>, val index: Int, val select: (Int) -> Unit)

/** Use the same value range as Settings. A drag previews the candidate and releases once. */
@Composable
internal fun PaceChip(steps: PaceSteps) {
    val c = wp.colors
    val active by rememberUpdatedState(steps)
    val i = rememberInteraction()
    var candidate by remember { mutableStateOf<Int?>(null) }
    val selected = candidate ?: steps.index
    val large = candidate != null
    val lift by animateFloatAsState(if (large) 1f else 0f, if (wp.reduceMotion) snap() else spring(Motion.SETTLE, Motion.SELECTION))
    Box(Modifier.height(if (wp.isPhone) 46.dp else 52.dp)
        .graphicsLayer { scaleX = 1f + 0.09f * lift; scaleY = scaleX; translationY = -4.dp.toPx() * lift }
        .background(if (large || i.focused) c.primary else if (i.hovered) c.selected else Color.Transparent, CircleShape)
        .semantics {
            contentDescription = tr(Res.string.reader_gestures_playback_speed)
            stateDescription = steps.labels[selected]
            progressBarRangeInfo = ProgressBarRangeInfo(selected.toFloat(), 0f..steps.labels.lastIndex.toFloat(), (steps.labels.size - 2).coerceAtLeast(0))
            setProgress { steps.select(it.roundToInt().coerceIn(steps.labels.indices)); true }
        }
        .pointerInput(steps.labels.size) {
            var dy = 0f
            var initial = 0
            detectVerticalDragGestures(
                onDragStart = { dy = 0f; initial = active.index; candidate = initial },
                onDragCancel = { candidate = null },
                onDragEnd = { candidate?.let(active.select); candidate = null },
            ) { change, delta ->
                change.consume()
                dy += delta
                candidate = (initial - (dy / 32.dp.toPx()).roundToInt()).coerceIn(active.labels.indices)
            }
        }
        .wpTap(i, { steps.select((steps.index + 1) % steps.labels.size) })
        .padding(horizontal = 6.dp), contentAlignment = Alignment.Center) {
        WpText(steps.labels[selected], if (wp.isPhone) 14f else 16f, if (large || i.focused) c.textOnPrimary else c.text1,
            weight = FontWeight.SemiBold, maxLines = 1)
    }
}

/** Apply after padding, around the row of individual, independently focusable tabs. */
@Composable
internal fun Modifier.slideSelection(count: Int, highlight: (Int?) -> Unit, commit: (Int) -> Unit): Modifier {
    val select by rememberUpdatedState(commit)
    val show by rememberUpdatedState(highlight)
    val rtl = androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
    return pointerInput(count, rtl) {
        var index: Int? = null
        fun update(x: Float) {
            val pos = (x / size.width.coerceAtLeast(1) * count).toInt().coerceIn(0, count - 1)
            index = if (rtl) count - 1 - pos else pos
            show(index)
        }
        detectHorizontalDragGestures(
            onDragStart = { update(it.x) },
            onDragCancel = { show(null) },
            onDragEnd = { index?.let(select); show(null) },
        ) { change, _ -> change.consume(); update(change.position.x) }
    }
}

/**
 * A dragged position is local until release. Pull away from the timeline to cancel. A tap shows the
 * chapter's and the book's progress instead of jumping, so the line carries no numbers of its own (#73).
 */
@Composable
internal fun TouchTimeline(
    model: AppModel, fraction: Float, ticks: List<Float>, target: SeekTarget?,
    /** The one label beside the line, if any: the optional chapter progress or a state such as the sleep timer. */
    label: String?,
    /** What a screen reader hears for the line: the chapter's share and time left. */
    spoken: String?,
    onTap: () -> Unit,
    onPreview: (Boolean) -> Unit,
) {
    val tap by rememberUpdatedState(onTap)
    val c = wp.colors
    val still = wp.reduceMotion
    var drag by remember { mutableStateOf<Float?>(null) }
    var cancelled by remember { mutableStateOf(false) }
    var aborted by remember { mutableStateOf(false) }
    val current by rememberUpdatedState(target)
    val preview by rememberUpdatedState(onPreview)
    val shown = ((if (cancelled) null else drag) ?: fraction).coerceIn(0f, 1f)
    val busy = drag != null
    val rtl = androidx.compose.ui.platform.LocalLayoutDirection.current == androidx.compose.ui.unit.LayoutDirection.Rtl
    fun fractionAt(x: Float, width: Int): Float {
        val f = (x / width.coerceAtLeast(1)).coerceIn(0f, 1f)
        return if (rtl) 1f - f else f
    }
    if (busy) DisposableEffect(model) {
        // Keep progress conflicts and playback shortcuts away from an uncommitted position.
        val abort: () -> Boolean = {
            aborted = true
            cancelled = true
            current?.preview?.invoke(null)
            true
        }
        model.closeOverlay = abort
        onDispose {
            if (model.closeOverlay === abort) model.closeOverlay = null
            current?.preview?.invoke(null)
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth().height(46.dp).zIndex(2f).semantics {
        contentDescription = tr(Res.string.reader_gestures_reading_position)
        progressBarRangeInfo = ProgressBarRangeInfo(shown, 0f..1f)
        if (target != null) {
            stateDescription = target.label(shown)
            setProgress { target.move(it.coerceIn(0f, 1f)); true }
        } else spoken?.let { stateDescription = it }
        onClick(tr(Res.string.reader_gestures_show_progress)) { tap(); true }
    }.pointerInput(Unit) { detectTapGestures { tap() } }.then(if (target == null) Modifier else Modifier
        .pointerInput(rtl) {
            fun update(p: androidx.compose.ui.geometry.Offset) {
                cancelled = aborted || p.y < -84.dp.toPx() || p.y > size.height + 64.dp.toPx()
                drag = fractionAt(p.x, size.width)
                current?.preview?.invoke(if (cancelled) null else drag)
            }
            fun finish(commit: Boolean) {
                val value = drag
                drag = null
                preview(false)
                current?.preview?.invoke(null)
                if (commit && !cancelled && value != null) current?.move(value)
                cancelled = false
            }
            // Leave vertical starts to the whole bar. After horizontal intent is clear, keep
            // tracking both axes so moving off the rail cancels even with no further horizontal motion.
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                val start = awaitHorizontalTouchSlopOrCancellation(down.id) { point, _ ->
                    val delta = point.position - down.position
                    if (kotlin.math.abs(delta.x) >= kotlin.math.abs(delta.y)) point.consume()
                } ?: return@awaitEachGesture
                aborted = false
                preview(true)
                update(start.position)
                var commit = false
                try {
                    commit = drag(start.id) { change -> change.consume(); update(change.position) }
                } finally {
                    finish(commit)
                }
            }
        }
    )) {
        val width = maxWidth
        val emphasis by animateFloatAsState(if (busy && !cancelled) 1f else 0f, if (still) snap() else spring(Motion.RESPONSIVE, Motion.SELECTION))
        val thick = (4f + emphasis * 6f).dp
        Box(Modifier.align(Alignment.CenterStart).fillMaxWidth().height(thick).clip(CircleShape).background(c.text1.copy(alpha = 0.23f))) {
            Box(Modifier.fillMaxWidth(shown).height(thick).background(c.text1))
            if (ticks.size <= 28) for (t in ticks) if (t in 0.002f..0.998f)
                Box(Modifier.offset(x = width * t).width(1.dp).fillMaxHeight().background(c.canvas.copy(alpha = 0.55f)))
        }
        if (target != null) {
            if (busy) {
                val label = if (cancelled) stringResource(Res.string.reader_gestures_canceled) else target.label(shown)
                val bubble = minOf(width, if (label.length > 10) 152.dp else 108.dp)
                Box(Modifier.align(Alignment.CenterStart)
                    .offset(x = (width * shown - bubble / 2).coerceIn(0.dp, width - bubble), y = (-42).dp)
                    .width(bubble).height(42.dp).clip(CircleShape).background(c.primary), contentAlignment = Alignment.Center) {
                    WpText(label, 15f, c.textOnPrimary, weight = FontWeight.SemiBold, maxLines = 1)
                }
            }
        }
    }
    when {
        !busy -> ProgressLabel(label)
        cancelled -> PositionLabels(stringResource(Res.string.reader_gestures_original_position), stringResource(Res.string.reader_gestures_release_to_keep))
        else -> PositionLabels(stringResource(Res.string.reader_gestures_slide_to_cancel), stringResource(Res.string.reader_gestures_release_to_jump))
    }
}

/** Down from transport enters the time rail. Arrow repeats move the preview, Back cancels, Select applies. */
@Composable
internal fun RemoteTimeline(
    model: AppModel, fraction: Float, target: SeekTarget?, main: FocusRequester, rail: FocusRequester, locked: Boolean,
    /** The one label beside the line, if any: the optional chapter progress, a note or a state such as the sleep timer. */
    label: String?,
    /** Whether the line has focus, which shows the chapter's and the book's progress for a moment (#73). */
    onFocus: (Boolean) -> Unit,
    above: FocusRequester, below: FocusRequester, onPreview: (Boolean) -> Unit,
) {
    val c = wp.colors
    var focused by remember { mutableStateOf(false) }
    var position by remember { mutableStateOf<Float?>(null) }
    val shown = (position ?: fraction).coerceIn(0f, 1f)
    val close = { position = null; main.requestFocus(); Unit }
    if (focused) DisposableEffect(model) {
        val back: () -> Boolean = { close(); true }
        model.closeOverlay = back
        onDispose { if (model.closeOverlay === back) model.closeOverlay = null }
    }
    val active by rememberUpdatedState(target)
    LaunchedEffect(position) { active?.preview?.invoke(position) }
    DisposableEffect(Unit) { onDispose { active?.preview?.invoke(null) } }
    // Down always reaches the line, to show progress; only a line that can seek takes Left and Right.
    val controls = Modifier.focusRequester(rail)
        .onFocusChanged { value ->
            if (!value.isFocused) position = null
            if (value.isFocused != focused) onFocus(value.isFocused)
            focused = value.isFocused
            if (target != null) onPreview(focused)
        }
        .focusProperties {
            up = above
            down = below
            this.left = FocusRequester.Cancel
            this.right = FocusRequester.Cancel
        }
        .onKeyEvent { event ->
            if (event.type != KeyEventType.KeyDown) return@onKeyEvent false
            when (event.key) {
                Key.DirectionLeft, Key.DirectionRight, Key.MediaRewind, Key.MediaFastForward -> if (target == null) false else {
                    val forward = event.key == Key.DirectionRight || event.key == Key.MediaFastForward
                    position = active?.advance(position ?: fraction, if (forward) 1 else -1)
                    true
                }
                Key.DirectionCenter, Key.Enter, Key.NumPadEnter, Key.MediaPlayPause -> {
                    position?.let { active?.move?.invoke(it) }
                    close()
                    true
                }
                else -> false
            }
        }.focusable(!locked)
    val height by animateDpAsState(if (focused && target != null) 16.dp else 9.dp, if (wp.reduceMotion) snap() else spring(Motion.SETTLE, Motion.SELECTION))
    Column(Modifier.fillMaxWidth().semantics {
        contentDescription = tr(Res.string.reader_gestures_reading_position)
        progressBarRangeInfo = ProgressBarRangeInfo(shown, 0f..1f)
        if (target != null) {
            stateDescription = target.label(shown)
            setProgress { target.move(it.coerceIn(0f, 1f)); true }
        }
    }.then(controls)) {
        BoxWithConstraints(Modifier.fillMaxWidth().height(28.dp), contentAlignment = Alignment.CenterStart) {
            val width = maxWidth
            Box(Modifier.fillMaxWidth().height(height).clip(CircleShape).background(c.text1.copy(alpha = 0.23f))) {
                // A line that can't seek still shows it has focus: its read part lights up.
                Box(Modifier.fillMaxWidth(shown).height(height).background(if (focused && target == null) c.primary else c.text1))
            }
            if (focused && target != null) Box(Modifier.offset(x = (width - 30.dp) * shown).size(30.dp)
                .clip(CircleShape).background(c.primary).border(3.dp, c.canvas, CircleShape))
        }
        Spacer(Modifier.height(8.dp))
        if (focused && target != null) PositionLabels(target.label(shown), stringResource(Res.string.reader_gestures_remote_hint), tv = true)
        else ProgressLabel(label, tv = true)
    }
}
