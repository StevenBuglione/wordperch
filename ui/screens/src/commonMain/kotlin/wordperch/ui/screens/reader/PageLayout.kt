package wordperch.ui.screens.reader

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import wordperch.reader.ReaderFonts
import wordperch.ui.screens.AppModel
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * One of Display's layout controls (#144): named presets, and a custom value from [range] in steps of [step].
 * The value is kept as a preset's id or as a number. [default] is the preset that keeps the book as it's set.
 */
internal class LayoutControl(
    val key: String,
    val title: String,
    val presets: List<Triple<String, String, Float>>,
    val default: String,
    val range: ClosedFloatingPointRange<Float>,
    val step: Float,
    private val show: (Float) -> String,
) {
    /** The id of the preset [stored] names, or "custom". Anything unreadable is the default. */
    fun choice(stored: String?): String = when {
        stored == null -> default
        presets.any { it.first == stored } -> stored
        stored.toFloatOrNull()?.let { it in range } == true -> CUSTOM
        else -> default
    }
    /** The number [stored] stands for. */
    fun value(stored: String?): Float = presets.firstOrNull { it.first == stored }?.third
        ?: stored?.toFloatOrNull()?.takeIf { it in range } ?: presets.first { it.first == default }.third
    fun label(stored: String?): String = when (val c = choice(stored)) { CUSTOM -> show(value(stored)); else -> presets.first { it.first == c }.second }
    fun text(value: Float) = show(value)
    /** A custom value one [step] from [current], kept in range and free of float dust. */
    fun nudge(current: Float, by: Int): Float {
        val next = ((current + by * step) / step).roundToInt() * step
        return (kotlin.math.round(next.coerceIn(range.start, range.endInclusive) * 1000f) / 1000f)
    }

    companion object { const val CUSTOM = "custom" }
}

private fun shownPercent(v: Float) = "${(v * 100).roundToInt()}%"
private fun shownSigned(v: Float) = (if (v > 0.0001f) "+" else "") + "${(v * 100).roundToInt()}%"
private fun shownEms(v: Float) = (if (abs(v - v.roundToInt()) < 0.01f) "${v.roundToInt()}" else ((v * 100).roundToInt() / 100f).toString().trimEnd('0').trimEnd('.')) + " em"

/** The page's layout controls, in the order Display shows them. */
internal object PageLayout {
    val lineSpacing = LayoutControl("reader.spacing", "Line spacing",
        listOf(Triple("compact", "Compact", 0.88f), Triple("normal", "Normal", 1f), Triple("relaxed", "Relaxed", 1.14f), Triple("airy", "Airy", 1.3f)),
        "normal", 0.8f..1.8f, 0.02f, ::shownPercent)
    val paragraphs = LayoutControl("reader.paragraphs", "Paragraph spacing",
        listOf(Triple("book", "Book", -1f), Triple("none", "None", 0f), Triple("small", "Small", 0.4f), Triple("large", "Large", 1.4f)),
        "book", 0f..3f, 0.1f, ::shownEms)
    val indent = LayoutControl("reader.indent", "First-line indent",
        listOf(Triple("book", "Book", 0f), Triple("small", "1 em", 1f), Triple("medium", "1.5 em", 1.5f), Triple("large", "2.5 em", 2.5f)),
        "book", 0f..4f, 0.25f, ::shownEms)
    val margins = LayoutControl("reader.margins", "Margins",
        listOf(Triple("narrow", "Narrow", -1f), Triple("normal", "Normal", -1f), Triple("wide", "Wide", -1f)),
        "normal", 8f..120f, 4f) { "${it.roundToInt()} pt" }
    val letters = LayoutControl("reader.letters", "Letter spacing",
        listOf(Triple("tight", "Tight", -0.02f), Triple("normal", "Normal", 0f), Triple("loose", "Loose", 0.03f), Triple("looser", "Looser", 0.06f)),
        "normal", -0.05f..0.2f, 0.01f, ::shownSigned)
    val words = LayoutControl("reader.words", "Word spacing",
        listOf(Triple("normal", "Normal", 0f), Triple("wide", "Wide", 0.1f), Triple("wider", "Wider", 0.25f)),
        "normal", -0.1f..0.6f, 0.05f, ::shownSigned)
    val all = listOf(lineSpacing, paragraphs, indent, margins, letters, words)

