package wordperch.ui.tokens

import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * WCAG 2.2 contrast for every theme (#31): 4.5:1 for body text (1.4.3), 3:1 for large text and for
 * controls, marks and focus rings (1.4.11).
 *
 * Text sits on the page (canvas), on sheets and cards (raised, high, popover) and on control fills
 * laid over the page or a card (control, fill2). Selected rows carry primary or secondary text only.
 */
class ContrastTest {
    private val text = 4.5
    private val ui = 3.0

    private fun surfaces(c: ColorTokens) = mapOf(
        "canvas" to c.canvas, "raised" to c.raised, "high" to c.high, "popover" to over(c.popover, c.canvas),
        "control on canvas" to over(c.control, c.canvas), "control on raised" to over(c.control, c.raised),
        "fill2 on raised" to over(c.fill2, c.raised),
    )

    private fun plain(c: ColorTokens) = mapOf(
        "canvas" to c.canvas, "raised" to c.raised, "high" to c.high, "popover" to over(c.popover, c.canvas),
    )

    @Test fun bodyTextReadsOnEverySurface() = check { c ->
        val tokens = mapOf("text1" to c.text1, "text2" to c.text2, "text3" to c.text3, "text4" to c.text4, "error" to c.error)
        tokens.flatMap { (name, ink) -> surfaces(c).map { (where, bg) -> Triple("$name on $where", ratio(ink, bg), text) } }
    }

    // The reading-position amber names the Personal plan and highlights the spoken word, always on a plain surface.
    @Test fun positionReadsAsTextAndShowsAsAMark() = check { c ->
        plain(c).map { (where, bg) -> Triple("position text on $where", ratio(c.position, bg), text) } +
            surfaces(c).map { (where, bg) -> Triple("position mark on $where", ratio(c.position, bg), ui) }
    }

    @Test fun primaryButtonLabelsRead() = check { c -> listOf(Triple("textOnPrimary on primary", ratio(c.textOnPrimary, c.primary), text)) }

    @Test fun focusRingsAndAccentsShow() = check { c ->
        val marks = mapOf("focusRing" to c.focusRing, "accentEmber" to c.accentEmber, "accentAmber" to c.accentAmber,
            "accentPine" to c.accentPine, "accentFrost" to c.accentFrost, "accentRose" to c.accentRose, "accentBloom" to c.accentBloom,
            "accentTide" to c.accentTide, "accentInk" to c.accentInk)
        marks.flatMap { (name, mark) -> plain(c).map { (where, bg) -> Triple("$name on $where", ratio(mark, bg), ui) } } +
            surfaces(c).map { (where, bg) -> Triple("focusRing on $where", ratio(c.focusRing, bg), ui) }
    }

    private fun check(pairs: (ColorTokens) -> List<Triple<String, Double, Double>>) {
        val failures = Mode.entries.flatMap { mode ->
            pairs(Tokens.colors(mode)).filter { it.second < it.third }
                .map { (what, got, need) -> "$mode $what: ${(got * 100).roundToInt() / 100.0}:1, needs $need:1" }
        }
        assertTrue(failures.isEmpty(), failures.joinToString("\n"))
    }

    companion object {
        /** [top] laid over an opaque [bottom], as 0xFFRRGGBB. */
        fun over(top: Long, bottom: Long): Long {
            val a = ((top shr 24) and 0xFF) / 255.0
            fun mix(shift: Int) = (((top shr shift) and 0xFF) * a + ((bottom shr shift) and 0xFF) * (1 - a)).roundToInt().toLong()
            return (0xFFL shl 24) or (mix(16) shl 16) or (mix(8) shl 8) or mix(0)
        }

        private fun luminance(color: Long): Double {
            fun channel(shift: Int): Double {
                val c = ((color shr shift) and 0xFF) / 255.0
                return if (c <= 0.03928) c / 12.92 else ((c + 0.055) / 1.055).pow(2.4)
            }
            return 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
        }

        fun ratio(a: Long, b: Long): Double {
            val la = luminance(a)
            val lb = luminance(b)
            return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)
        }
    }
}
