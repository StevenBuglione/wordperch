package wordperch.ui.catalog.preview

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.lerp
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import wordperch.ui.catalog.preview.Place.*
import wordperch.ui.kit.*

private const val POSTER = "title poster"
private val detailPages = setOf(DETAIL, AUDIO, PODCAST)
internal data class CoverTrip(val key: String, val origin: Place, val id: Int, val audio: Boolean,
                              val from: Rect, val returning: Boolean = false)

/** Coordinates are local to one simulated display, even when the Playground scales it. */
internal class CoverMotion {
    var root: LayoutCoordinates? = null
    val locations = mutableMapOf<String, Rect>()
    var active by mutableStateOf<CoverTrip?>(null)
    private var opened: CoverTrip? = null
    var restore: String? = null
    fun open(key: String, origin: Place, id: Int, audio: Boolean = false) {
        restore = null
        locations.remove(POSTER)
        opened = locations[key]?.let { CoverTrip(key, origin, id, audio, it) }
        active = opened
    }
    fun returnFrom(left: Place, to: Place?, id: Int, audio: Int) {
        active = null
        val trip = opened ?: return
        if (left !in detailPages) return
        opened = null
        if (trip.origin != to || trip.audio != (left != DETAIL) || trip.id != (if (trip.audio) audio else id)) return
        restore = trip.key
        val poster = locations[POSTER] ?: return
        locations.remove(trip.key)
        active = trip.copy(from = poster, returning = true)
    }

    fun record(key: String, node: LayoutCoordinates) {
        val parent = root?.takeIf { it.isAttached } ?: return
        if (!node.isAttached) return
        val size = node.size
        val start = parent.localPositionOf(node, Offset.Zero)
        val end = parent.localPositionOf(node, Offset(size.width.toFloat(), size.height.toFloat()))
        locations[key] = Rect(start, end)
    }
}

internal val LocalCovers = compositionLocalOf<CoverMotion?> { null }

@Composable
internal fun Modifier.coverStop(key: String = POSTER): Modifier {
    val motion = LocalCovers.current ?: return this
    val still = wp.reduceMotion
    return onGloballyPositioned { motion.record(key, it) }
        .graphicsLayer {
            val trip = motion.active
            alpha = if (!still && trip != null && key == (if (trip.returning) trip.key else POSTER)) 0f else 1f
        }
}

/** One unclipped moving jacket bridges the source and the title. A missing or scrolled-off
 * endpoint falls back to the ordinary page entrance. Never wait for a missing destination. */
@Composable
internal fun MovingCover(j: Journey, place: Place) {
    val motion = j.motion
    val trip = motion.active ?: return
    val still = wp.reduceMotion
    val progress = remember(trip) { Animatable(0f) }
    val w = if (trip.audio) 360 else 260
    val endpoint = if (trip.returning) trip.key else POSTER
    if (!still) {
        Box(Modifier.graphicsLayer {
            val target = motion.locations[endpoint] ?: trip.from
            val rect = lerp(trip.from, target, progress.value)
            translationX = rect.left
            translationY = rect.top
            transformOrigin = TransformOrigin(0f, 0f)
            scaleX = rect.width / size.width
            scaleY = rect.height / size.height
        }) {
            if (trip.audio) Album(trip.id, w) else Jacket(trip.id, w)
        }
    }
    LaunchedEffect(trip, place, still) {
        try {
            if (still || (if (trip.returning) place != trip.origin else place !in detailPages)) return@LaunchedEffect
            withFrameNanos { }
            val to = motion.locations[endpoint] ?: return@LaunchedEffect
            val root = motion.root?.size ?: return@LaunchedEffect
            if (listOf(to, trip.from).any { it.isEmpty || it.bottom <= 0 || it.right <= 0 ||
                    it.top >= root.height || it.left >= root.width }) return@LaunchedEffect
            progress.animateTo(1f, tween(if (trip.returning) 300 else 390, easing = FastOutSlowInEasing))
        } finally {
            if (motion.active === trip) motion.active = null
        }
    }
}
