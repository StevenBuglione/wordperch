package wordperch.ui.screens

import java.io.File
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.sqrt
import kotlin.test.Test
import kotlin.test.assertTrue
import wordperch.ui.tokens.Motion

/** The checks behind docs/tv-redesign/motion-standard.md (#75). */
class MotionStandardTest {
    private val sources: List<File> = listOf(File("src/commonMain"), File("../kit/src/commonMain"))
        .flatMap { root -> root.walkTopDown().filter { it.isFile && it.extension == "kt" }.toList() }

    /** Code without its comments, so a comment can mention a number freely. */
    private fun code(file: File) = file.readText()
        .replace(Regex("""/\*.*?\*/""", RegexOption.DOT_MATCHES_ALL), "")
        .replace(Regex("""//[^\n]*"""), "")

    /** The argument text of every call to [name], up to its closing parenthesis. */
    private fun arguments(text: String, name: String): List<String> =
        Regex("""\b$name\(""").findAll(text).map { match ->
            var depth = 1
            var at = match.range.last + 1
            while (at < text.length && depth > 0) {
                when (text[at]) { '(' -> depth++; ')' -> depth-- }
                at++
            }
            text.substring(match.range.last + 1, at - 1).replace(Regex("""\s+"""), " ")
        }.toList()

    private fun overshoot(damping: Float) = exp(-damping * PI / sqrt(1.0 - damping * damping))

    @Test
    fun theSourcesAreFound() {
        assertTrue(sources.size > 50, "found ${sources.size} source files from ${File(".").absolutePath}")
    }

    @Test
    fun sharedSpringsDoNotBounce() {
        for ((name, damping) in listOf("SETTLE" to Motion.SETTLE, "RESPONSIVE" to Motion.RESPONSIVE)) {
            assertTrue(damping < 1f && overshoot(damping) <= 0.012, "Motion.$name overshoots by ${overshoot(damping) * 100}%")
        }
    }

    @Test
    fun durationsStayOnTheScale() {
        val scale = listOf(Motion.MICRO, Motion.QUICK, Motion.FADE, Motion.STANDARD, Motion.EMPHASIS)
        assertTrue(scale == scale.sorted() && scale.last() <= 520, "the scale runs from shortest to at most 520 ms: $scale")
        assertTrue(Motion.SPIN >= 1000, "a busy indicator turns slowly enough to read as calm")
        assertTrue(Motion.BOOK_OUT < Motion.BOOK_IN && Motion.BOOK_IN <= 500, "a return is quicker than an opening, which stays under 500 ms")
        assertTrue(Motion.EXIT < Motion.TRACK_IN + Motion.TOOLS_DELAY + Motion.TOOLS_IN, "controls leave faster than they arrive")
        assertTrue(Motion.FADE <= 200, "a Reduce Motion fade stays short")
    }

    /** Every timing comes from [Motion]: no literal durations, delays or spring constants in a screen or control. */
    @Test
    fun animationsTakeTheirTimingFromMotion() {
        val banned = listOf(
            Regex("""\btween\(\s*\d"""),
            Regex("""durationMillis\s*=\s*\d"""),
            Regex("""delayMillis\s*=\s*[^,)\n]*?\b\d{2,}"""),
            Regex("""\bspring\(\s*(?:dampingRatio\s*=\s*)?\.?\d"""),
            Regex("""\bspring\([^)\n]*stiffness\s*=\s*\d"""),
            Regex("""Spring\.(?:DampingRatio|Stiffness)\w+"""),
            Regex("""\bkeyframes\s*\{"""),
        )
        // Any number of two or more digits, or any fraction, inside an animation call's arguments.
        val literal = Regex("""(?<![\w.])(?:\d{2,}|\d*\.\d+f?)(?![\w.])""")
        val found = sources.flatMap { file ->
            val text = code(file)
            banned.flatMap { pattern -> pattern.findAll(text).map { "${file.path}: ${it.value}" } } +
                listOf("tween", "spring", "snap", "infiniteRepeatable", "repeatable").flatMap { name ->
                    arguments(text, name).filter { literal.containsMatchIn(it) }.map { "${file.path}: $name($it)" }
                }
        }.distinct()
        assertTrue(found.isEmpty(), "Use a Motion token instead of:\n" + found.joinToString("\n"))
    }

    /** Anything that slides, scales or springs checks Reduce Motion, which keeps only fades. */
    @Test
    fun everythingThatMovesHonoursReduceMotion() {
        val moves = Regex("""slideIn|slideOut|scaleIn|scaleOut|\bspring\(|animateDpAsState\(|animateOffsetAsState\(|animateIntOffsetAsState\(""")
        val found = sources.filter { file -> code(file).let { moves.containsMatchIn(it) && "reduceMotion" !in it } }
        assertTrue(found.isEmpty(), "These move without checking Reduce Motion:\n" + found.joinToString("\n") { it.path })
    }
}
