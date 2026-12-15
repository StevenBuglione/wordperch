package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.*
import androidx.compose.ui.unit.*
import wordperch.ui.kit.*
import wordperch.ui.tokens.Mode
import kotlin.math.roundToInt

/** Art direction for the review jackets. Keep the type on the actual cover, out of the scenery. */
private data class ArtWindow(val top: Float, val bottom: Float = 1f)
private val printWindows = listOf(
    ArtWindow(.335f), ArtWindow(.39f), ArtWindow(.28f), ArtWindow(.32f),
    ArtWindow(.39f), ArtWindow(.37f), ArtWindow(.25f), ArtWindow(.68f),
    ArtWindow(.30f), ArtWindow(0f, .46f), ArtWindow(.51f), ArtWindow(.43f), ArtWindow(.60f)
)
private val recordingWindows = listOf(
    ArtWindow(.46f), ArtWindow(.36f), ArtWindow(.4f), ArtWindow(.39f), ArtWindow(0f, .26f), ArtWindow(.25f)
)

private data class Frame(val x: Float, val y: Float, val width: Float)
private val gateDetails = listOf(
    Frame(.48f, .08f, .52f), Frame(.30f, .82f, .57f), Frame(.68f, 1f, .67f),
    Frame(.03f, .32f, .40f), Frame(.50f, .02f, .45f), Frame(.99f, .5f, .51f), Frame(.50f, .94f, .91f)
)
private val soundDetails = listOf(Frame(.06f, .75f, .59f), Frame(.5f, .95f, .89f), Frame(.97f, .05f, .54f))

/** Rect within a single atlas cell. Pan across the available space after preserving the destination aspect ratio. */
internal fun jacketFrame(id: Int, audio: Boolean, cell: IntSize, aspect: Float, part: Int? = null): IntRect {
    val window = (if (audio) recordingWindows else printWindows).getOrNull(id) ?: ArtWindow(.5f)
    val crop = part?.let { (if (audio) soundDetails else gateDetails).getOrNull(it) } ?: Frame(.5f, .32f, 1f)
    // The moon belongs to the title treatment. Frame the water below it behind the centered book.
    val start = if (!audio && id == 0 && part == null) .50f else window.top
    val top = (cell.height * start).roundToInt() + 2
    val range = (cell.height * window.bottom).roundToInt() - top - 2
    val w = minOf((cell.width - 4) * crop.width, range * aspect).roundToInt()
    val h = (w / aspect).roundToInt().coerceAtMost(range)
    return IntRect(IntOffset(2 + ((cell.width - w - 4) * crop.x).roundToInt(),
        top + ((range - h) * crop.y).roundToInt()), IntSize(w, h))
}

@Composable
internal fun JacketDetail(data: TitleContent, part: Int? = null) {
    val audio = data.audio
    val id = data.id
    val bitmap = when { audio -> albums; id == 0 -> cover; else -> bookAtlas(id) }
    val single = !audio && id == 0
    val slot = when { single -> 0; audio -> id; else -> (id - 1) % 6 }
    val cell = if (single) IntSize(bitmap.width, bitmap.height) else IntSize(bitmap.width / 3, bitmap.height / 2)
    val origin = IntOffset(slot % 3 * cell.width, slot / 3 * cell.height)
    Canvas(Modifier.fillMaxSize()) {
        if (size.isEmpty()) return@Canvas
        val src = jacketFrame(id, audio, cell, size.width / size.height, part)
        drawImage(bitmap, origin + src.topLeft, src.size, dstSize = size.toIntSize(), filterQuality = FilterQuality.Medium)
    }
}

@Composable
internal fun TitleBackdrop(data: TitleContent, scroll: ScrollState, raised: Float, intro: () -> Float) {
    val base = canvas
    val paper = wp.mode != Mode.DARK
    val motion = !wp.reduceMotion
    val wide = view.wide || view.short
    Box(Modifier.fillMaxWidth().fillMaxHeight(if (wide) 1f else .76f).clipToBounds().graphicsLayer {
        alpha = (1f - raised * .89f) * (.3f + intro() * .7f)
    }) {
        Box(Modifier.matchParentSize().graphicsLayer {
            if (motion) {
                scaleX = 1.10f - .065f * intro()
                scaleY = scaleX
                translationY = -minOf(scroll.value * .09f, size.height * .016f)
            }
        }.blur(if (wp.isTv) 6.dp else if (view.split) 4.dp else 2.5.dp)) { JacketDetail(data) }
        Spacer(Modifier.matchParentSize().background(Brush.horizontalGradient(
            0f to base.copy(if (wide) .48f else .22f), .34f to base.copy(if (wide) .24f else .04f),
            .56f to Color.Transparent, 1f to base.copy(if (wide) .30f else .22f)
        )))
        Spacer(Modifier.matchParentSize().background(Brush.verticalGradient(
            0f to base.copy(.34f), .18f to Color.Transparent,
            .38f to base.copy(if (paper) .64f else .30f),
            .61f to base.copy(if (paper) .94f else .81f), .86f to base.copy(.96f), 1f to base
        )))
    }
}
