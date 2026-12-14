package wordperch.ui.screens.notebook

import androidx.compose.runtime.Composable
import org.jetbrains.compose.resources.StringResource
import wordperch.client.Highlight
import wordperch.client.HighlightFilter
import wordperch.client.HighlightPage
import wordperch.ui.screens.i18n.pluralStringResource
import wordperch.ui.screens.i18n.stringResource
import wordperch.ui.screens.resources.*

/** How far back the Highlights view looks (#143). */
internal enum class HighlightWhen(val label: StringResource, val days: Int?) {
    ANY(Res.string.notes_highlights_any_time, null), WEEK(Res.string.notes_highlights_past_week, 7),
    MONTH(Res.string.notes_highlights_past_month, 30), YEAR(Res.string.notes_highlights_past_year, 365);

    /** The start of this span, in epoch seconds, as of [now]; null for any time. */
    fun from(now: Long): Long? = days?.let { now - it * 86_400L }
}

/** What the reader chose in the Highlights view, as the server's filter. */
internal fun highlightFilter(query: String, book: String?, tag: String?, span: HighlightWhen, now: Long) =
    HighlightFilter(query.trim(), book, tag, span.from(now))

/** The pages loaded so far, kept together, with the books and tags the first page brought. */
internal data class HighlightList(
    val highlights: List<Highlight> = emptyList(), val next: String? = null, val total: Int = 0,
    val books: List<wordperch.client.HighlightBook> = emptyList(), val tags: List<String> = emptyList(),
) {
    /** [page] after these; a highlight already shown isn't shown twice. */
    fun plus(page: HighlightPage): HighlightList {
        val seen = highlights.mapTo(HashSet()) { it.id }
        return copy(highlights = highlights + page.highlights.filter { it.id !in seen }, next = page.next, total = page.total)
    }
    companion object {
        fun first(page: HighlightPage) = HighlightList(page.highlights, page.next, page.total, page.books, page.tags)
    }
}

/** "3 highlights in 2 books", or how many of the reader's highlights a search found. */
@Composable
internal fun highlightsLine(list: HighlightList, filtered: Boolean): String {
    val n = list.total
    if (n == 0) return stringResource(if (filtered) Res.string.notes_highlights_no_matches else Res.string.notes_highlights_none_yet)
    if (filtered) return pluralStringResource(Res.plurals.notes_highlights_found, n, n)
    val books = list.books.size
    return stringResource(Res.string.notes_highlights_line, pluralStringResource(Res.plurals.notes_highlights_count, n, n),
        pluralStringResource(Res.plurals.notes_highlights_books, books, books))
}

/** Where a highlight sits: its chapter and the day it was made, as "Chapter 4 · Mar 3". */
@Composable
internal fun highlightPlace(h: Highlight, today: Long): String =
    listOfNotNull(h.chapter?.let { stringResource(Res.string.notes_chapter, it) },
        wordperch.ui.screens.settings.statsDate(h.createdAt.floorDiv(86_400L), today)).joinToString("  ·  ")

private val tagWord = Regex("(?<![\\p{L}\\p{N}_&])#[\\p{L}\\p{N}][\\p{L}\\p{N}_-]{0,39}")

/** A note's words without its `#tags`, which the Highlights view shows as links of their own. */
internal fun withoutTags(note: String): String =
    note.lines().map { tagWord.replace(it, "").replace(Regex("[ \\t]{2,}"), " ").trim() }
        .joinToString("\n").replace(Regex("\n{3,}"), "\n\n").trim()
