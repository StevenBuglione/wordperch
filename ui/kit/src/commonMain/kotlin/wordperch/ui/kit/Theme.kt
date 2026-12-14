package wordperch.ui.kit

import androidx.compose.ui.graphics.compositeOver

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import org.jetbrains.compose.resources.Font
import wordperch.ui.kit.resources.Res
import wordperch.ui.kit.resources.inter
import wordperch.ui.kit.resources.newsreader
import wordperch.ui.tokens.ColorTokens
import wordperch.ui.tokens.Device
import wordperch.ui.tokens.KitMetrics
import wordperch.ui.tokens.Mode
import wordperch.ui.tokens.SizeTokens
import wordperch.ui.tokens.Tokens

/** Theme colors as Compose colors. Names follow the `$color.*` variables in design/kit. */
@Immutable
class WpColors(t: ColorTokens, page: Color? = null, private val ink: Color? = null, solid: Boolean = false) {
    val canvas = page ?: Color(t.canvas)
    val raised = Color(t.raised)
    val high = Color(t.high)
    // Accessibility, Reduce transparency: glass becomes the solid colour it would show over the page.
    val glassNav = Color(t.glassNav).let { if (solid) it.compositeOver(Color(t.raised)) else it }
    val glassControl = Color(t.glassControl).let { if (solid) it.compositeOver(Color(t.raised)) else it }
    val popover = Color(t.popover).let { if (solid) it.compositeOver(Color(t.canvas)) else it }
    val popoverEdge = Color(t.popoverEdge)
    val fill1 = Color(t.fill1)
    val fill2 = Color(t.fill2)
    val hairline = Color(t.hairline)
    val control = Color(t.control)
    val selected = Color(t.selected)
    val primary = Color(t.primary)
    val text1 = Color(t.text1)
    val text2 = Color(t.text2)
    val text3 = Color(t.text3)
    val text4 = Color(t.text4)
    val textOnPrimary = Color(t.textOnPrimary)
    val avatar = Color(t.avatar)
    val position = Color(t.position)
    val error = Color(t.error)
    val scrim = Color(t.scrim).let { if (solid) it.copy(alpha = maxOf(it.alpha, 0.92f)) else it }
    val shadow = Color(t.shadow)
    val focusRing = Color(t.focusRing)
    private val accents = mapOf(
        "ember" to t.accentEmber, "amber" to t.accentAmber, "pine" to t.accentPine, "frost" to t.accentFrost,
        "rose" to t.accentRose, "bloom" to t.accentBloom, "tide" to t.accentTide, "ink" to t.accentInk,
    ).mapValues { Color(it.value) }

    /** A Home theme's accent (#99) by its token name, such as "ember"; null for a name the tokens don't have. */
    fun accent(name: String?): Color? = name?.let(accents::get)

    // Text and tracks laid over a book's artwork, where the prototype lifts the greys a step.
    val textOnArt: Color get() = if (primary.luminance() > 0.5f) Color(0xFFE5E5EA) else text2
    val text3Soft: Color get() = if (primary.luminance() > 0.5f) Color(0xFFB4B4BA) else text3
    /** Book text on the dark page: a warm off-white that is easier on the eyes than pure white. */
    val reading: Color get() = ink ?: if (primary.luminance() > 0.5f) Color(0xFFE8E6E3) else text1
    val trackOnArt: Color get() = if (primary.luminance() > 0.5f) Color(0x2EFFFFFF) else control
}

/** Everything a kit component reads: the device family, theme, sizes and the two typefaces. */
@Immutable
class WpStyle(
    val device: Device,
    val mode: Mode,
    val colors: WpColors,
    val sizes: SizeTokens,
    val metrics: KitMetrics,
    val ui: FontFamily,
    val book: FontFamily,
    /** Accessibility, Bold text: every weight a step heavier. */
    val bold: Boolean = false,
    /** Accessibility, Reduce motion: presses, pulses and scrolls happen without animating. */
    val reduceMotion: Boolean = false,
    val a11y: WpAccess = WpAccess(),
) {
    val isTv: Boolean get() = device == Device.TV
    val isPhone: Boolean get() = device == Device.PHONE
}

/** Accessibility settings the kit draws with. */
@Immutable
data class WpAccess(
    /** Reduce transparency: glass and scrims are solid. */
    val solid: Boolean = false,
    /** Focus ring "bold": a thicker ring, on every device, TV included. */
    val boldRing: Boolean = false,
    /** Screen reader detail "full": highlights read out with their words, and more said about each place. */
    val fullDetail: Boolean = false,
)

private val LocalWp = staticCompositionLocalOf<WpStyle> { error("Wrap the UI in WpTheme.") }

/** The current kit style. */
val wp: WpStyle @Composable get() = LocalWp.current

@Composable
fun WpTheme(device: Device, mode: Mode = Mode.DARK, bold: Boolean = false, reduceMotion: Boolean = false, a11y: WpAccess = WpAccess(),
            content: @Composable () -> Unit) {
    val ui = FontFamily(
        Font(Res.font.inter, FontWeight.Normal),
        Font(Res.font.inter, FontWeight.Medium),
        Font(Res.font.inter, FontWeight.SemiBold),
        Font(Res.font.inter, FontWeight.Bold),
    )
    val book = FontFamily(
        Font(Res.font.newsreader, FontWeight.Normal),
        Font(Res.font.newsreader, FontWeight.Medium),
        Font(Res.font.newsreader, FontWeight.SemiBold),
        Font(Res.font.newsreader, FontWeight.Bold),
    )
    val style = remember(device, mode, ui, book, bold, reduceMotion, a11y) {
        WpStyle(device, mode, WpColors(Tokens.colors(mode), solid = a11y.solid), Tokens.sizes(device), KitMetrics.of(device), ui, book, bold, reduceMotion, a11y)
    }
    CompositionLocalProvider(LocalWp provides style, content = content)
}

/**
 * A reading page's own colours inside the app's theme: [mode] sets the controls drawn over the page,
 * [page] its background and [ink] the book's text.
 */
@Composable
fun WpPage(mode: Mode, page: Color?, ink: Color?, content: @Composable () -> Unit) {
    val base = LocalWp.current
    val style = remember(base, mode, page, ink) {
        WpStyle(base.device, mode, WpColors(Tokens.colors(mode), page, ink, base.a11y.solid), base.sizes, base.metrics, base.ui, base.book, base.bold, base.reduceMotion, base.a11y)
    }
    CompositionLocalProvider(LocalWp provides style, content = content)
}

/**
 * A narrow panel inside a wider screen, such as Ask beside the book (F-16): it is set as a phone sets it, in the
 * screen's own colours and type.
 */
@Composable
fun WpCompact(content: @Composable () -> Unit) {
    val base = LocalWp.current
    val style = remember(base) {
        if (base.isPhone) base else WpStyle(Device.PHONE, base.mode, base.colors, Tokens.sizes(Device.PHONE), KitMetrics.of(Device.PHONE),
            base.ui, base.book, base.bold, base.reduceMotion, base.a11y)
    }
    CompositionLocalProvider(LocalWp provides style, content = content)
}
