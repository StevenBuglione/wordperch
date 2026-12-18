package wordperch.server.display

import wordperch.server.assistant.*
import wordperch.server.content.*
import wordperch.server.metadata.*

import java.sql.Connection
import wordperch.server.library.ReaderFailure
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive

@Serializable
internal data class DisplayCinemaBook(
    val id: String,
    val title: String,
    val library: String,
    val author: String? = null,
    val editionId: String? = null,
    val sectionHref: String? = null,
    val progressPercent: Int = 0,
    val coverPath: String,
    /** The chapter the reader is in, counting chapter-length sections from 1. */
    val chapter: Int? = null,
    val chapters: Int? = null,
    /** Reading time left and in all, at [READING_CHARS_PER_MINUTE], for clients before the reader's own speed (#181). */
    val minutesLeft: Int? = null,
    val minutes: Int? = null,
    /** Words left and in all: clients turn them into time at the reader's own Reading speed (#181). */
    val wordsLeft: Int? = null,
    val words: Int? = null,
    /** Another reader lent the book to this one (#100): from whom, and until when. */
    val loan: wordperch.server.library.BorrowedLoan? = null,
    /** A line about where the book falls, such as "Book 4 isn't in your library" under Next in your series (#136). */
    val note: String? = null,
)

/** One card under "Since you last read": a recap, the cast, a quiz or new notes. */
@Serializable
internal data class DisplayCatchUp(val kind: String, val title: String, val body: String)

@Serializable
internal data class DisplayCinemaNote(
    val id: String,
    val title: String,
    val bookTitle: String,
    val chapter: String,
    val body: String,
    val createdAt: Long,
    /** "highlight" or "note" for the reader's own, written while reading; "study" for a saved study note. */
    val kind: String = "study",
    /** The passage a highlight or note marks. */
    val quote: String? = null,
    val bookId: String? = null,
    val href: String? = null,
    val revision: Int? = null,
    val review: wordperch.study.CardReview? = null,
    /** A reader's note whose passage isn't in the edition they read: "review" (anchored to another edition) or "left". */
    val placement: String? = null,
)

@Serializable
internal data class NotebookPage(val notes: List<DisplayCinemaNote>, val more: Boolean, val forms: Map<String, List<String>> = emptyMap())

/** A reader's highlight or note as the Notebook and the Book page list it. */
private fun readerNoteCard(n: wordperch.server.library.ReaderNote, bookTitle: String) = DisplayCinemaNote(
    id = n.id,
    title = n.chapter?.let { "Chapter $it" } ?: "Highlight",
    bookTitle = bookTitle,
    chapter = n.chapter?.let { "Chapter $it" } ?: n.href,
    body = n.body,
    createdAt = n.updatedAt,
    kind = if (n.body.isBlank()) "highlight" else "note",
    quote = n.quote,
    bookId = n.bookId,
    href = if (n.placement == null) "${n.href}#${n.start}" else null,
    revision = n.revision,
    placement = n.placement,
)

@Serializable
internal data class DisplayCinemaHome(
    /** The paired display's name; absent when a signed-in reader asks. */
    val deviceName: String? = null,
    val readerName: String,
    val canRead: Boolean,
    val featured: DisplayCinemaBook? = null,
    val books: List<DisplayCinemaBook>,
    val notes: List<DisplayCinemaNote>,
    /** Always null: presenting on a display was retired in M10 (D4). Kept for older TV builds. */
    val presentation: DisplayPresentationView? = null,
    /** Other books in progress, most recent first. */
    val reading: List<DisplayCinemaBook> = emptyList(),
    /** Books the reader queued to read next, newest first. */
    val upNext: List<DisplayCinemaBook> = emptyList(),
    /** Spoiler-safe ways back into [featured]. */
    val catchUp: List<DisplayCatchUp> = emptyList(),
    /** The sentence where the reader stopped in [featured], to pick the thread back up. */
    val passage: DisplayPassage? = null,
    /** Home's curated rows (#99), each with at least three books, in the order Home shows them. */
    val shelves: List<DisplayCinemaShelf> = emptyList(),
    /** The server can't reach the library: only books the reader may still read offline are listed (#93). */
    val libraryOffline: Boolean = false,
    /** The reader's Kavita account can see no library on this server, as against a library with no books yet (#196). */
    val noLibrary: Boolean = false,
)

