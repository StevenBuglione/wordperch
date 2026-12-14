package wordperch.server.reading

import wordperch.server.library.ReaderFailure

import java.sql.Connection
import kotlinx.serialization.Serializable

/*
 * Chapters the reader completed (#181). Page ends each chapter with Complete chapter; Focus, Listen and the TV
 * complete a chapter when playback reaches its end. Either way the chapter must have been read through first:
 * confirmed reading from its first character to its last, so a seek or a jump from Contents never completes one.
 * A chapter read through before this record existed, or read through without the step, counts as completed too.
 */

@Serializable internal data class ChapterCompleteInput(val href: String, val mode: String)
@Serializable internal data class CompletedChapter(val href: String, val at: Long, val mode: String)
@Serializable internal data class CompletedChapters(val chapters: List<CompletedChapter>)

internal val completionModes = setOf("page", "focus", "listen", "tv")

/** Where [href]'s text ends, by its reading blocks; null for a section with no text. */
private fun sectionEnd(db: Connection, edition: String, href: String): Int? = db.prepareStatement("""
    SELECT MAX(end_utf16) FROM reading_block WHERE edition_id=? AND href=?
""").use {
    it.setString(1, edition)
    it.setString(2, href)
    it.executeQuery().use { rows -> if (rows.next()) rows.getInt(1).takeIf { !rows.wasNull() && it > 0 } else null }
}

/** Whether the reader's confirmed reading covers [href] from its start to its end, ignoring trailing space. */
internal fun readThrough(db: Connection, user: String, edition: String, href: String): Boolean {
    val end = sectionEnd(db, edition, href) ?: return false
    val prefix = db.prepareStatement("""
        SELECT MAX(end_utf16) FROM confirmed_reading_range WHERE principal_id=? AND edition_id=? AND href=? AND start_utf16=0
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, href)
        it.executeQuery().use { rows -> if (rows.next()) rows.getInt(1) else 0 }
    }
    if (prefix >= end) return true
    if (prefix <= 0) return false
    val text = evidenceText(db, edition, href)
    return text.substring(prefix.coerceAtMost(text.length), end.coerceAtMost(text.length)).isBlank()
}

/** The chapters the reader completed in [edition]: recorded ones, and any other section read through. */
internal fun completedChapters(db: Connection, user: String, edition: String): CompletedChapters {
    val recorded = LinkedHashMap<String, CompletedChapter>()
    db.prepareStatement("""
        SELECT href, completed_at, mode FROM reader_chapter_completion WHERE principal_id=? AND edition_id=?
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.executeQuery().use { rows ->
            while (rows.next()) recorded[rows.getString(1)] = CompletedChapter(rows.getString(1), rows.getLong(2), rows.getString(3))
        }
    }
    // Sections read through since: from start to end in one confirmed range.
    db.prepareStatement("""
        SELECT r.href, r.end_utf16, b.last FROM confirmed_reading_range r
        JOIN (SELECT href, MAX(end_utf16) AS last FROM reading_block WHERE edition_id=?1 GROUP BY href) b ON b.href = r.href
        WHERE r.principal_id=?2 AND r.edition_id=?1 AND r.start_utf16=0 AND b.last > 0
    """).use {
        it.setString(1, edition)
        it.setString(2, user)
        it.executeQuery().use { rows ->
            while (rows.next()) {
                val href = rows.getString(1)
                if (href in recorded) continue
                if (rows.getInt(2) >= rows.getInt(3) || readThrough(db, user, edition, href)) recorded[href] = CompletedChapter(href, 0, "coverage")
            }
        }
    }
    val order = db.prepareStatement("SELECT href FROM reading_resource WHERE edition_id=? ORDER BY rowid").use {
        it.setString(1, edition)
        it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
    }
    return CompletedChapters(order.mapNotNull { recorded[it] })
}

/** The set of completed sections, for marking them in Contents, on the book page and on the TV. */
internal fun completedHrefs(db: Connection, user: String, edition: String): Set<String> =
    completedChapters(db, user, edition).chapters.mapTo(HashSet()) { it.href }

/**
 * Records [ChapterCompleteInput.href] as completed by the reader, at [now] in Unix seconds. Refused until the
 * chapter is read through; completing it again keeps the first time.
 */
internal fun completeChapter(db: Connection, user: String, edition: String, input: ChapterCompleteInput, now: Long): CompletedChapters {
    if (input.mode !in completionModes || input.href.length !in 1..1024) throw ReaderFailure("invalid_completion")
    evidenceText(db, edition, input.href)
    val finished = if (isComic(db, edition)) comicFinished(db, user, edition, input.href) else readThrough(db, user, edition, input.href)
    if (!finished) throw ReaderFailure("chapter_not_read")
    db.prepareStatement("""
        INSERT INTO reader_chapter_completion(principal_id, edition_id, href, completed_at, mode) VALUES(?,?,?,?,?)
        ON CONFLICT(principal_id, edition_id, href) DO UPDATE SET completed_at=excluded.completed_at, mode=excluded.mode
        WHERE reader_chapter_completion.mode='coverage'
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, input.href)
        it.setLong(4, now)
        it.setString(5, input.mode)
        it.executeUpdate()
    }.also { changed ->
        val book = if (changed == 0) null else db.prepareStatement("SELECT series_id FROM reading_edition WHERE id=?").use {
            it.setString(1, edition); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
        // Once for each chapter of each book, however often it is completed again (#108).
        if (book != null) wordperch.server.automation.Automations.emit(db, user, wordperch.plugin.api.ReaderEvents.CHAPTER_COMPLETED,
            "$book/${input.href}", book, kotlinx.serialization.json.buildJsonObject {
                put("href", kotlinx.serialization.json.JsonPrimitive(input.href)); put("edition", kotlinx.serialization.json.JsonPrimitive(edition))
            }, now)
    }
    return completedChapters(db, user, edition)
}

/** Whether [edition] is a comic or manga, read page by page (#125). */
internal fun isComic(db: Connection, edition: String): Boolean = db.prepareStatement("SELECT text_version FROM reading_edition WHERE id=?").use {
    it.setString(1, edition)
    it.executeQuery().use { rows -> rows.next() && rows.getString(1) == wordperch.server.content.COMIC_TEXT_VERSION }
}

/**
 * A comic issue is one chapter (#125), completed at its last page: [href] must be that page, and the reader's saved
 * place must be on it, so opening the issue at its end from Contents doesn't complete it unread.
 */
private fun comicFinished(db: Connection, user: String, edition: String, href: String): Boolean {
    val last = db.prepareStatement("SELECT href FROM reading_resource WHERE edition_id=? ORDER BY rowid DESC LIMIT 1").use {
        it.setString(1, edition)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    }
    return last == href && checkpoint(db, user, edition)?.href == href
}
