package wordperch.ui.screens.reader

import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.produceState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.BaselineShift
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.jetbrains.compose.resources.ExperimentalResourceApi
import org.jetbrains.compose.resources.decodeToImageBitmap
import wordperch.client.ReadingMark
import wordperch.client.WordPerchClient
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.Res
import wordperch.ui.screens.resources.reader_rich_picture

/*
 * Rich typography (F-07): a book's headings, italics and bold, note numbers that open their note, pictures, and a
 * large first letter at a chapter's opening. The server describes them beside the text; the text itself, and so
 * every note and position anchored in it, is unchanged.
 */

/** How one paragraph of a chapter is set. */
internal class Setting(
    /** 1 to 6 for a heading, null for body text. */
    val heading: Int?,
    val spans: List<Pair<IntRange, SpanStyle>>,
    /** Note numbers in the paragraph (ranges of its text) and each note's words. */
    val notes: List<Pair<IntRange, String>>,
    /** Pictures that stand before this paragraph. */
    val figures: List<ReadingMark>,
    /** Part of an epigraph: set apart, in italics, a little smaller. */
    val epigraph: Boolean = false,
)

/** Where a chapter's first body paragraph starts: after the headings and epigraph it opens with. */
internal fun firstBody(marks: List<ReadingMark>): Int {
    var at = 0
    for (m in marks.filter { it.kind == "heading" || it.kind == "epigraph" }.sortedBy { it.start }) if (m.start <= at + 2) at = m.end + 2 else break
    return at
}

/** An epigraph's words beside body text of [size]. */
internal fun epigraphSize(size: Float) = size * 0.92f

/** The setting for the paragraph at [start] to [end] (offsets in its chapter) with words [text]. */
internal fun setting(start: Int, end: Int, text: String, marks: List<ReadingMark>?, size: Float, note: Color, dropCaps: Boolean): Setting {
    if (marks.isNullOrEmpty()) return Setting(null, emptyList(), emptyList(), emptyList())
    val heading = marks.firstOrNull { it.kind == "heading" && it.start <= start && it.end >= end }?.let { it.level ?: 2 }
    val epigraph = heading == null && marks.any { it.kind == "epigraph" && it.start <= start && it.end >= end }
    val spans = ArrayList<Pair<IntRange, SpanStyle>>()
    val notes = ArrayList<Pair<IntRange, String>>()
    for (m in marks) {
        if (m.end <= start || m.start >= end || m.end <= m.start) continue
        val range = (maxOf(m.start, start) - start) until (minOf(m.end, end) - start)
        when (m.kind) {
            "em" -> spans += range to SpanStyle(fontStyle = FontStyle.Italic)
            "strong" -> spans += range to SpanStyle(fontWeight = FontWeight.SemiBold)
            "note" -> {
                spans += range to SpanStyle(baselineShift = BaselineShift.Superscript, fontSize = (size * 0.62f).sp, color = note, fontWeight = FontWeight.SemiBold)
                m.note?.let { notes += range to it }
            }
        }
    }
    // A chapter's opening paragraph begins with a large first letter, after any opening quote mark.
    if (dropCaps && heading == null && start == firstBody(marks) && text.length > 120) {
        val letter = text.indexOfFirst { it.isLetter() }
        if (letter in 0..2) spans += (0..letter) to SpanStyle(fontSize = (size * 2.3f).sp, fontWeight = FontWeight.Medium)
    }
    if (epigraph) spans.add(0, text.indices to SpanStyle(fontStyle = FontStyle.Italic))
    return Setting(heading, spans, notes, marks.filter { it.kind == "figure" && it.start == start }, epigraph)
}

/** The size of a heading's words beside body text of [size]. */
internal fun headingSize(level: Int, size: Float) = size * when (level) { 1 -> 1.45f; 2 -> 1.3f; 3 -> 1.18f; else -> 1.08f }

/** A picture from the book, as wide as the text and no taller than [max]. */
@OptIn(ExperimentalResourceApi::class)
@Composable
internal fun BookPicture(client: WordPerchClient, edition: String, figure: ReadingMark, max: androidx.compose.ui.unit.Dp = 520.dp, display: Boolean = false) {
    val path = figure.image ?: return
    val image by produceState<ImageBitmap?>(pictures[path], path) {
        if (value == null) value = runCatching { client.bookImage(edition, path, display)?.decodeToImageBitmap() }.getOrNull()?.also { pictures[path] = it }
    }
    val shown = image ?: return
    Image(shown, figure.alt ?: stringResource(Res.string.reader_rich_picture), Modifier.fillMaxWidth().heightIn(max = max).padding(vertical = 8.dp), contentScale = ContentScale.Fit)
}

/** Pictures this run has drawn, by their place in the book. */
private val pictures = object {
    private val kept = LinkedHashMap<String, ImageBitmap>()
    operator fun get(path: String) = kept[path]
    operator fun set(path: String, image: ImageBitmap) {
        kept.remove(path); kept[path] = image
        while (kept.size > 24) kept.remove(kept.keys.first())
    }
}

/**
 * A note opened from its number (F-11): its words, where on screen the number was ([y], in the reader's own
 * coordinates), and the paragraph that holds the number, which takes focus back when the note closes.
 */
internal class OpenNote(val words: String, val y: Float, val back: androidx.compose.ui.focus.FocusRequester?)