/**
 * A curated Home row: [id] is "series", "authors", "short", "shelf", "because" or "season". [why] is its "Why this row"
 * line. Themed rows all have the id "season", told apart by [theme]; [accent] is a design token's theme accent, and a
 * [lead] row shows right after Continue reading.
 */
@Serializable
internal data class DisplayCinemaShelf(
    val id: String, val title: String, val why: String? = null, val theme: String? = null, val accent: String? = null,
    val lead: Boolean = false, val books: List<DisplayCinemaBook>,
)

@Serializable
internal data class DisplayPassage(val text: String, val chapter: Int? = null)

/**
 * The sentence at [offset] in a section, at least a line long and at most a few. It is text the
 * reader has reached, so it never spoils what comes next.
 */
internal fun passageAt(db: Connection, editionId: String, href: String, offset: Int): String? {
    val text = db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use { stmt ->
        stmt.setString(1, editionId)
        stmt.setString(2, href)
        stmt.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    } ?: return null
    if (text.isBlank()) return null
    val at = offset.coerceIn(0, text.length)
    fun isEnd(i: Int) = text[i] in ".!?\n" && (i + 1 >= text.length || text[i + 1].isWhitespace() || text[i + 1] in "\"”’)")
    var start = at
    while (start > 0 && !isEnd(start - 1)) start--
    var end = at
    while (end < text.length && (end - start < 40 || !isEnd(end))) end++
    if (end < text.length) end++
    while (end < text.length && text[end] in "\"”’)") end++
    var passage = text.substring(start, end).replace(Regex("\\s+"), " ").trim()
    if (passage.length > 240) passage = passage.take(240).substringBeforeLast(' ') + "…"
    return passage.takeIf { it.length >= 12 }
}

@Serializable
internal data class DisplaySectionInfo(
    val href: String,
    val index: Int,
    val length: Int,
    /** Chapter number for chapter-length sections; front and back matter have none. */
    val chapter: Int? = null,
    val minutes: Int = 0,
    val notes: Int = 0,
    /** Words in the section, for time at the reader's own Reading speed (#181). */
    val words: Int = 0,
    /** Whether the reader completed this section (#181): with Complete chapter, at the end in playback, or read through. */
    val completed: Boolean = false,
)

/** A steady reading pace, about 250 words a minute, for time estimates. */
internal const val READING_CHARS_PER_MINUTE = 1500
/** Sections shorter than this are front or back matter, not chapters. */
internal const val CHAPTER_MIN_CHARS = 1000

internal fun minutesFor(chars: Long): Int = ((chars + READING_CHARS_PER_MINUTE - 1) / READING_CHARS_PER_MINUTE).toInt()

/**
 * Each section's href, length and words, in spine order. A word is counted at each space, line break or tab after the
 * first: close enough for a time estimate, and SQLite counts it without the text leaving the database.
 */
internal fun sectionWords(db: Connection, editionId: String): List<Triple<String, Long, Long>> {
    val out = ArrayList<Triple<String, Long, Long>>()
    db.prepareStatement("""SELECT href, LENGTH(text),
        CASE WHEN LENGTH(t) = 0 THEN 0 ELSE 1 + LENGTH(t) - LENGTH(REPLACE(REPLACE(REPLACE(t, ' ', ''), char(10), ''), char(9), '')) END
        FROM (SELECT href, text, TRIM(text, ' ' || char(9) || char(10) || char(13)) AS t, rowid AS r FROM reading_resource WHERE edition_id=?)
        ORDER BY r""").use { stmt ->
        stmt.setString(1, editionId)
        stmt.executeQuery().use { rows ->
            while (rows.next()) out.add(Triple(rows.getString(1), rows.getLong(2).coerceAtLeast(0L), rows.getLong(3).coerceAtLeast(0L)))
        }
    }
    return out
}

