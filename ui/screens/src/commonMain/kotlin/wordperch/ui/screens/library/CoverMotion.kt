package wordperch.ui.screens.library

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import androidx.compose.foundation.background
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import wordperch.ui.kit.WpCover
import wordperch.ui.kit.wp
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.CoverArt
import wordperch.ui.screens.Route
import wordperch.ui.tokens.Motion

private val LocalCoverRoute = staticCompositionLocalOf<Route?> { null }
private val travel = CubicBezierEasing(0.28f, 0.55f, 0.16f, 1f)

internal fun coverFrame(start: Rect, end: Rect, progress: Float): Rect {
    val t = travel.transform(progress.coerceIn(0f, 1f))
    // A shallow lift keeps the artwork clear of the title when crossing a wide screen.
    val lift = minOf(kotlin.math.abs(start.center.x - end.center.x) * 0.06f, minOf(start.top, end.top).coerceAtLeast(0f))
    return androidx.compose.ui.geometry.lerp(start, end, t).translate(0f, -4f * t * (1f - t) * lift)
}

private class CoverMove(val book: Route.Book, val from: Route, val to: Route, val start: Rect) {
    val opening = to is Route.Book
    val clock = Animatable(0f)
    val lift = Animatable(0f)
    var end by mutableStateOf<Rect?>(null)
    val frame: Rect get() {
        val at = end?.let { coverFrame(start, it, clock.value) } ?: start
        val amount = lift.value * (1f - clock.value)
        return at.inflate(at.width * 0.024f * amount).translate(0f, -at.height * 0.022f * amount)
    }
}

/** The screen left fades out as the new one fades in: opening and leaving the reader, and every shelf
 * and book change under Reduce Motion, where no cover travels. */
private class Crossfade(val from: Route, val to: Route, start: Float = 0f) {
    val clock = Animatable(start)
}

/** Only the shelf and book can overlap. A reader, sign-in or another account never joins a move. */
internal class CoverPositions {
    private data class Visible(val route: Route, val id: String, val layout: LayoutCoordinates)
    private val visible = mutableMapOf<Any, Visible>()
    private var move by mutableStateOf<CoverMove?>(null)
    private var crossfade by mutableStateOf<Crossfade?>(null)
    /** Where the last book opened from a shelf started: its shelf, its id and its tile. */
    private var origin: Triple<Route, String, Rect>? = null
    /** Reduce Motion as the stage last drew it. */
    private var reduced = false

    fun show(token: Any, route: Route, id: String, layout: LayoutCoordinates) {
        visible[token] = Visible(route, id, layout)
        val active = move ?: return
        if (route === active.to && id == active.book.id && !layout.boundsInRoot().isEmpty)
            active.end = layout.fullBounds()
    }
    fun forget(token: Any) { visible.remove(token) }
    fun cancel() { move = null; crossfade = null }

    private fun LayoutCoordinates.fullBounds(): Rect =
        Rect(localToRoot(Offset.Zero), localToRoot(Offset(size.width.toFloat(), size.height.toFloat())))

    private fun bounds(route: Route, id: String) = visible.values.asSequence()
        .filter { it.id == id && it.route === route && it.layout.isAttached }
        .filter { !it.layout.boundsInRoot().isEmpty }.map { it.layout.fullBounds() }
        .maxByOrNull { it.height }

    fun navigate(from: Route, to: Route) {
        val prior = move
        val priorFade = crossfade
        move = null
        // No artwork travels into or out of the reader, so it crossfades with the screen beside it,
        // with and without Reduce Motion (#75).
        crossfade = if ((to is Route.Reader) != (from is Route.Reader)) Crossfade(from, to) else null
        val book = (to as? Route.Book) ?: (from as? Route.Book) ?: return
        val shelf = if (to is Route.Book) from else to
        if (shelf !is Route.Shelf && !(shelf is Route.Home && shelf.tab in setOf("home", "library", "search", "authors", "series"))) return
        if (reduced) {
            // Back during a fade swaps the layers, so start where the screen already shows the same blend.
            val back = priorFade?.takeIf { it.to === from && it.from === to }
            crossfade = Crossfade(from, to, back?.let { 1f - it.clock.value } ?: 0f)
            return
        }
        val reverse = prior?.takeIf { it.to === from && it.from === to && it.book.id == book.id }
        val start = reverse?.frame ?: bounds(from, book.id) ?: return
        // A return heads for the tile the book was opened from at once, while the shelf is still being
        // laid out; the tile refines the place as soon as it is measured (#75).
        val known = origin?.takeIf { to !is Route.Book && it.first === to && it.second == book.id }?.third
        move = CoverMove(book, from, to, start).apply { end = reverse?.start ?: known }
        if (to is Route.Book && reverse == null) origin = Triple(from, book.id, start)
    }

