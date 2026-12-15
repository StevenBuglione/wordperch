package wordperch.ui.catalog.preview

import androidx.compose.animation.Crossfade
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.*
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import wordperch.ui.kit.wp
import wordperch.ui.tokens.Mode

/** Small line symbols from the person's known role. Never infer a face from a name. */
internal enum class StoryMark(val role: String, outline: String, inset: String) {
    QUILL("Author",
        "M5 27 Q11 18 20 11 M9 22 C6 14 14 6 27 4 L24 12 L20 14 L23 14 C21 19 16 22 9 22",
        "M11 18 L12 13 M15 16 L19 16 M15 13 L16 10 M13 26 Q21 24 26 26"),
    COMPASS("Map reader",
        "M16 3 L18.6 13.4 L29 16 L18.6 18.6 L16 29 L13.4 18.6 L3 16 L13.4 13.4 Z " +
            "M6.5 13 A10 10 0 0 1 13 6.5 M19 6.5 A10 10 0 0 1 25.5 13 M25.5 19 A10 10 0 0 1 19 25.5 M13 25.5 A10 10 0 0 1 6.5 19",
        "M9 9 L12 12 M23 9 L20 12 M23 23 L20 20 M9 23 L12 20 M16 5 V27 M5 16 H27"),
    ARCH("Gatekeeper",
        "M6 22 V14 A10 10 0 0 1 26 14 V22 M10 22 V14 A6 6 0 0 1 22 14 V22 " +
            "M4 23 Q8 21 12 23 T20 23 T28 23 M7 27 Q10 26 13 27 T20 27 T25 27",
        "M5 14 H11 M21 14 H27 M16 4 V8 M9 7 L12 10 M23 7 L20 10 M13 11 V21 M19 11 V21 M11 16 H21"),
    MAP("Mapmaker",
        "M4 9 L12 5 L20 9 L28 5 L28 23 L20 27 L12 23 L4 27 Z M12 5 V23 M20 9 V27",
        "M7 21 C7 15 14 18 16 14 S21 15 25 10 M7 12 L10 11 M23 21 L26 19 M23 18 L26 22"),
    BOOK("Character",
        "M16 9 Q11 5 4 7 V24 Q11 22 16 26 Q21 22 28 24 V7 Q21 5 16 9 V26", "M8 12 L12 13 M24 12 L20 13");

    val line by lazy { PathParser().parsePathString(outline).toPath() }
    val detail by lazy { PathParser().parsePathString(inset).toPath() }
}

/** A portrait may arrive after the text. Crossfade only the inset, leaving names, hit areas and focus intact. */
@Composable
internal fun PersonBadge(mark: StoryMark, diameter: Dp, portrait: ImageBitmap? = null) {
    val dark = wp.mode == Mode.DARK
    val tint = if (mark == StoryMark.QUILL) gold else ink
    val edge = Brush.linearGradient(listOf(tint.copy(.64f), tint.copy(.09f), tint.copy(.36f)))
    Box(Modifier.size(diameter).clip(pill).border(1.dp, edge, pill)) {
        Crossfade(portrait, animationSpec = tween(if (wp.reduceMotion) 0 else 240)) { face ->
            if (face != null) {
                Image(face, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
            } else Canvas(Modifier.fillMaxSize()) {
                val d = size.minDimension
                drawCircle(Brush.radialGradient(
                    listOf(tint.copy(if (dark) .20f else .13f), tint.copy(.035f), tint.copy(.10f)),
                    center = Offset(.34f * d, 0f), radius = d
                ))
                val unit = d / 52f
                val stroke = 1.45f.coerceAtLeast(1.1.dp.toPx() / unit)
                withTransform({ translate(d * .5f, d * .5f); scale(unit, unit, Offset.Zero); translate(-16f, -16f) }) {
                    drawPath(mark.line, tint, style = Stroke(stroke, cap = StrokeCap.Round, join = StrokeJoin.Round))
                    drawPath(mark.detail, tint.copy(.86f), style = Stroke(stroke * .77f, cap = StrokeCap.Round))
                }
            }
        }
    }
}