/** Where a position sits in an edition: percent, chapter, and time and words left. */
internal data class ReadingPosition(
    val percent: Int, val chapter: Int?, val chapters: Int, val minutesLeft: Int, val minutes: Int,
    val wordsLeft: Int = 0, val words: Int = 0,
)

internal fun readingPosition(db: Connection, editionId: String, href: String?, offset: Int): ReadingPosition {
    val sections = sectionWords(db, editionId)
    val total = sections.sumOf { it.second }
    val words = sections.sumOf { it.third }
    val chapters = sections.count { it.second >= CHAPTER_MIN_CHARS }
    if (href == null || sections.none { it.first == href }) return ReadingPosition(0, null, chapters, minutesFor(total), minutesFor(total), words.toInt(), words.toInt())
    var read = 0L
    var wordsRead = 0L
    var chapter = 0
    for ((h, len, w) in sections) {
        if (len >= CHAPTER_MIN_CHARS) chapter++
        if (h == href) {
            val into = offset.toLong().coerceIn(0L, len)
            read += into
            if (len > 0) wordsRead += w * into / len
            break
        }
        read += len
        wordsRead += w
    }
    // A scanned PDF has pages but no text: how far in is how many of its pages come before this one (#124).
    val percent = if (total <= 0L) sections.indexOfFirst { it.first == href } * 100 / sections.size
        else ((read * 100L) / total).toInt().coerceIn(0, 100)
    return ReadingPosition(percent, chapter.coerceAtLeast(1), chapters, minutesFor(total - read), minutesFor(total),
        (words - wordsRead).toInt().coerceAtLeast(0), words.toInt())
}

@Serializable
internal data class DisplayBookOpen(
    val editionId: String,
    val title: String,
    val author: String? = null,
    val href: String,
    val offset: Int,
    val sections: List<DisplaySectionInfo>,
    val text: String,
    val sha256: String,
    /** The saved place's revision, which the TV saves against so it never overwrites a further place unseen. */
    val revision: Int = 0,
    /** As for [wordperch.server.content.ReadingCopy.layout]: whether this is a PDF with pages to show (#124). */
    val layout: String? = null,
)

@Serializable
internal data class DisplaySectionContent(val href: String, val text: String, val sha256: String)

@Serializable
internal data class DisplayProgressSave(
    val href: String, val offset: Int,
    /** The revision this TV last saw; when another device has saved since, nothing is written. Older TVs send none. */
    val expectedRevision: Int? = null,
)

/** What a TV's save did: [saved], or not because another device moved on to [checkpoint]. */
@Serializable
internal data class DisplaySaveReply(val saved: Boolean, val checkpoint: wordperch.server.reading.Checkpoint)

@Serializable
internal data class DisplayEnrichmentItem(
    val fieldKey: String,
    val title: String,
    val category: String,
    val valueText: String,
    val quote: String,
    val quoteHref: String,
)

@Serializable
internal data class DisplayBookDetail(
    val book: DisplayCinemaBook,
    val canRead: Boolean,
    val sections: List<DisplaySectionInfo>,
    val enrichments: List<DisplayEnrichmentItem>,
    val notes: List<DisplayCinemaNote>,
    /** What the library says about the book, when it says anything. */
    val about: DisplayBookAbout? = null,
    /** The Kavita series the book is part of, when it holds several, with each of its books. */
    val series: DisplayBookSeries? = null,
)

@Serializable
internal data class DisplayBookSeries(val id: wordperch.library.ProviderId, val name: String, val number: Double? = null, val books: List<wordperch.server.library.ShelfBook>)

