package wordperch.ui.screens

import androidx.compose.animation.core.animate
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.input.pointer.util.VelocityTracker
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.launch
import wordperch.ui.tokens.Motion
import kotlin.math.abs

/**
 * Going back with a swipe (#102), the same single step as the back button and [AppModel.back].
 *
 * - A swipe starts at the leading edge. The screen follows the finger and the one beneath it shows through
 *   with a slight parallax. Past [COMMIT] of the width, or on a fast fling, it goes back; otherwise it springs
 *   home. With Reduce Motion nothing moves under the finger, and going back is a crossfade.
 * - When Back would act inside the screen (a section page, a filter, a docked panel), or would return to a
 *   book being read, nothing is uncovered: the screen gives a little under the finger and Back runs on release.
 * - Never in the reader, where a swipe turns the page; there only the back button goes back. Never over a
 *   sheet, which closes with a downward swipe.
 * - iPhone and iPad run it from their touches ([Platform.swipesBack]). Android drives the same state from the
 *   system's predictive back gesture; a browser keeps its own back swipe and history (#42).
 */
class BackSwipe internal constructor(private val model: AppModel) {
    /** The screen being uncovered, while a swipe that leaves the screen is under way. */
    var preview by mutableStateOf<Route?>(null)
        private set
    /** A swipe is under way. */
    var active by mutableStateOf(false)
        private set
    /** How far across the swipe is, 0 to 1. */
    var progress by mutableFloatStateOf(0f)
        private set
    /** With Reduce Motion, how far the crossfade to the screen beneath has gone, 0 to 1. */
    var fade by mutableFloatStateOf(0f)
        private set

    /** Whether a swipe may start now, and what it would do: uncover [preview], or act inside the screen. */
    fun begin(): Boolean {
        if (active || model.isTv || model.route is Route.Reader || model.layers.sheets > 0) return false
        val beneath = model.backPreview()
        if (beneath == null && !model.backActsInside()) return false
        // A reader beneath isn't drawn under the finger: it would start reading. Back then plays its usual move.
        preview = beneath?.takeIf { it !is Route.Reader }
        progress = 0f
        fade = 0f
        active = true
        return true
    }

    /** The finger, or the system's gesture, is [amount] of the way across. */
    fun drag(amount: Float) {
        if (active) progress = amount.coerceIn(0f, 1f)
    }

    /** Where [end] runs its settling motion: the app's composition, which has the frame clock. */
    internal var scope: CoroutineScope? = null

    /** Ends the swipe from a platform callback; see [release]. Without a composition it settles at once. */
    fun end(commit: Boolean) {
        val at = scope
        if (at != null) at.launch { release(commit) }
        else if (active) {
            active = false; preview = null; progress = 0f; fade = 0f
            if (commit) model.back()
        }
    }

    /** Ends the swipe: goes back when [commit], otherwise returns the screen to rest. */
    suspend fun release(commit: Boolean) {
        if (!active) return
        try {
            if (commit) {
                val beneath = preview
                if (beneath != null && model.reduceMotion) {
                    animate(0f, 1f, animationSpec = tween(Motion.FOCUS)) { v, _ -> fade = v }
                } else if (beneath != null) {
                    animate(progress, 1f, animationSpec = spring(Motion.SETTLE, Motion.SCREEN)) { v, _ -> progress = v }
                }
                model.back()
                // The swipe was the motion; the shelf's cover flight would play it a second time.
                model.coverPositions.cancel()
            } else if (!model.reduceMotion) {
                animate(progress, 0f, animationSpec = spring(Motion.SETTLE, Motion.SCREEN)) { v, _ -> progress = v }
            }
        } finally {
            active = false
            preview = null
            progress = 0f
            fade = 0f
        }
    }

    companion object {
        /** Past this share of the width, letting go goes back. */
        const val COMMIT = 0.35f
        /** A fling at least this fast (dp a second) toward the trailing edge goes back from any distance. */
        const val FLING = 700f
        /** How far in from the leading edge a swipe may start, in dp. */
        const val EDGE = 24f

        /** Whether a swipe let go at [progress], moving at [velocity] dp a second (positive toward the trailing edge), goes back. */
        fun commits(progress: Float, velocity: Float): Boolean = when {
            velocity >= FLING -> progress > 0.02f
            velocity <= -FLING -> false
            else -> progress >= COMMIT
        }
    }
}

/**
 * The touch side of [BackSwipe]: a horizontal drag that starts within [BackSwipe.EDGE] of the leading edge.
 * It looks at every touch first, takes only one that has clearly moved sideways toward the trailing edge,
 * and leaves taps, vertical scrolls and drags from anywhere else to the screen.
 */
internal fun Modifier.edgeSwipe(swipe: BackSwipe, rtl: Boolean, scope: CoroutineScope): Modifier =
    pointerInput(swipe, rtl) {
        val edge = BackSwipe.EDGE.dp.toPx()
        val slop = viewConfiguration.touchSlop
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val start = if (rtl) size.width - down.position.x else down.position.x
            if (start > edge) return@awaitEachGesture
            val tracker = VelocityTracker()
            tracker.addPosition(down.uptimeMillis, down.position)
            var moved = Offset.Zero
            var taken = false
            while (true) {
                val event = awaitPointerEvent(PointerEventPass.Initial)
                val change = event.changes.firstOrNull { it.id == down.id } ?: break
                tracker.addPosition(change.uptimeMillis, change.position)
                moved += change.positionChange()
                val across = if (rtl) -moved.x else moved.x
                if (!change.pressed) {
                    if (taken) {
                        val v = tracker.calculateVelocity().x.let { if (rtl) -it else it } / density
                        val commit = BackSwipe.commits(across / size.width, v)
                        scope.launch { swipe.release(commit) }
                    }
                    break
                }
                if (!taken) {
                    // A vertical scroll, a drag back toward the edge, or a second finger stays with the screen.
                    if (abs(moved.y) > slop && abs(moved.y) >= abs(across)) break
                    if (across < -slop || event.changes.size > 1) break
                    if (across > slop && across > abs(moved.y) * 1.2f) {
                        taken = swipe.begin()
                        if (!taken) break
                    }
                }
                if (taken) {
                    change.consume()
                    swipe.drag(across / size.width)
                }
            }
        }
    }
