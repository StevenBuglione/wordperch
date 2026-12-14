package wordperch.ui.kit

import wordperch.ui.tokens.Motion
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs

/** Host Back handles the top sheet, including any unsaved edit guard. */
val LocalSheetDismiss = compositionLocalOf<(() -> Unit)?> { null }

internal fun shouldDismiss(distance: Float, velocity: Float, height: Float): Boolean =
    distance >= 18f && velocity > -420f &&
        (distance >= (height * 0.24f).coerceIn(44f, 108f) || velocity > 820f)

/**
 * Drag in outer coordinates so moving the layer cannot feed back into the next delta.
 * A list owns the gesture until it reaches the top and hands off a downward remainder.
 * Horizontal gestures and children that consume their own drag (speed, sliders) win.
 */
@Composable
fun Modifier.pullToDismiss(onDismiss: (() -> Unit)?): Modifier {
    if (onDismiss == null || wp.isTv) return this
    val close by rememberUpdatedState(onDismiss)
    val reduced = wp.reduceMotion
    val scope = rememberCoroutineScope()
    var offset by remember { mutableFloatStateOf(0f) }
    var settling by remember { mutableStateOf<Job?>(null) }
    var leaving by remember { mutableStateOf(false) }
    var touching by remember { mutableStateOf(false) }
    val nested = remember {
        object : NestedScrollConnection {
            override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
                if (!touching || leaving || source != NestedScrollSource.UserInput || available.y <= 0) return Offset.Zero
                settling?.cancel()
                offset += available.y
                return Offset(0f, available.y)
            }
        }
    }
    return this.nestedScroll(nested).pointerInput(reduced) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            if (leaving) return@awaitEachGesture
            val velocity = VelocityTracker()
            velocity.addPosition(down.uptimeMillis, down.position)
            touching = true
            var active = false
            var tracked = true
            var released = false
            try {
                while (true) {
                    val event = awaitPointerEvent(PointerEventPass.Initial)
                    val point = event.changes.firstOrNull { it.id == down.id } ?: break
                    if (event.changes.size > 1) break
                    velocity.addPosition(point.uptimeMillis, point.position)
                    if (offset > 0 && settling?.isActive != true) active = true
                    if (!point.pressed) {
                        released = true
                        if (active) point.consume()
                        break
                    }
                    if (active) {
                        offset = (offset + point.position.y - point.previousPosition.y).coerceAtLeast(0f)
                        point.consume()
                        continue
                    }
                    val change = awaitPointerEvent(PointerEventPass.Main).changes.firstOrNull { it.id == down.id } ?: break
                    val delta = change.position - down.position
                    if (change.isConsumed) tracked = false
                    if (!tracked || delta.getDistance() < viewConfiguration.touchSlop) continue
                    if (delta.y < abs(delta.x) * 1.25f) {
                        tracked = false
                        touching = false
                        continue
                    }
                    settling?.cancel()
                    active = true
                    offset += (delta.y - viewConfiguration.touchSlop).coerceAtLeast(0f)
                    change.consume()
                }
            } finally {
                touching = false
                if (active || offset > 0 && settling?.isActive != true) {
                    val speed = velocity.calculateVelocity().y / density
                    val height = size.height.toFloat()
                    val dismiss = released && shouldDismiss(offset / density, speed, height / density)
                    leaving = dismiss
                    settling = scope.launch {
                        if (!reduced) {
                            if (dismiss) animate(offset, maxOf(offset, height), animationSpec = tween(Motion.QUICK)) { v, _ -> offset = v }
                            else animate(offset, 0f, animationSpec = spring(Motion.SETTLE, Motion.SELECTION)) { v, _ -> offset = v }
                        }
                        if (dismiss) {
                            close()
                            // Let the parent remove the sheet or complete its exit transition.
                            // If a draft guard keeps the sheet mounted, bring it back instead.
                            if (!reduced) kotlinx.coroutines.delay(165)
                        }
                        offset = 0f
                        leaving = false
                    }
                }
            }
        }
    }.graphicsLayer {
        translationY = if (reduced) 0f else offset.coerceAtLeast(0f)
        alpha = 1f - (offset / size.height.coerceAtLeast(1f)).coerceIn(0f, 1f) * if (leaving) 1f else 0.45f
    }
}