/** A book's description from the library: never from the text, so it holds no spoilers WordPerch made. */
@Serializable
internal data class DisplayBookAbout(
    val summary: String? = null,
    val genres: List<String> = emptyList(),
    val year: Int? = null,
    val writers: List<String> = emptyList(),
    val language: String? = null,
    val isbn: String? = null,
    val pages: Int? = null,
    val words: Long? = null,
)

internal fun enrichmentCategory(fieldKey: String): String = when {
    fieldKey.contains("recap", ignoreCase = true) || fieldKey.contains("summary", ignoreCase = true) -> "Chapter recap"
    fieldKey.contains("cast", ignoreCase = true) || fieldKey.contains("character", ignoreCase = true) -> "The cast"
    fieldKey.contains("quiz", ignoreCase = true) || fieldKey.contains("question", ignoreCase = true) -> "Chapter quiz"
    else -> "Book guide"
}

internal fun loadBookDetail(
    db: Connection,
    principal: String,
    book: DisplayCinemaBook,
    canRead: Boolean,
): DisplayBookDetail {
    val editionId = book.editionId
    val sections = if (editionId != null) {
        val noteCounts = HashMap<String, Int>()
        db.prepareStatement("SELECT href, COUNT(*) FROM saved_study_note WHERE principal_id = ? AND edition_id = ? GROUP BY href").use { stmt ->
            stmt.setString(1, principal)
            stmt.setString(2, editionId)
            stmt.executeQuery().use { rows -> while (rows.next()) noteCounts[rows.getString(1)] = rows.getInt(2) }
        }
        // The reader's own highlights and notes count in their chapter too.
        db.prepareStatement("SELECT href, COUNT(*) FROM reader_note WHERE principal_id = ? AND book_id = ? GROUP BY href").use { stmt ->
            stmt.setString(1, principal)
            stmt.setString(2, book.id)
            stmt.executeQuery().use { rows -> while (rows.next()) noteCounts.merge(rows.getString(1), rows.getInt(2), Int::plus) }
        }
        val done = wordperch.server.reading.completedHrefs(db, principal, editionId)
        val list = ArrayList<DisplaySectionInfo>()
        var idx = 0
        var chapter = 0
        for ((href, len, words) in sectionWords(db, editionId)) {
            val length = len.toInt()
            val number = if (length >= CHAPTER_MIN_CHARS) ++chapter else null
            list.add(DisplaySectionInfo(href, idx++, length, number, minutesFor(len), noteCounts[href] ?: 0, words.toInt(), href in done))
        }
        list
    } else emptyList()

    val enrichments = if (editionId != null) {
        readEnrichments(db, principal, editionId, revealAllForCurator = false).fields.map { field ->
            DisplayEnrichmentItem(
                fieldKey = field.fieldKey,
                title = field.fieldKey.replace('_', ' ').replaceFirstChar { it.uppercase() },
                category = enrichmentCategory(field.fieldKey),
                valueText = field.valueText,
                quote = field.quote,
                quoteHref = field.quoteHref,
            )
        }
    } else emptyList()

    val notes = if (editionId != null) {
        val list = ArrayList<DisplayCinemaNote>()
        db.prepareStatement("""
            SELECT id, href, content, created_at
            FROM saved_study_note
            WHERE principal_id = ? AND edition_id = ?
            ORDER BY created_at DESC
            LIMIT 24
        """).use { stmt ->
            stmt.setString(1, principal)
            stmt.setString(2, editionId)
            stmt.executeQuery().use { rows ->
                while (rows.next()) {
                    val rawBody = rows.getString(3).trim()
                    val firstLine = rawBody.lineSequence().firstOrNull()?.trim()?.removePrefix("#")?.trim().orEmpty()
                    list.add(
                        DisplayCinemaNote(
                            id = rows.getString(1),
                            title = firstLine.ifEmpty { "Study note" }.take(80),
                            bookTitle = book.title,
                            chapter = rows.getString(2),
                            body = rawBody.take(480),
                            createdAt = rows.getLong(4),
                        )
                    )
                }
            }
        }
        wordperch.server.library.ReaderNoteStore.forBook(db, principal, book.id).forEach { list.add(readerNoteCard(it, book.title)) }
        list
    } else wordperch.server.library.ReaderNoteStore.forBook(db, principal, book.id).map { readerNoteCard(it, book.title) }

    return DisplayBookDetail(book, canRead, sections, enrichments, notes)
}

