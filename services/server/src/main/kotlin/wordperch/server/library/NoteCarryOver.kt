package wordperch.server.library

import kotlinx.serialization.Serializable
import wordperch.reader.EditionMap
import wordperch.reader.ReadRange
import wordperch.server.display.readingPosition
import wordperch.server.reading.saveRange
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

/** What opening an edition brought over from the book's other editions (#188). */
internal data class Carried(val moved: Int, val lostPlace: Boolean)

/**
 * Notes, places and confirmed reading across editions of one book: a replaced file (F-14, Edition changed) or the
 * same book in another library (#188). Each of the reader's notes on another edition moves to the one opened if its
 * passage is there word for word ([EditionMap.locate]). Any other note keeps its own edition and place, is marked
 * `review` ("anchored to another edition") and highlights nothing here, until the reader uses a suggested spot,
 * picks another, or leaves it unplaced; opening its own edition again puts it back in place. Nothing is moved on a
 * guess.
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
    fun locate(texts: Map<String, String>, href: String, start: Int, quote: String): Pair<String, Int>? =
        EditionMap.locate(texts, href, start, quote)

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
        // Notes marked while another edition was open are in place again on their own edition.
        db.prepareStatement("UPDATE reader_note SET placement=NULL WHERE principal_id=? AND book_id=? AND edition_id=? AND placement='review'").use {
            it.setString(1, principal); it.setString(2, book); it.setString(3, edition); it.executeUpdate()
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

    /** Where a place in another edition is in [edition], as [EditionMap.place] finds it. Null when the old text is gone. */
    private fun follow(db: Connection, from: String, texts: Map<String, String>, href: String, offset: Int, cache: MutableMap<String, Map<String, String>>): Pair<String, Int>? {
        val old = cache.getOrPut(from) { texts(db, from) }[href] ?: return null
        return EditionMap.place(old, texts, href, offset)
    }

    /**
     * The reader's bookmarks, place and confirmed reading on other editions of [book], brought to [edition] where the
     * text they mark is there word for word. Bookmarks whose text is gone stay where they were.
     *
     * The place comes over only when the reader has none in [edition] yet: from their latest checkpoint on another
     * edition, and it keeps the device that saved it; or when that checkpoint is newer and on another PDF text version
     * of the same file, and its text is found. When that text isn't found, the reader starts at the section
     * with the same title, else at the start, and [Carried.lostPlace] says so. Confirmed reading comes over each time,
     * so reading done in another library's edition counts here too, but only for ranges whose both ends are found
     * ([EditionMap.range]); nothing else counts as read here.
     */
    fun carryPlaces(db: Connection, principal: String, book: String, edition: String): Carried {
        val texts = texts(db, edition)
        if (texts.isEmpty()) return Carried(0, false)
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
        val ownSavedAt = db.prepareStatement("SELECT saved_at FROM reading_checkpoint WHERE principal_id=? AND edition_id=?").use {
            it.setString(1, principal); it.setString(2, edition); it.executeQuery().use { r -> if (r.next()) r.getLong(1) else null }
        }
        moved += carryConfirmed(db, principal, book, edition, texts, cache)
        var lost = false
        val last = db.prepareStatement("""
            SELECT c.edition_id, c.href, c.utf16_offset, c.saved_by, c.saved_at,
                   e.source_sha256 = (SELECT source_sha256 FROM reading_edition WHERE id=?) AND e.text_version LIKE 'wp-pdf-text-%'
            FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
            WHERE c.principal_id=? AND e.series_id=? AND c.edition_id<>? ORDER BY c.saved_at DESC LIMIT 1
        """).use {
            it.setString(1, edition); it.setString(2, principal); it.setString(3, book); it.setString(4, edition)
            it.executeQuery().use { r -> if (r.next()) listOf(r.getString(1), r.getString(2), r.getInt(3).toString(), r.getString(4), r.getLong(5).toString(), r.getBoolean(6).toString()) else null }
        }
        // The same file read as another text version (a PDF read by the other server, #266) where the reader has read
        // on since: their newer place comes back word for word, never as a guess, so going between versions never
        // takes them back to an older place.
        if (ownSavedAt != null && last != null && last[5] == "true" && last[4]!!.toLong() > ownSavedAt) {
            follow(db, last[0]!!, texts, last[1]!!, last[2]!!.toInt(), cache)?.let { (href, offset) ->
                db.prepareStatement("""
                    UPDATE reading_checkpoint SET href=?, utf16_offset=?, revision=revision+1, saved_at=CAST(strftime('%s','now') AS INTEGER), saved_by=?
                    WHERE principal_id=? AND edition_id=?
                """).use {
                    it.setString(1, href); it.setInt(2, offset); it.setString(3, last[3]); it.setString(4, principal); it.setString(5, edition)
                    it.executeUpdate()
                }
                moved++
            }
        }
        if (ownSavedAt == null) {
            if (last != null) {
                val found = follow(db, last[0]!!, texts, last[1]!!, last[2]!!.toInt(), cache)
                // Not found word for word: the start of the section with the same title, else the book's start.
                val place = found ?: cache.getOrPut(last[0]!!) { texts(db, last[0]!!) }[last[1]!!]
                    ?.let { EditionMap.section(it, texts) }?.let { it to 0 }
                lost = found == null
                if (place != null) db.prepareStatement("""
                    INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by)
                    VALUES(?,?,?,?,1,CAST(strftime('%s','now') AS INTEGER),?)
                """).use {
                    it.setString(1, principal); it.setString(2, edition); it.setString(3, place.first); it.setInt(4, place.second); it.setString(5, last[3])
                    it.executeUpdate()
                }
                if (found != null) moved++
            }
        }
        return Carried(moved, lost)
    }

    /**
     * The reader's confirmed ranges on other editions of [book], in [edition] where both ends of a range are found.
     * A range already confirmed here merges with itself, so this is safe to repeat. Returns how many were found.
     */
    private fun carryConfirmed(db: Connection, principal: String, book: String, edition: String, texts: Map<String, String>,
                               cache: MutableMap<String, Map<String, String>>): Int {
        class Range(val from: String, val href: String, val start: Int, val end: Int)
        val ranges = db.prepareStatement("""
            SELECT c.edition_id, c.href, c.start_utf16, c.end_utf16 FROM confirmed_reading_range c JOIN reading_edition e ON e.id=c.edition_id
            WHERE c.principal_id=? AND e.series_id=? AND c.edition_id<>? ORDER BY c.edition_id, c.href, c.start_utf16
        """).use {
            it.setString(1, principal); it.setString(2, book); it.setString(3, edition)
            it.executeQuery().use { r -> buildList { while (r.next()) add(Range(r.getString(1), r.getString(2), r.getInt(3), r.getInt(4))) } }
        }
        var carried = 0
        for (r in ranges) {
            val old = cache.getOrPut(r.from) { texts(db, r.from) }[r.href] ?: continue
            val (href, start, end) = EditionMap.range(old, texts, r.href, r.start, r.end) ?: continue
            saveRange(db, principal, edition, href, texts.getValue(href), ReadRange(start, end))
            carried++
        }
        return carried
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
