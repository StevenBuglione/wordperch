package wordperch.server.library

import kotlinx.serialization.Serializable
import wordperch.server.display.readingPosition
import java.sql.Connection

/** Where a note could go in the book's new text, and that text, for the reader to compare with the old passage. */
@Serializable
internal data class NoteSpot(val href: String, val start: Int, val end: Int, val text: String, val chapter: Int? = null)

/** A note whose passage the book's new file no longer has word for word, with the closest spot found, if any. */
@Serializable
internal data class NoteReview(val note: ReaderNote, val spot: NoteSpot? = null)

@Serializable
internal data class NoteReviews(val reviews: List<NoteReview>)

@Serializable
internal data class NotePlace(val href: String, val start: Int, val end: Int)

/**
 * Notes across a change of edition (F-14, Edition changed). When Kavita replaces a book's file, each of the
 * reader's notes on an older edition moves to the new one if its passage is there word for word: in the same
 * section, the occurrence nearest its old place; elsewhere, only if the passage occurs once. Any other note keeps
 * its old place, is marked for review and highlights nothing, until the reader uses a suggested spot, picks
 * another, or leaves it unplaced. Nothing is moved on a guess.
 */
internal object NoteCarryOver {
    private fun texts(db: Connection, edition: String): Map<String, String> =
        db.prepareStatement("SELECT href, text FROM reading_resource WHERE edition_id=? ORDER BY rowid").use {
            it.setString(1, edition)
            it.executeQuery().use { r -> buildMap { while (r.next()) put(r.getString(1), r.getString(2).orEmpty()) } }
        }

    private fun occurrences(text: String, quote: String): List<Int> {
        val out = ArrayList<Int>()
        var at = text.indexOf(quote)
        while (at >= 0) { out.add(at); at = text.indexOf(quote, at + 1) }
        return out
    }

    /** The passage, word for word, in the new text: same section nearest the old place, or the one place it occurs. */
    fun locate(texts: Map<String, String>, href: String, start: Int, quote: String): Pair<String, Int>? {
        if (quote.isBlank()) return null
        texts[href]?.let { t -> occurrences(t, quote).minByOrNull { kotlin.math.abs(it - start) }?.let { return href to it } }
        val elsewhere = texts.flatMap { (h, t) -> occurrences(t, quote).map { h to it } }
        return elsewhere.singleOrNull()
    }

    /**
     * The closest spot for a passage that changed: the longest opening of it (at least 24 characters) found in the
     * new text, preferring its own section, spanning about as much text as the old passage did.
     */
    fun suggest(texts: Map<String, String>, href: String, start: Int, quote: String): NoteSpot? {
        val q = quote.trim()
        if (q.length < 24) return null
        var size = minOf(q.length, 160)
        while (size >= 24) {
            val head = q.substring(0, size)
            val found = texts[href]?.let { t -> occurrences(t, head).minByOrNull { kotlin.math.abs(it - start) }?.let { href to it } }
                ?: texts.flatMap { (h, t) -> occurrences(t, head).map { h to it } }.singleOrNull()
            if (found != null) {
                val text = texts.getValue(found.first)
                // As long as the old passage, ending on a whole word, and never past its paragraph.
                var end = minOf(text.length, found.second + q.length)
                text.indexOf("\n", found.second).takeIf { it in (found.second + 1) until end }?.let { end = it }
                if (end < text.length && text[end].isLetterOrDigit()) {
                    val space = text.lastIndexOf(' ', end)
                    if (space > found.second + head.length / 2) end = space
                }
                while (end > found.second && text[end - 1].isWhitespace()) end--
                return NoteSpot(found.first, found.second, end, text.substring(found.second, end))
            }
            size = size * 2 / 3
        }
        return null
    }