private val cinemaJson = Json { ignoreUnknownKeys = true }

internal data class EditionSummary(
    val editionId: String,
    val author: String?,
    val sectionHref: String?,
    val progressPercent: Int,
    val hasCheckpoint: Boolean,
    val position: ReadingPosition? = null,
    /** Larger is more recent: the last saved position's receipt order. */
    val recency: Long = 0,
    /** The saved position's offset in [sectionHref]. */
    val offset: Int = 0,
    /** When the position was saved, in Unix seconds; 0 for one saved before times were kept. */
    val savedAt: Long = 0,
)

internal fun loadEditionSummaries(db: Connection, principal: String, seriesIds: List<String>): Map<String, EditionSummary> {
    if (seriesIds.isEmpty()) return emptyMap()
    val result = LinkedHashMap<String, EditionSummary>()
    for (seriesId in seriesIds) {
        val edition = db.prepareStatement("""
            SELECT e.id, m.fields, c.href, c.utf16_offset, c.saved_at
            FROM reading_edition e
            LEFT JOIN edition_metadata m ON m.edition_id = e.id
            LEFT JOIN reading_checkpoint c ON c.edition_id = e.id AND c.principal_id = ?
            WHERE e.series_id = ?
            ORDER BY ${wordperch.server.library.FOREIGN_PAGES_SQL}, (c.revision IS NOT NULL) DESC, e.rowid DESC
            LIMIT 1
        """).use { stmt ->
            stmt.setString(1, principal)
            stmt.setString(2, seriesId)
            stmt.executeQuery().use { rows ->
                if (!rows.next()) null else {
                    val editionId = rows.getString(1)
                    val metaJson = rows.getString(2)
                    val ckHref = rows.getString(3)
                    val ckOffset = if (ckHref != null) rows.getInt(4) else 0
                    val author = metaJson?.let { raw ->
                        runCatching {
                            cinemaJson.parseToJsonElement(raw).jsonObject["creators"]?.jsonArray
                                ?.firstOrNull()?.jsonPrimitive?.content
                        }.getOrNull()
                    }
                    val position = readingPosition(db, editionId, ckHref, ckOffset)
                    val recency = if (ckHref == null) 0L else db.prepareStatement(
                        "SELECT COALESCE(MAX(rowid), 0) FROM reading_checkpoint_receipt WHERE principal_id = ? AND edition_id = ?",
                    ).use { r ->
                        r.setString(1, principal)
                        r.setString(2, editionId)
                        r.executeQuery().use { q -> if (q.next()) q.getLong(1) else 0L }
                    }
                    EditionSummary(editionId, author, ckHref, position.percent, ckHref != null, position, recency, ckOffset,
                        savedAt = if (ckHref != null) rows.getLong(5) else 0L)
                }
            }
        }
        if (edition != null) result[seriesId] = edition
    }
    return result
}

