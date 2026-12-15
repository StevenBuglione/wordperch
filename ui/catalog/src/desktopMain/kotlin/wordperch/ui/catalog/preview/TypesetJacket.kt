package wordperch.ui.catalog.preview

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.geometry.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.*
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.*
import wordperch.ui.kit.WpText
import kotlin.math.sin

// A small press collection. Each series has a binding and each volume has a different horizon.
private val bindings = listOf(
    0xff482018 to 0xffff9957, 0xff07354c to 0xff60cfc2, 0xff122f2c to 0xffaec370,
    0xff251f47 to 0xff9889f0, 0xff173d61 to 0xff89c6ed, 0xff58263a to 0xffe7948b,
    0xff4c3421 to 0xffe4ba74, 0xff262b35 to 0xff94b4cc,
)

internal fun DrawScope.drawJacketArt(id: Int) {
    val i = id - firstTypeset
    val family = if (sampleBooks[id].series != null) i / 6 else (i * 3 + i / 8) % bindings.size
    // Repeat the series motif but change the ink colour with each volume.
    val volume = (sampleBooks[id].volume ?: 1) - 1
    val (deep, bright) = bindings[(family + volume * 3) % bindings.size]
    val shift = (i % 6) / 5f
    val base = lerp(Color(deep), Color(0xff0b1825), shift * .76f)
    val light = lerp(Color(bright), Color(0xffffe6ac), shift * .44f)
    val w = size.width
    val h = size.height
    drawRect(Brush.verticalGradient(0f to base, .35f to base, .65f to light, .96f to base))
    // Binding motifs distinguish series even at shelf size.
    val cream = Color(0xffffe7ae)
    when (family) {
        0 -> { // the vanishing point of a railway
            val point = Offset((.27f + .46f*shift)*w, (.52f + .06f*shift)*h)
            repeat(11) { n ->
                drawLine(base, point, Offset(w * (n - 3) / 4f, .88f*h), w*.011f)
            }
            repeat(7) { n ->
                val t = n / 7f
                drawRect(base, Offset(0f, (.56f+t*t*.36f)*h), Size(w, .002f*h + t*.009f*h))
            }
            drawCircle(cream, w*.05f, point)
            return
        }
        1 -> { // ripples
            for (n in 1..18) {
                val r = w * n * .045f
                drawArc(base.copy(.84f), 12f, 156f, false, Offset(w*(.35f+.34f*shift)-r,h*.4f-r),
                    Size(r*2,r*2), style = Stroke(w*.009f))
            }
            return
        }
        2 -> { // pine silhouettes
            repeat(28) { n ->
                val x = n*w/26
                val top = h * (.42f + .13f * (1 + sin(8f*n+i)))
                drawPath(Path().apply {
                    moveTo(x, top); lineTo(x-w*.105f, .93f*h); lineTo(x+w*.105f,.93f*h); close()
                }, base.copy(.71f))
            }
            return
        }
        3 -> { // meridian lines
            drawCircle(cream, w*.31f, Offset(w*.5f, h*.60f))
            repeat(11) { n ->
                val rx = (n+1)*.028f*w
                drawOval(base, Offset(.5f*w-rx, h*.60f-w*.31f), Size(2*rx, w*.62f), style = Stroke(w*.006f))
            }
            return
        }
        6 -> { // reflected light
            repeat(22) { n ->
                drawRect(cream.copy(.64f), Offset((.16f + sin(n*.3f+i) * .1f)*w,(.45f + n*.014f)*h),
                    Size(.68f*w, .0038f*h))
            }
            return
        }
        7 -> {
            repeat(12) { n ->
                val point = Offset(w*(.1f + .067f*n), h*(.53f + .12f*sin(n*.8f+i)))
                drawCircle(cream, if (n % 3 == 0) .022f*w else .009f*w, point)
            }
            return
        }
        4 -> { // stained glass
            repeat(9) { n ->
                val left = w*n/9
                drawRect(if ((n + i) % 3 == 0) cream.copy(.3f) else base.copy(.62f),
                    Offset(left,.38f*h), Size(.11f*w,.46f*h))
            }
            return
        }
    }
    val sun = Offset(w * (.27f + .095f * (i % 6)), h * (.49f + .035f * (i % 3)))
    drawCircle(Color(0xffffe7ae), w * .16f, sun)
    repeat(3) { drawCircle(Color(0xffffefc0).copy(.45f), w * (.185f + it * .025f), sun, style = Stroke(w * .004f)) }
    repeat(6) { layer ->
        val y = .61f + .048f * layer
        val path = Path().apply {
            moveTo(0f, h)
            repeat(41) { n ->
                val x = n / 40f
                val ridge = sin(7f*x + i + layer) * .058f + sin(17f*x + i*3 + layer) * .022f
                lineTo(x * w, (y + ridge) * h)
            }
            lineTo(w, h)
            close()
        }
        drawPath(path, lerp(light, base, .28f + layer * .14f))
    }
    drawRect(Brush.horizontalGradient(0f to Color.Black.copy(.44f), .032f to Color.White.copy(.18f),
        .052f to Color.Black.copy(.14f), .092f to Color.Transparent))
}

@Composable
internal fun TypesetJacket(id: Int, width: Int, modifier: Modifier) {
    val corners = RoundedCornerShape((width / 24f).dp)
    val book = sampleBooks[id]
    val title = book.title
    val long = title.split(" ").maxOf { it.length }
    val size = width * minOf(.16f, 1.32f / long)
    // Keep the cover lettering decorative, like the bitmap jackets. The host names the book.
    Box(modifier.width(width.dp).aspectRatio(.68f).shadow(7.dp, corners).clip(corners).clearAndSetSemantics { }) {
        Canvas(Modifier.fillMaxSize()) { drawJacketArt(id) }
        WpText(title, size, Color(0xfffff4db), Modifier.align(Alignment.TopCenter)
            .padding(top = (width * .11f).dp).fillMaxWidth(.88f), book = true,
            lineHeight = 1.03f, align = TextAlign.Center, weight = FontWeight.Medium)
        WpText(book.author.uppercase(), width * .078f, Color(0xfffff4db), Modifier.align(Alignment.BottomCenter)
            .padding(bottom = (width * .095f).dp), letterSpacing = width * .014f, weight = FontWeight.SemiBold)
    }
}
