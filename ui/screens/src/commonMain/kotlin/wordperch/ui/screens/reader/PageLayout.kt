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
import kotlinx.serialization.json.Json
import wordperch.reader.ReaderFonts
import wordperch.ui.screens.AppModel
import wordperch.ui.screens.Session
import kotlin.io.encoding.Base64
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
    /** Whose fonts these are: another reader signing in, or the app starting again, starts again. */
    private var owner: String? = null
    private var app: AppModel? = null
    private val json = Json { ignoreUnknownKeys = true }

    /** The reader signed in here, whose fonts this device keeps for reading offline; none on a TV, which keeps no books (#93). */
    private fun keeper(model: AppModel, display: Boolean) = if (display) null else (model.session as? Session.Reader)?.profile?.id

    private fun forOwner(model: AppModel, display: Boolean) {
        val who = (model.session as? Session.Reader)?.profile?.id ?: if (display) "display" else null
        if (who != owner || model !== app) { owner = who; app = model; fonts = null; families.clear() }
    }

    suspend fun refresh(model: AppModel, display: Boolean): ReaderFonts? {
        forOwner(model, display)
        val keeper = keeper(model, display)
        val files = model.platform.files
        val now = model.client?.let { c -> runCatching { c.fonts(display) }.getOrNull() }
        if (now == null) {
            // Offline: the list this device kept, so a page still finds the typeface it's set in.
            if (fonts == null && keeper != null) fonts = files.load(listFile(keeper))?.let { runCatching { json.decodeFromString<ReaderFonts>(it) }.getOrNull() }
            return fonts
        }
        val before = fonts
        fonts = now
        // A renamed or removed typeface is built again from what the server has now.
        for (name in families.keys.toList()) if (before?.families?.get(name)?.map { it.id } != now.families[name]?.map { it.id }) families.remove(name)
        if (keeper != null) {
            files.store(listFile(keeper), json.encodeToString(now))
            // Files removed on the server go from this device too.
            val ids = now.fonts.map { it.id }.toSet()
            val kept = keptIds(model, keeper)
            for (id in kept - ids) files.delete(fontFile(id))
            if ((kept - ids).isNotEmpty()) keep(model, keeper, kept intersect ids)
        }
        return now
    }

    suspend fun load(model: AppModel, display: Boolean, name: String) {
        forOwner(model, display)
        if (name in families || !pending.add(name)) return
        try {
            val list = fonts?.takeIf { name in it.families } ?: refresh(model, display) ?: return
            val keeper = keeper(model, display)
            val faces = list.families[name].orEmpty().mapNotNull { f -> bytes(model, display, keeper, f.id)?.let { model.platform.font(f.id, it, f.weight, f.italic) } }
            if (faces.isNotEmpty()) families[name] = FontFamily(faces)
        } finally {
            pending.remove(name)
        }
    }

    /**
     * A font file's bytes: kept on this device once read, so the typeface a page is set in works offline (#93). A file's
     * id never names other bytes, so a kept copy is always current.
     */
    private suspend fun bytes(model: AppModel, display: Boolean, keeper: String?, id: String): ByteArray? {
        val files = model.platform.files
        if (keeper != null) files.load(fontFile(id))?.let { kept -> runCatching { Base64.decode(kept) }.getOrNull()?.let { return it } }
        val read = model.client?.let { c -> runCatching { c.fontFile(id, display) }.getOrNull() } ?: return null
        if (keeper != null && files.store(fontFile(id), Base64.encode(read))) keep(model, keeper, keptIds(model, keeper) + id)
        return read
    }

    private fun listFile(reader: String) = "fonts-$reader.json"
    private fun fontFile(id: String) = "$id.font"
    private fun keptIds(model: AppModel, reader: String) = model.platform.store.get("fonts.kept.$reader").orEmpty().split(',').filter { it.isNotBlank() }.toSet()
    private fun keep(model: AppModel, reader: String, ids: Set<String>) = model.platform.store.put("fonts.kept.$reader", ids.sorted().joinToString(","))

    fun family(name: String): FontFamily? = families[name]

    /**
     * A typeface choice as it's called now. A choice of the reader's own keeps its files' ids ("font:" name "|" ids), so a
     * book set in a typeface follows it when it's renamed, on this device or another, and never picks up a new typeface
     * that later takes the old name (#144). A typeface whose files are all gone is Newsreader again, as removing promises.
     */
    fun current(choice: String): String {
        if (!choice.startsWith("font:")) return choice
        val name = choice.removePrefix("font:").substringBefore('|')
        val ids = choice.substringAfter('|', "").split(',').filter { it.isNotEmpty() }
        val list = fonts ?: return "font:$name"
        if (ids.isEmpty()) return "font:$name"
        return ids.firstNotNullOfOrNull { id -> list.fonts.firstOrNull { it.id == id }?.family }?.let { "font:$it" } ?: "newsreader"
    }

    /** The choice to keep for [choice]: one of the reader's own typefaces with its files' ids, so renames find it. */
    fun stamp(choice: String): String {
        if (!choice.startsWith("font:")) return choice
        val name = current(choice).removePrefix("font:")
        val ids = fonts?.families?.get(name)?.map { it.id }.orEmpty()
        return if (ids.isEmpty()) choice else "font:$name|${ids.joinToString(",")}"
    }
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