internal fun loadDisplayNotes(db: Connection, principal: String, limit: Int = 24,
                              before: Long = Long.MAX_VALUE, afterId: String = "", full: Boolean = false, now: Long = java.time.Instant.now().epochSecond): List<DisplayCinemaNote> {
    val notes = ArrayList<DisplayCinemaNote>()
    db.prepareStatement("""
        SELECT n.id, n.href, n.content, n.created_at, COALESCE(m.fields, '')
        FROM saved_study_note n
        LEFT JOIN edition_metadata m ON m.edition_id = n.edition_id
        WHERE n.principal_id = ?
        AND (n.created_at < ? OR (n.created_at = ? AND n.id > ?))
        ORDER BY n.created_at DESC, n.id
        LIMIT ?
    """).use { stmt ->
        stmt.setString(1, principal)
        stmt.setLong(2, before)
        stmt.setLong(3, before)
        stmt.setString(4, afterId)
        stmt.setInt(5, limit)
        stmt.executeQuery().use { rows ->
            while (rows.next()) {
                val rawBody = rows.getString(3).trim()
                val firstLine = rawBody.lineSequence().firstOrNull()?.trim()?.removePrefix("#")?.trim().orEmpty()
                val title = firstLine.ifEmpty { "Study note" }.take(80)
                val metaRaw = rows.getString(5)
                val bookTitle = if (metaRaw.isNotEmpty()) {
                    runCatching { cinemaJson.parseToJsonElement(metaRaw).jsonObject["title"]?.jsonPrimitive?.content }.getOrNull()
                } else null
                notes.add(
                    DisplayCinemaNote(
                        id = rows.getString(1),
                        title = title,
                        bookTitle = bookTitle ?: "Saved study note",
                        chapter = rows.getString(2),
                        body = if (full) rawBody else rawBody.take(360),
                        createdAt = rows.getLong(4),
                    )
                )
            }
        }
    }
    // Previously imported vault notes still belong in the reader’s notebook.
    db.prepareStatement("""
        SELECT id, vault_path, content_markdown, created_at
        FROM legacy_markdown_note
        WHERE principal_id = ? AND status = 'imported'
        AND (created_at < ? OR (created_at = ? AND id > ?))
        ORDER BY created_at DESC, id
        LIMIT ?
    """).use { stmt ->
        stmt.setString(1, principal)
        stmt.setLong(2, before)
        stmt.setLong(3, before)
        stmt.setString(4, afterId)
        stmt.setInt(5, limit)
        stmt.executeQuery().use { rows ->
            while (rows.next()) {
                val md = rows.getString(3).trim()
                val heading = md.lineSequence().firstOrNull { it.trim().startsWith("#") }
                    ?.trim()?.trimStart('#')?.trim()
                    ?: rows.getString(2).substringAfterLast('/').removeSuffix(".md")
                notes.add(
                    DisplayCinemaNote(
                        id = rows.getString(1),
                        title = heading.ifEmpty { "Note" }.take(80),
                        bookTitle = "Vault note",
                        chapter = rows.getString(2),
                        body = if (full) md else md.take(360),
                        createdAt = rows.getLong(4),
                    )
                )
            }
        }
    }
    // The reader's own highlights and notes, with each book's title from the catalog.
    val own = wordperch.server.library.ReaderNoteStore.recent(db, principal, limit, before, afterId)
    val titles = HashMap<String, String>()
    for (id in own.map { it.bookId }.distinct()) {
        db.prepareStatement("SELECT title FROM catalog_book WHERE book_id=? LIMIT 1").use {
            it.setString(1, id)
            it.executeQuery().use { r -> if (r.next()) titles[id] = r.getString(1) }
        }
    }
    val reviews = if (full) wordperch.server.library.CardReviews.page(db, principal, own, now) else emptyMap()
    own.forEach {
        notes.add(readerNoteCard(it, titles[it.bookId] ?: "A book").copy(review = reviews[it.id to it.revision]))
    }
    return notes.sortedWith(compareByDescending<DisplayCinemaNote> { it.createdAt }.thenBy { it.id }).take(limit)
}

