package wordperch.ui.kit

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Canvas as Paintable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import wordperch.ui.tokens.Device

/**
 * A cover reduced to a few pixels and its average colour. Drawn large, the reduced image is already
 * soft, so the backdrop reads as blurred even where the platform cannot blur (Android before 12).
 */
class Ambient internal constructor(val image: ImageBitmap, val tint: Color)

@Composable
fun rememberAmbient(cover: ImageBitmap?): Ambient? = remember(cover) { cover?.let(::ambientOf) }

private fun ambientOf(cover: ImageBitmap): Ambient {
    val width = 24
    val height = (width * cover.height / cover.width.coerceAtLeast(1)).coerceIn(8, 64)
    val small = ImageBitmap(width, height)
    Paintable(small).drawImageRect(
        cover, IntOffset.Zero, IntSize(cover.width, cover.height), IntOffset.Zero, IntSize(width, height),
        Paint().apply { filterQuality = FilterQuality.High },
    )
    val pixels = small.toPixelMap()
    var r = 0f; var g = 0f; var b = 0f
    for (y in 0 until height) for (x in 0 until width) {
        val c = pixels[x, y]
        r += c.red; g += c.green; b += c.blue
    }
    val n = (width * height).toFloat()
    return Ambient(small, Color(r / n, g / n, b / n))
}

/** Where the backdrop sits on each device, measured from the prototype boards (in points). */
private class AmbientLayout(
    val board: Float,
    val art: Rect4,
    val blur: Dp,
    val opacity: Float,
    val tintCenter: Offset?,
    val tintRadius: Size?,
    val fadeTop: Float?,
    val fadeHeight: Float,
)

private class Rect4(val x: Float, val y: Float, val w: Float, val h: Float)

private fun layout(device: Device) = when (device) {
    Device.PHONE -> AmbientLayout(402f, Rect4(145.7f, -218.5f, 301.5f, 361.8f), 17.dp, 0.38f, Offset(100.5f, 153f), Size(201f, 546f), 393f, 481f)
    Device.TV -> AmbientLayout(1920f, Rect4(-200f, -700f, 2320f, 2320f), 70.dp, 0.7f, null, null, null, 0f)
    else -> AmbientLayout(1194f, Rect4(432.8f, -208.5f, 895.5f, 1074.6f), 50.dp, 0.3f, Offset(298.5f, 146f), Size(597f, 521f), 375f, 459f)
}

/**
 * The ambient backdrop behind a book's page: its cover, blurred and faded into the canvas, with a
 * glow in the cover's colour. TV adds the scrims that keep the hero text legible.
 */
@Composable
fun WpAmbientBackdrop(ambient: Ambient?, modifier: Modifier = Modifier, quiet: Boolean = false) {
    val canvas = wp.colors.canvas
    val tvShelf = quiet && wp.device == Device.TV
    // A TV shelf keeps the focused book as a faint wash behind the grid, not a hero.
    val spec = if (tvShelf) AmbientLayout(1920f, Rect4(-200f, -900f, 2320f, 1800f), 80.dp, 0.28f, null, null, null, 0f) else layout(wp.device)
    BoxWithConstraints(modifier.fillMaxSize()) {
        val k = maxWidth.value / spec.board
        // A quiet page on a phone or tablet (the reader) keeps only the glow: no art behind the text.
        if (ambient != null && (!quiet || tvShelf)) {
            Canvas(Modifier.fillMaxSize().blur(spec.blur * k, BlurredEdgeTreatment.Unbounded)) {
                val px = density
                drawImage(
                    ambient.image,
                    dstOffset = IntOffset((spec.art.x * k * px).toInt(), (spec.art.y * px).toInt()),
                    dstSize = IntSize((spec.art.w * k * px).toInt(), (spec.art.h * px).toInt()),
                    alpha = spec.opacity,
                    filterQuality = FilterQuality.High,
                )
            }
        }
        Canvas(Modifier.fillMaxSize()) {
            val px = density
            if (ambient != null && spec.tintCenter != null && spec.tintRadius != null) tint(ambient.tint, spec, k, px)
            if (quiet && !tvShelf) {
                // Nothing more: the reader's page stays plain below the glow.
            } else if (spec.fadeTop != null) {
                val top = spec.fadeTop * px
                val bottom = top + spec.fadeHeight * px
                drawRect(Brush.verticalGradient(0f to canvas.copy(alpha = 0f), 1f to canvas.copy(alpha = 0.9f), startY = top, endY = bottom),
                    Offset(0f, top), Size(size.width, size.height - top))
                if (size.height > bottom) drawRect(canvas.copy(alpha = 0.9f), Offset(0f, bottom), Size(size.width, size.height - bottom))
            } else if (tvShelf) {
                drawRect(Brush.verticalGradient(0f to canvas.copy(alpha = 0.4f), 0.55f to canvas, 1f to canvas, startY = 0f, endY = 1080f * px))
                if (size.height > 1080f * px) drawRect(canvas, Offset(0f, 1080f * px), Size(size.width, size.height - 1080f * px))
            } else {
                // TV: a scrim from the left for the title, and one from the bottom for the rows.
                drawRect(Brush.horizontalGradient(0f to canvas.copy(alpha = 0.96f), 0.42f to canvas.copy(alpha = 0.7f), 0.75f to canvas.copy(alpha = 0.2f), 1f to canvas.copy(alpha = 0.2f)))
                drawRect(Brush.verticalGradient(0.45f to canvas.copy(alpha = 0f), 0.68f to canvas.copy(alpha = 0.7f), 0.86f to canvas, 1f to canvas,
                    startY = 0f, endY = 1080f * px))
                if (size.height > 1080f * px) drawRect(canvas, Offset(0f, 1080f * px), Size(size.width, size.height - 1080f * px))
            }
        }
    }
}

private fun DrawScope.tint(colour: Color, spec: AmbientLayout, k: Float, px: Float) {
    val center = Offset(spec.tintCenter!!.x * k * px, spec.tintCenter.y * px)
    val radius = spec.tintRadius!!
    val rx = radius.width * k * px
    val ry = radius.height * px
    // An elliptical glow: a circular gradient stretched vertically.
    scale(1f, ry / rx, pivot = center) {
        drawCircle(Brush.radialGradient(0f to colour.copy(alpha = 0.25f), 1f to colour.copy(alpha = 0f), center = center, radius = rx), rx, center)
    }
}
