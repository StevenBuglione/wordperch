package wordperch.server.library

import kotlinx.serialization.Serializable
import java.sql.Connection

/** One of the reader's own highlights, with the words they wrote on it, as the Highlights view lists it (#143). */
@Serializable
internal data class HighlightEntry(
    val id: String,
    val bookId: String,
    val bookTitle: String,
    /** The chapter's number in reading order, when the passage is in a numbered chapter. */
    val chapter: Int? = null,
    /** resource#offset of the passage; absent while the note waits for its passage in a changed file. */
    val href: String? = null,
    val quote: String,
    /** The reader's own words on it; empty for a plain highlight. */
    val note: String = "",
    /** The note's `#tags`, lower-cased, in the order written. */
    val tags: List<String> = emptyList(),
    val createdAt: Long,
    val updatedAt: Long,
)

@Serializable
internal data class HighlightBookCount(val id: String, val title: String, val count: Int)

@Serializable
internal data class HighlightPage(
    val highlights: List<HighlightEntry>,
    /** Pass back as `cursor` for the next page; absent on the last one. */
    val next: String? = null,
    /** Every highlight the filter matches, on all pages. */
    val total: Int = 0,
    /** On the first page only: each book the reader has highlighted in, with how many, for the book filter. */
    val books: List<HighlightBookCount> = emptyList(),
    /** On the first page only: the reader's tags, most used first, for the tag filter. */
    val tags: List<String> = emptyList(),
)

/**
 * What the reader is looking for. [q] matches the passage, the reader's words, the book's title and its chapter, every
 * word of it; a `#word` in it is a tag. [from] and [to] are epoch seconds, [from] included and [to] not.
 */
@Serializable
internal data class HighlightFilter(
    val q: String = "", val book: String? = null, val tag: String? = null, val from: Long? = null, val to: Long? = null,
) {
    fun checked(): HighlightFilter {
        if (q.length > 200 || (book != null && book.length !in 1..64) || (tag != null && tag.removePrefix("#").length !in 1..40) ||
            (from != null && from < 0) || (to != null && to < 0) || (from != null && to != null && to <= from)) throw ReaderFailure("invalid_highlight_query")
        return copy(q = q.trim(), tag = tag?.removePrefix("#")?.lowercase())
    }
}

@Serializable
internal data class HighlightExportRequest(val format: String, val filter: HighlightFilter = HighlightFilter()) {
    fun checked(): HighlightExportRequest {
        if (format !in FORMATS) throw ReaderFailure("invalid_export")
        return copy(filter = filter.checked())
    }
    companion object { val FORMATS = setOf("markdown", "csv") }
}

/** The reader's highlights across every book (#143): searched, filtered and paged on the server, and exported. */
internal object HighlightStore {
    const val PAGE = 50
    /** A reader with more highlights than this has the newest searched and exported. */
    private const val MOST = 50_000

    private val tagPattern = Regex("(?<![\\p{L}\\p{N}_&])#([\\p{L}\\p{N}][\\p{L}\\p{N}_-]{0,39})")
    fun tagsOf(body: String): List<String> = tagPattern.findAll(body).map { it.groupValues[1].lowercase() }.distinct().toList()

    /** Every highlight of the reader's that [filter] matches, newest first. */
    fun matching(db: Connection, principal: String, filter: HighlightFilter): List<HighlightEntry> {
        val sql = buildString {
            append("""SELECT n.id, n.book_id, n.href, n.start_offset, n.quote, n.body, n.chapter, n.created_at, n.updated_at, n.placement,
                (SELECT title FROM catalog_book c WHERE c.book_id = n.book_id LIMIT 1)
                FROM reader_note n WHERE n.principal_id=?""")
            if (filter.book != null) append(" AND n.book_id=?")
            if (filter.from != null) append(" AND n.created_at>=?")
            if (filter.to != null) append(" AND n.created_at<?")
            append(" ORDER BY n.created_at DESC, n.id LIMIT ?")
        }
        val rows = db.prepareStatement(sql).use { st ->
            var i = 0
            st.setString(++i, principal)
            filter.book?.let { st.setString(++i, it) }
            filter.from?.let { st.setLong(++i, it) }
            filter.to?.let { st.setLong(++i, it) }
            st.setInt(++i, MOST)
            st.executeQuery().use { r ->
                buildList {
                    while (r.next()) {
                        val body = r.getString(6)
                        add(HighlightEntry(
                            id = r.getString(1), bookId = r.getString(2), bookTitle = r.getString(11) ?: "A book no longer on the server",
                            chapter = r.getInt(7).takeIf { !r.wasNull() },
                            href = if (r.getString(10) == null) "${r.getString(3)}#${r.getInt(4)}" else null,
                            quote = r.getString(5), note = body, tags = tagsOf(body),
                            createdAt = r.getLong(8), updatedAt = r.getLong(9),
                        ))
                    }
                }
            }
        }
        val words = filter.q.lowercase().split(Regex("\\s+")).filter { it.isNotEmpty() }
        val tags = words.filter { it.startsWith("#") && it.length > 1 }.map { it.drop(1) } + listOfNotNull(filter.tag)
        val terms = words.filterNot { it.startsWith("#") && it.length > 1 }
        if (tags.isEmpty() && terms.isEmpty()) return rows
        return rows.filter { h ->
            val text by lazy { listOfNotNull(h.quote, h.note, h.bookTitle, h.chapter?.let { "chapter $it" }).joinToString(" ").lowercase() }
            tags.all { it in h.tags } && terms.all { it in text }
        }
    }