    fun hidden(route: Route, id: String): Boolean =
        move?.let { it.book.id == id && (it.from === route || it.to === route) } == true

    /** Layout the chapter and series rows only once the hero is on its way. Both phases
     * share the same clock so an interrupted opening never leaves a delayed entrance. */
    @Composable
    fun Sections(id: String, content: @Composable ColumnScope.() -> Unit) {
        val incoming = move?.takeIf { it.opening && it.book.id == id && !wp.reduceMotion }
        val ready by remember(incoming) {
            derivedStateOf { incoming == null || incoming.clock.value >= 0.48f }
        }
        if (!ready) return
        Column(Modifier.fillMaxWidth().graphicsLayer {
            val f = (((incoming?.clock?.value ?: 1f) - 0.48f) / 0.52f).coerceIn(0f, 1f)
            alpha = f * f * (3f - 2f * f)
            translationY = (1f - f) * (1f - f) * 16.dp.toPx()
        }, content = content)
    }

    /** Keep the real shelf in place through the data fetch, then draw one cover above both screens. */
    @Composable
    fun Stage(model: AppModel, current: Route, content: @Composable (route: Route, moving: Boolean) -> Unit) {
        val active = move?.takeIf { it.to === current && !wp.reduceMotion }
        val fading = crossfade?.takeIf { it.to === current }
        reduced = wp.reduceMotion
        var root by remember { mutableStateOf(Offset.Zero) }
        LaunchedEffect(current, fading) {
            if (fading == null) { if (crossfade?.to !== current) crossfade = null; return@LaunchedEffect }
            val left = 1f - fading.clock.value
            fading.clock.animateTo(1f, tween((Motion.FADE * left).toInt(), easing = LinearEasing))
            if (crossfade === fading) crossfade = null
        }
        LaunchedEffect(current, active) {
            if (active == null) { if (move?.to === current) cancel(); return@LaunchedEffect }
            // Lift on selection, independently of the detail request. Resolve from the live bounds
            // so a quick Back can reverse mid-flight without snapping the cover to the end first.
            // Back lifts the cover too, so the return answers at once while the shelf is still being laid out (#75).
            launch { active.lift.animateTo(1f, tween(Motion.FOCUS)) }
            // A slow network or a filtered-out destination must never strand navigation.
            val matched = withTimeoutOrNull(Motion.BOOK_MATCH.toLong()) { snapshotFlow { active.end }.first { it != null } }
            val duration = if (matched == null) Motion.FOCUS else if (active.opening) Motion.BOOK_IN else Motion.BOOK_OUT
            // A cold first layout can consume a large part of a single tween. Give pickup its
            // own frame boundary so the cover cannot skip straight from its tile to the title.
            val pickup = if (matched != null && active.opening) Motion.PICKUP else 0
            if (pickup > 0) active.clock.animateTo(pickup.toFloat() / duration, tween(pickup, easing = LinearEasing))
            active.clock.animateTo(1f, tween(duration - pickup, easing = LinearEasing))
            if (move === active) cancel()
        }
        // A back swipe (#102) uncovers the screen beneath. It stays composed once the swipe goes back, so it
        // doesn't load again.
        val swipe = model.swipe
        val beneath = swipe.preview?.takeIf { active == null && fading == null && it != current }
        val quiet = wp.reduceMotion
        val toward = if (LocalLayoutDirection.current == LayoutDirection.Rtl) -1f else 1f
        val canvas = wp.colors.canvas
        Box(Modifier.fillMaxSize().onGloballyPositioned { root = it.localToRoot(Offset.Zero) }) {
            val layers = when {
                active != null -> listOf(active.from, current)
                fading != null -> listOf(fading.from, current)
                beneath != null -> listOf(beneath, current)
                else -> listOf(current)
            }
            for (route in layers) key(route) {
                val leaving = route !== current
                val guard = if (leaving) Modifier.clearAndSetSemantics { }.focusProperties { canFocus = false }
                    .pointerInput(Unit) {
                        awaitPointerEventScope {
                            while (true) awaitPointerEvent(PointerEventPass.Initial).changes.forEach { it.consume() }
                        }
                    } else Modifier
                val swiping = beneath != null
                Box(Modifier.fillMaxSize().then(guard).graphicsLayer {
                    if (fading != null) {
                        // Screens are drawn without a background of their own, so the one leaving fades out
                        // as the new one fades in: held opaque, it would show through and then vanish.
                        val f = fading.clock.value
                        val shown = f * f * (3f - 2f * f)
                        alpha = if (leaving) 1f - shown else shown
                        return@graphicsLayer
                    }
                    if (active == null) {
                        val p = swipe.progress
                        when {
                            quiet -> if (swiping && !leaving) alpha = 1f - swipe.fade
                            swiping && leaving -> translationX = -toward * size.width * 0.3f * (1f - p)
                            swiping -> translationX = toward * size.width * p
                            // Back acts inside the screen: it gives a little under the finger.
                            swipe.active -> translationX = toward * size.width * 0.12f * p
                        }
                        return@graphicsLayer
                    }
                    val time = active.clock.value
                    if (leaving) {
                        val fade = (time / 0.56f).coerceIn(0f, 1f)
                        alpha = (1f - fade) * (1f - (active?.lift?.value ?: 0f) * 0.18f)
                        scaleX = 1f + (if (active?.opening == true) -0.035f else 0.025f) * fade
                        scaleY = scaleX
                    } else {
                        // The cover leaves the metadata region before the title becomes readable.
                        val delay = if (active?.opening == true) 0.26f else 0.1f
                        val f = ((time - delay) / (1f - delay)).coerceIn(0f, 1f)
                        alpha = f * f * (3f - 2f * f)
                    }
                }.then(if (!swiping) Modifier else Modifier.background(canvas).drawWithContent {
                    drawContent()
                    if (quiet) return@drawWithContent
                    val p = swipe.progress
                    // The screen beneath sits in shade; the one leaving casts a soft edge onto it.
                    if (leaving) drawRect(Color.Black.copy(alpha = 0.18f * (1f - p)))
                    else {
                        val w = 18.dp.toPx()
                        val x = if (toward > 0) -w else size.width
                        val shade = listOf(Color.Transparent, Color.Black.copy(alpha = 0.16f * (1f - p)))
                        drawRect(Brush.horizontalGradient(if (toward > 0) shade else shade.reversed(), x, x + w),
                            topLeft = Offset(x, 0f), size = Size(w, size.height))
                    }
                })) {
                    CompositionLocalProvider(LocalCoverRoute provides route) { content(route, active != null || fading != null || leaving) }
                }
            }
            if (active != null) {
                val start = active.start
                val density = LocalDensity.current
                val size = with(density) { DpSize(start.width.toDp(), start.height.toDp()) }
                WpCover(active.book.title, Modifier.zIndex(2f).clearAndSetSemantics { }.graphicsLayer {
                    val frame = active.frame
                    transformOrigin = TransformOrigin(0f, 0f)
                    translationX = frame.left - root.x
                    translationY = frame.top - root.y
                    scaleX = frame.width / start.width
                    scaleY = frame.height / start.height
                    if (active.end == null) alpha = 1f - active.clock.value
                }, dimensions = size, radius = (size.width * 0.05f).coerceAtMost(12.dp), lifted = true) {
                    CoverArt(model, active.book.id)
                }
            }
        }
    }
}

@Composable
internal fun Modifier.bookMotion(model: AppModel, id: String): Modifier {
    if (wp.reduceMotion) return this
    val registry = model.coverPositions
    val route = LocalCoverRoute.current ?: model.route
    val token = remember(route, id) { Any() }
    DisposableEffect(token) { onDispose { registry.forget(token) } }
    return onGloballyPositioned { registry.show(token, route, id, it) }
        .graphicsLayer { alpha = if (registry.hidden(route, id)) 0f else 1f }
}