    /** Where a custom value starts when the reader first picks Custom: the preset they had, or a middle value. */
    fun customStart(control: LayoutControl, stored: String?): Float {
        val v = control.value(stored)
        return if (v in control.range) v else when (control) { margins -> 32f; paragraphs -> 0.8f; else -> control.range.start }
    }
}

/** How the page is set from the reader's layout choices, in the units each view draws in. */
internal data class PageSetting(
    /** Multiplies the view's own line height. */
    val lineFactor: Float,
    /** Space between paragraphs in em of the text size, or null for the view's own. */
    val paragraphEm: Float?,
    /** The first line's indent, in em. */
    val indentEm: Float,
    val letterEm: Float,
    val wordEm: Float,
    val hyphens: Boolean,
    /** A custom side margin in points, or null for the named margins. */
    val customMargin: Float?,
) {
    /** The gap between paragraphs for text of [size], or [own] when the book's is kept. */
    fun gap(size: Float, own: Dp): Dp = paragraphEm?.let { (size * it).dp } ?: own
    /** Whether the paragraph at [start] is indented: not the chapter's opening, nor headings and epigraphs. */
    fun indents(start: Int, firstBody: Int, heading: Boolean, epigraph: Boolean) = indentEm > 0f && !heading && !epigraph && start > firstBody

    companion object {
        val Book = PageSetting(1f, null, 0f, 0f, 0f, false, null)
    }
}

/**
 * Word spacing as extra room after each space, since text styles have no word spacing of their own: [extra] and the
 * paragraph's [letters] in sp, both for text of the paragraph's size.
 */
internal fun AnnotatedString.Builder.spaceWords(text: String, extra: Float, letters: Float) {
    if (abs(extra) < 0.001f) return
    for (i in text.indices) if (text[i] == ' ') addStyle(SpanStyle(letterSpacing = (letters + extra).sp), i, i + 1)
}

/** The reader's own typefaces (#144), fetched once a run from their server and built into font families. */
internal object ReaderTypefaces {
    var fonts by mutableStateOf<ReaderFonts?>(null); private set
    private val families = mutableStateMapOf<String, FontFamily>()
    private val pending = HashSet<String>()

    suspend fun refresh(model: AppModel, display: Boolean): ReaderFonts? {
        val client = model.client ?: return fonts
        val now = runCatching { client.fonts(display) }.getOrNull() ?: return fonts
        // A renamed or removed typeface is built again from what the server has now.
        val before = fonts
        fonts = now
        for (name in families.keys.toList()) if (before?.families?.get(name)?.map { it.id } != now.families[name]?.map { it.id }) families.remove(name)
        return now
    }

    suspend fun load(model: AppModel, display: Boolean, name: String) {
        if (name in families || !pending.add(name)) return
        try {
            val client = model.client ?: return
            val list = fonts?.takeIf { name in it.families } ?: refresh(model, display) ?: return
            val faces = list.families[name].orEmpty().mapNotNull { f ->
                runCatching { client.fontFile(f.id, display) }.getOrNull()?.let { model.platform.font(f.id, it, f.weight, f.italic) }
            }
            if (faces.isNotEmpty()) families[name] = FontFamily(faces)
        } finally {
            pending.remove(name)
        }
    }

    fun family(name: String): FontFamily? = families[name]
}

/** The page's fine layout, for the views that set the book's text (scroll, pages and the TV); Focus and Listen keep their own. */
internal val LocalPageSetting = compositionLocalOf { PageSetting.Book }

/** The reader's chosen typeface when it's one of their own and has loaded; null for WordPerch's own two. */
internal val LocalReaderFamily = compositionLocalOf<FontFamily?> { null }

@Composable
internal fun rememberReaderFamily(model: AppModel, look: ReaderLook, display: Boolean): FontFamily? {
    val name = look.ownFont ?: return null
    LaunchedEffect(name, display) { ReaderTypefaces.load(model, display, name) }
    return ReaderTypefaces.family(name)
}
