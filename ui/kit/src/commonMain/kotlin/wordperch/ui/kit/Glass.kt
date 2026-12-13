package wordperch.ui.kit

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.runtime.Composable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.dp
import com.kyant.backdrop.Backdrop
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import com.kyant.backdrop.drawBackdrop
import com.kyant.backdrop.effects.blur
import com.kyant.backdrop.effects.lens
import com.kyant.backdrop.effects.vibrancy
import com.kyant.backdrop.highlight.Highlight

/**
 * Liquid Glass, after Apple's: controls float over the content as glass that blurs, bends and brightens what is
 * under them. A screen records its content with [wpGlassSource] and provides that recording to the controls above
 * it through [LocalGlass]; a glass surface with nothing recorded under it is a plain translucent fill instead.
 */
val LocalGlass = staticCompositionLocalOf<Backdrop?> { null }

/** A recording of a screen's content, for the glass drawn over it. */
@Composable
fun rememberWpGlass(): LayerBackdrop = rememberLayerBackdrop()

/** Records this content (draw its background inside, after this) so glass above can refract it. */
fun Modifier.wpGlassSource(glass: LayerBackdrop): Modifier = this.layerBackdrop(glass)

/** How much a glass surface tints what is under it: clear over art, regular over text where words must stay legible. */
enum class GlassTint { CLEAR, REGULAR }

/**
 * A glass surface in [shape]. Over text the blur is strong and the tint dark enough that the page never shows
 * through as words; the rim catches light like Apple's glass. Content goes on top as usual.
 */
@Composable
fun Modifier.wpGlass(shape: Shape, tint: GlassTint = GlassTint.REGULAR, lens: Boolean = true): Modifier {
    val glass = LocalGlass.current
    val c = wp.colors
    if (wp.a11y.solid) return clip(shape).background(c.raised).border(1.dp, c.hairline, shape)
    val fill = when (tint) {
        GlassTint.CLEAR -> c.canvas.copy(alpha = 0.48f)
        GlassTint.REGULAR -> c.raised.copy(alpha = if (wp.isTv) 0.91f else 0.79f)
    }
    if (glass == null) return this.clip(shape).background(c.canvas.copy(alpha = 0.86f)).border(1.dp, Color.White.copy(alpha = 0.08f), shape)
    return this.drawBackdrop(
        backdrop = glass,
        shape = { shape },
        effects = {
            vibrancy()
            blur((if (tint == GlassTint.REGULAR) 24 else 6).dp.toPx())
            if (lens) lens(14.dp.toPx(), 28.dp.toPx())
        },
        highlight = { Highlight.Default },
        onDrawSurface = { drawRect(fill) },
    )
}