    /** Moves the reader's notes on older editions of [book] to [edition] where their passage is unchanged; marks the rest for review. */
    fun carryOver(db: Connection, principal: String, book: String, edition: String, now: Long): Int {
        class Old(val id: String, val href: String, val start: Int, val quote: String)
        val old = db.prepareStatement("""
            SELECT id, href, start_offset, quote FROM reader_note
            WHERE principal_id=? AND book_id=? AND edition_id<>? AND COALESCE(placement,'')<>'left'
        """).use {
            it.setString(1, principal); it.setString(2, book); it.setString(3, edition)
            it.executeQuery().use { r -> buildList { while (r.next()) add(Old(r.getString(1), r.getString(2), r.getInt(3), r.getString(4))) } }
        }
        if (old.isEmpty()) return 0
        val texts = texts(db, edition)
        if (texts.isEmpty()) return 0
        var moved = 0
        for (n in old) {
            val at = locate(texts, n.href, n.start, n.quote)
            if (at != null) {
                move(db, n.id, edition, at.first, at.second, at.second + n.quote.length, null, now); moved++
            } else db.prepareStatement("UPDATE reader_note SET placement='review' WHERE id=?").use { it.setString(1, n.id); it.executeUpdate() }
        }
        return moved
    }

    /**
     * Where a place in an older edition is in [edition]: the text that followed it there (60 characters, or fewer
     * near a paragraph's end), found word for word as [locate] finds a passage. Null when the old text is gone
     * or no longer there.
     */
    private fun follow(db: Connection, from: String, texts: Map<String, String>, href: String, offset: Int, cache: MutableMap<String, Map<String, String>>): Pair<String, Int>? {
        val old = cache.getOrPut(from) { texts(db, from) }[href] ?: return null
        if (offset !in 0..old.length) return null
        for (size in listOf(60, 40, 24)) {
            var end = minOf(old.length, offset + size)
            old.indexOf("\n", offset).takeIf { it in (offset + 1) until end }?.let { end = it }
            val needle = old.substring(offset, end)
            if (needle.isBlank() || needle.length < minOf(16, old.length - offset)) continue
            locate(texts, href, offset, needle)?.let { return it }
        }
        // At a section's very end there is nothing after it: the same section's end, if the section is still there.
        return if (offset >= old.length && texts[href] != null) href to texts.getValue(href).length else null
    }

    /**
     * The reader's bookmarks and saved place on older editions of [book], moved to [edition] where the text they
     * mark is still there. The place moves only when the reader has none in [edition] yet; it keeps the device
     * that saved it. Bookmarks whose text is gone stay where they were.
     */
    fun carryPlaces(db: Connection, principal: String, book: String, edition: String): Int {
        val texts = texts(db, edition)
        if (texts.isEmpty()) return 0
        val cache = HashMap<String, Map<String, String>>()
        var moved = 0
        class Mark(val id: String, val from: String, val href: String, val offset: Int)
        val marks = db.prepareStatement("SELECT id, edition_id, href, utf16_offset FROM reader_bookmark WHERE principal_id=? AND book_id=? AND edition_id<>?").use {
            it.setString(1, principal); it.setString(2, book); it.setString(3, edition)
            it.executeQuery().use { r -> buildList { while (r.next()) add(Mark(r.getString(1), r.getString(2), r.getString(3), r.getInt(4))) } }
        }
        for (m in marks) {
            val at = follow(db, m.from, texts, m.href, m.offset, cache) ?: continue
            val taken = db.prepareStatement("SELECT 1 FROM reader_bookmark WHERE principal_id=? AND book_id=? AND href=? AND utf16_offset=? AND id<>?").use {
                it.setString(1, principal); it.setString(2, book); it.setString(3, at.first); it.setInt(4, at.second); it.setString(5, m.id)
                it.executeQuery().use { r -> r.next() }
            }
            if (taken) { db.prepareStatement("DELETE FROM reader_bookmark WHERE id=?").use { it.setString(1, m.id); it.executeUpdate() }; continue }
            val chapter = readingPosition(db, edition, at.first, at.second).chapter
            db.prepareStatement("UPDATE reader_bookmark SET edition_id=?, href=?, utf16_offset=?, chapter=? WHERE id=?").use {
                it.setString(1, edition); it.setString(2, at.first); it.setInt(3, at.second)
                if (chapter != null) it.setInt(4, chapter) else it.setNull(4, java.sql.Types.INTEGER)
                it.setString(5, m.id); it.executeUpdate()
            }
            moved++
        }
        val hasPlace = db.prepareStatement("SELECT 1 FROM reading_checkpoint WHERE principal_id=? AND edition_id=?").use {
            it.setString(1, principal); it.setString(2, edition); it.executeQuery().use { r -> r.next() }
        }
        if (!hasPlace) {
            val last = db.prepareStatement("""
                SELECT c.edition_id, c.href, c.utf16_offset, c.saved_by FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
                WHERE c.principal_id=? AND e.series_id=? AND c.edition_id<>? ORDER BY c.saved_at DESC LIMIT 1
            """).use {
                it.setString(1, principal); it.setString(2, book); it.setString(3, edition)
                it.executeQuery().use { r -> if (r.next()) listOf(r.getString(1), r.getString(2), r.getInt(3).toString(), r.getString(4)) else null }
            }
            if (last != null) follow(db, last[0]!!, texts, last[1]!!, last[2]!!.toInt(), cache)?.let { (href, offset) ->
                db.prepareStatement("""
                    INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by)
                    VALUES(?,?,?,?,1,CAST(strftime('%s','now') AS INTEGER),?)
                """).use {
                    it.setString(1, principal); it.setString(2, edition); it.setString(3, href); it.setInt(4, offset); it.setString(5, last[3])
                    it.executeUpdate()
                }
                moved++
            }
        }
        return moved
    }