/** A book as the home and detail screens show it, with its reading position when there is one. */
internal fun cinemaBook(id: String, title: String, library: String, summary: EditionSummary?, coverPath: String) = DisplayCinemaBook(
    id = id,
    title = title,
    library = library,
    author = summary?.author,
    editionId = summary?.editionId,
    sectionHref = summary?.sectionHref,
    progressPercent = summary?.progressPercent ?: 0,
    coverPath = coverPath,
    chapter = summary?.position?.chapter,
    chapters = summary?.position?.chapters,
    minutesLeft = summary?.position?.minutesLeft,
    minutes = summary?.position?.minutes,
    wordsLeft = summary?.position?.wordsLeft,
    words = summary?.position?.words,
)

/** [text] cut to at most [max] characters at a word, with an ellipsis when anything was cut. */
internal fun clip(text: String, max: Int): String {
    val t = text.replace(Regex("\\s+"), " ").trim()
    if (t.length <= max) return t
    val cut = t.take(max - 1).let { head -> head.substringBeforeLast(' ', head).trimEnd(',', ';', ':', ' ') }
    return "$cut…"
}

/** The recap, cast and quiz the reader may see so far, then their newest notes. */
internal fun catchUpFor(detail: DisplayBookDetail): List<DisplayCatchUp> {
    val cards = ArrayList<DisplayCatchUp>()
    for ((kind, title) in listOf("recap" to "Recap", "cast" to "Who's who", "quiz" to "Quick quiz")) {
        val item = detail.enrichments.firstOrNull { it.fieldKey.contains(kind, ignoreCase = true) ||
            (kind == "cast" && it.fieldKey.contains("character", ignoreCase = true)) } ?: continue
        cards.add(DisplayCatchUp(kind, title, clip(item.valueText, 160)))
    }
    if (detail.notes.isNotEmpty()) {
        val count = detail.notes.size
        val first = detail.notes.first()
        val line = clip(first.body.lineSequence().lastOrNull { it.isNotBlank() } ?: first.quote ?: first.title, 160)
        cards.add(DisplayCatchUp("notes", if (count == 1) "1 note" else "$count notes", line))
    }
    return cards
}

/**
 * Saves where a TV is in [edition]. With [DisplayProgressSave.expectedRevision], a place another device saved
 * since is kept, and comes back unsaved so the TV can offer to go there (F-12).
 */
internal fun saveTvPlace(db: java.sql.Connection, user: String, edition: String, input: DisplayProgressSave, savedBy: String?): DisplaySaveReply {
    val maxLen = db.prepareStatement("SELECT LENGTH(text) FROM reading_resource WHERE edition_id=? AND href=?").use { stmt ->
        stmt.setString(1, edition)
        stmt.setString(2, input.href)
        stmt.executeQuery().use { rows -> if (rows.next()) rows.getInt(1) else throw ReaderFailure("book_not_found") }
    }
    val current = wordperch.server.reading.checkpoint(db, user, edition)
    if (input.expectedRevision != null && current != null && current.revision != input.expectedRevision) {
        return DisplaySaveReply(false, current)
    }
    val safeOffset = input.offset.coerceIn(0, maxLen)
    db.prepareStatement("""
        INSERT INTO reading_checkpoint(principal_id, edition_id, href, utf16_offset, revision, saved_at, saved_by)
        VALUES(?, ?, ?, ?, 1, CAST(strftime('%s','now') AS INTEGER), ?)
        ON CONFLICT(principal_id, edition_id) DO UPDATE SET
            href = excluded.href,
            utf16_offset = excluded.utf16_offset,
            revision = reading_checkpoint.revision + 1,
            saved_at = excluded.saved_at,
            saved_by = excluded.saved_by
    """).use { stmt ->
        stmt.setString(1, user)
        stmt.setString(2, edition)
        stmt.setString(3, input.href)
        stmt.setInt(4, safeOffset)
        stmt.setString(5, savedBy)
        stmt.executeUpdate()
    }
    return DisplaySaveReply(true, wordperch.server.reading.checkpoint(db, user, edition) ?: wordperch.server.reading.Checkpoint(input.href, safeOffset, 1))
}