    /** A page of [filter]'s highlights after [cursor] (from the page before), with the facets on the first. */
    fun page(db: Connection, principal: String, filter: HighlightFilter, cursor: String?, limit: Int = PAGE): HighlightPage {
        val after = cursor?.let { parseCursor(it) }
        val all = matching(db, principal, filter)
        val start = if (after == null) 0 else all.indexOfFirst { h ->
            h.createdAt < after.first || (h.createdAt == after.first && h.id > after.second)
        }.let { if (it < 0) all.size else it }
        val shown = all.subList(start, minOf(all.size, start + limit))
        val next = if (start + shown.size < all.size) shown.lastOrNull()?.let { "${it.createdAt}.${it.id}" } else null
        if (after != null) return HighlightPage(shown, next, all.size)
        // The filters offer every book and tag the reader has, whatever this search narrowed to.
        val everything = if (filter == HighlightFilter()) all else matching(db, principal, HighlightFilter())
        val books = everything.groupBy { it.bookId }.map { (id, hs) -> HighlightBookCount(id, hs.first().bookTitle, hs.size) }
            .sortedWith(compareBy<HighlightBookCount> { it.title.lowercase() }.thenBy { it.id })
        val tags = everything.flatMap { it.tags }.groupingBy { it }.eachCount().entries
            .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key }).map { it.key }.take(100)
        return HighlightPage(shown, next, all.size, books, tags)
    }

    private fun parseCursor(cursor: String): Pair<Long, String> {
        val at = cursor.substringBefore('.').toLongOrNull()
        val id = cursor.substringAfter('.', "")
        if (at == null || id.length !in 1..64 || cursor.length > 96) throw ReaderFailure("invalid_highlight_query")
        return at to id
    }

    /** [highlights] as Markdown: a section per book, each passage quoted with the reader's words and tags under it. */
    fun markdown(highlights: List<HighlightEntry>, filter: HighlightFilter, now: Long): String = buildString {
        append("# Highlights\n\n")
        val about = listOfNotNull(
            filter.q.takeIf { it.isNotEmpty() }?.let { "matching “$it”" },
            filter.tag?.let { "tagged #$it" },
            filter.from?.let { "from ${day(it)}" },
            filter.to?.let { "before ${day(it)}" },
        )
        append("${highlights.size} ${if (highlights.size == 1) "highlight" else "highlights"}")
        if (about.isNotEmpty()) append(", ").append(about.joinToString(", "))
        append(". Exported from WordPerch on ${day(now)}.\n")
        for ((_, hs) in highlights.groupBy { it.bookId }) {
            append("\n## ${oneLine(hs.first().bookTitle)}\n")
            for (h in hs.sortedWith(compareBy<HighlightEntry> { it.chapter ?: Int.MAX_VALUE }.thenBy { it.createdAt })) {
                append("\n")
                h.quote.trim().lines().forEach { append("> ").append(it.trimEnd()).append('\n') }
                val note = h.note.trim()
                if (note.isNotEmpty()) append("\n").append(note).append('\n')
                append("\n— ").append(listOfNotNull(h.chapter?.let { "Chapter $it" }, day(h.createdAt)).joinToString(" · ")).append('\n')
            }
        }
    }

    /** [highlights] as CSV (RFC 4180), one row each, for a spreadsheet. */
    fun csv(highlights: List<HighlightEntry>): String = buildString {
        append("Book,Chapter,Highlight,Note,Tags,Created,Updated\r\n")
        for (h in highlights) {
            append(listOf(h.bookTitle, h.chapter?.toString().orEmpty(), h.quote, h.note, h.tags.joinToString(" ") { "#$it" },
                instant(h.createdAt), instant(h.updatedAt)).joinToString(",") { cell(it) }).append("\r\n")
        }
    }

    private fun cell(value: String): String {
        // A cell a spreadsheet would read as a formula starts with a quote mark instead.
        val safe = if (value.isNotEmpty() && value[0] in "=+-@\t\r") "'$value" else value
        return if (safe.any { it == ',' || it == '"' || it == '\n' || it == '\r' } || safe != value) "\"" + safe.replace("\"", "\"\"") + "\"" else safe
    }
    private fun oneLine(s: String) = s.replace(Regex("\\s+"), " ").trim()
    private fun day(at: Long) = java.time.LocalDate.ofInstant(java.time.Instant.ofEpochSecond(at), java.time.ZoneOffset.UTC).toString()
    private fun instant(at: Long) = java.time.Instant.ofEpochSecond(at).toString()
}