    private fun move(db: Connection, id: String, edition: String, href: String, start: Int, end: Int, quote: String?, now: Long) {
        val chapter = readingPosition(db, edition, href, start).chapter
        db.prepareStatement("""
            UPDATE reader_note SET edition_id=?, href=?, start_offset=?, end_offset=?, quote=COALESCE(?, quote), chapter=?, placement=NULL, updated_at=?
            WHERE id=?
        """).use {
            it.setString(1, edition); it.setString(2, href); it.setInt(3, start); it.setInt(4, end); it.setString(5, quote)
            if (chapter != null) it.setInt(6, chapter) else it.setNull(6, java.sql.Types.INTEGER)
            it.setLong(7, now); it.setString(8, id); it.executeUpdate()
        }
    }

    /** The reader's notes on [book] waiting for review, each with the closest spot in [edition]. */
    fun reviews(db: Connection, principal: String, book: String, edition: String): List<NoteReview> {
        val waiting = ReaderNoteStore.forBook(db, principal, book).filter { it.placement == "review" }
        if (waiting.isEmpty()) return emptyList()
        val texts = texts(db, edition)
        return waiting.map { n ->
            NoteReview(n, suggest(texts, n.href, n.start, n.quote)?.let { s -> s.copy(chapter = readingPosition(db, edition, s.href, s.start).chapter) })
        }
    }

    /** Puts a note on a passage of [edition] the reader chose; its quote becomes that passage. */
    fun place(db: Connection, principal: String, note: String, edition: String, spot: NotePlace, now: Long): ReaderNote {
        owned(db, principal, note)
        val text = db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
            it.setString(1, edition); it.setString(2, spot.href); it.executeQuery().use { r -> if (r.next()) r.getString(1).orEmpty() else null }
        } ?: throw ReaderFailure("invalid_note")
        if (spot.start < 0 || spot.end <= spot.start || spot.end > text.length || spot.end - spot.start > 20_000 ||
            !wordperch.reader.validOffsets(text, spot.start, spot.end)) throw ReaderFailure("invalid_note")
        val quote = text.substring(spot.start, spot.end).trim().take(4000).ifBlank { throw ReaderFailure("invalid_note") }
        move(db, note, edition, spot.href, spot.start, spot.end, quote, now)
        return ReaderNoteStore.forBook(db, principal, bookOf(db, note)).first { it.id == note }
    }

    /** Leaves a note without a place: it stays in the notebook with its old passage and highlights nothing. */
    fun leave(db: Connection, principal: String, note: String) {
        owned(db, principal, note)
        db.prepareStatement("UPDATE reader_note SET placement='left' WHERE id=?").use { it.setString(1, note); it.executeUpdate() }
    }

    fun bookOf(db: Connection, note: String): String =
        db.prepareStatement("SELECT book_id FROM reader_note WHERE id=?").use {
            it.setString(1, note); it.executeQuery().use { r -> if (r.next()) r.getString(1) else throw ReaderFailure("note_not_found") }
        }

    private fun owned(db: Connection, principal: String, note: String) {
        val owner = db.prepareStatement("SELECT principal_id FROM reader_note WHERE id=?").use {
            it.setString(1, note); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
        if (owner != principal) throw ReaderFailure("note_not_found")
    }
}
