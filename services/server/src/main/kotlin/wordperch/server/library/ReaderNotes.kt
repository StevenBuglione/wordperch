package wordperch.server.library

import kotlinx.serialization.Serializable
import java.sql.Connection
import java.sql.ResultSet

/** A highlight, or a highlight with the reader's own words: a passage of a book and what they wrote about it. */
@Serializable
internal data class ReaderNote(
    val id: String,
    val bookId: String,
    val href: String,
    val start: Int,
    val end: Int,
    val quote: String,
    val body: String,
    val chapter: Int? = null,
    val createdAt: Long,
    val updatedAt: Long,
    /** Null while the note sits on the book's text; "review" when a new file lost its passage, "left" once the reader leaves it unplaced. */
    val placement: String? = null,
    /** Goes up by one with every change; a change sent with an older one is refused, so nothing is lost to another device's edit. */
    val revision: Int = 1,
)

@Serializable
internal data class ReaderNoteInput(
    val href: String, val start: Int, val end: Int, val quote: String, val body: String = "", val chapter: Int? = null,
    /** Chosen by the device, so a note saved again after a lost reply, or from a device's queue, is kept once. */
    val id: String? = null,
)

@Serializable
internal data class ReaderNoteChange(val body: String, val expectedRevision: Int? = null)

/** A note started on one device (the TV) to finish on another (the phone): its place, its words so far, and where it came from. */
@Serializable
internal data class NoteDraft(
    val id: String, val bookId: String, val href: String, val start: Int, val end: Int, val quote: String, val body: String,
    val chapter: Int? = null, val fromDevice: String? = null, val createdAt: Long,
)

@Serializable
internal data class NoteDrafts(val drafts: List<NoteDraft>)

@Serializable
internal data class ReaderNotes(val notes: List<ReaderNote>, val forms: Map<String, List<String>> = emptyMap())

/** A note of the reader's, newest first, across books or for one. */
internal object ReaderNoteStore {
    private val noteId = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")
    private const val COLUMNS = "id, book_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at, placement, revision, edition_id"

    private fun ResultSet.note() = ReaderNote(
        getString(1), getString(2), getString(3), getInt(4), getInt(5), getString(6), getString(7),
        getInt(8).takeIf { !wasNull() }, getLong(9), getLong(10), getString(11), getInt(12),
    )

    /** One of the reader's notes, with the edition its offsets belong to. */
    fun one(db: Connection, principal: String, id: String): Pair<ReaderNote, String>? =
        db.prepareStatement("SELECT $COLUMNS FROM reader_note WHERE id=? AND principal_id=?").use {
            it.setString(1, id); it.setString(2, principal)
            it.executeQuery().use { r -> if (r.next()) r.note() to r.getString(13) else null }
        }

    /** All of the reader's notes that sit on their book's text, with their editions. */
    fun placed(db: Connection, principal: String): List<Pair<ReaderNote, String>> =
        db.prepareStatement("SELECT $COLUMNS FROM reader_note WHERE principal_id=? AND placement IS NULL ORDER BY book_id, href, start_offset LIMIT 5000").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.note() to r.getString(13)) } }
        }

    private fun snapshot(db: Connection, principal: String, note: ReaderNote, edition: String, reason: String, absorbed: String?, at: Long) {
        db.prepareStatement("""
            INSERT OR IGNORE INTO reader_note_revision(note_id, revision, principal_id, edition_id, href, start_offset, end_offset, quote, body, chapter, reason, absorbed, created_at)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, note.id); it.setInt(2, note.revision); it.setString(3, principal); it.setString(4, edition)
            it.setString(5, note.href); it.setInt(6, note.start); it.setInt(7, note.end); it.setString(8, note.quote); it.setString(9, note.body)
            if (note.chapter != null) it.setInt(10, note.chapter) else it.setNull(10, java.sql.Types.INTEGER)
            it.setString(11, reason); it.setString(12, absorbed); it.setLong(13, at)
            it.executeUpdate()
        }
    }

    /**
     * Writes [after] as the next revision of [before]: the revision before it is kept first if it never was, so
     * history starts from the note as it was made. [absorbed] is a note a merge took in, kept whole with this revision.
     */
    fun commit(db: Connection, principal: String, before: ReaderNote, edition: String, after: ReaderNote, reason: String, now: Long, absorbed: String? = null): ReaderNote {
        snapshot(db, principal, before, edition, if (before.revision == 1) "created" else "edit", null, before.updatedAt)
        val next = after.copy(revision = before.revision + 1, updatedAt = now)
        val changed = db.prepareStatement("""
            UPDATE reader_note SET href=?, start_offset=?, end_offset=?, quote=?, body=?, chapter=?, revision=?, updated_at=?
            WHERE id=? AND principal_id=? AND revision=?
        """).use {
            it.setString(1, next.href); it.setInt(2, next.start); it.setInt(3, next.end); it.setString(4, next.quote); it.setString(5, next.body)
            if (next.chapter != null) it.setInt(6, next.chapter) else it.setNull(6, java.sql.Types.INTEGER)
            it.setInt(7, next.revision); it.setLong(8, now); it.setString(9, before.id); it.setString(10, principal); it.setInt(11, before.revision)
            it.executeUpdate()
        }
        if (changed == 0) throw ReaderFailure("note_changed")
        snapshot(db, principal, next, edition, reason, absorbed, now)
        return next
    }

    fun validate(input: ReaderNoteInput) {
        if (input.href.length !in 1..1024 || input.start < 0 || input.end <= input.start || input.end - input.start > 20_000 ||
            input.quote.isBlank() || input.quote.length > 4000 || input.body.length > 8000 || '\u0000' in input.body + input.quote ||
            (input.id != null && !noteId.matches(input.id)))
            throw ReaderFailure("invalid_note")
    }

    fun forBook(db: Connection, principal: String, book: String): List<ReaderNote> =
        db.prepareStatement("SELECT $COLUMNS FROM reader_note WHERE principal_id=? AND book_id=? ORDER BY href, start_offset").use {
            it.setString(1, principal); it.setString(2, book)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.note()) } }
        }

    fun recent(db: Connection, principal: String, limit: Int, before: Long = Long.MAX_VALUE, afterId: String = ""): List<ReaderNote> =
        db.prepareStatement("""SELECT $COLUMNS FROM reader_note WHERE principal_id=?
            AND (updated_at < ? OR (updated_at = ? AND id > ?)) ORDER BY updated_at DESC, id LIMIT ?""").use {
            it.setString(1, principal)
            it.setLong(2, before)
            it.setLong(3, before)
            it.setString(4, afterId)
            it.setInt(5, limit)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.note()) } }
        }

    /** Saves a new note. [emit] is false for notes restored from an archive, which are not news to automations (#108). */
    fun insert(db: Connection, principal: String, book: String, edition: String, input: ReaderNoteInput, now: Long, emit: Boolean = true): ReaderNote {
        val id = input.id ?: java.util.UUID.randomUUID().toString()
        if (input.id != null) {
            val owner = db.prepareStatement("SELECT principal_id FROM reader_note WHERE id=?").use {
                it.setString(1, id); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
            }
            if (owner == principal) return db.prepareStatement("SELECT $COLUMNS FROM reader_note WHERE id=?").use {
                it.setString(1, id); it.executeQuery().use { r -> r.next(); r.note() }
            }
            if (owner != null) throw ReaderFailure("invalid_note")
            db.prepareStatement("SELECT into_id FROM reader_note_absorbed WHERE id=? AND principal_id=?").use {
                it.setString(1, id); it.setString(2, principal)
                it.executeQuery().use { r -> if (r.next()) one(db, principal, r.getString(1))?.let { found -> return found.first } }
            }
        }
        // A note saved with a draft's id is that draft finished.
        discardDraft(db, principal, id)
        db.prepareStatement("""
            INSERT INTO reader_note(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, created_at, updated_at)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, book); it.setString(4, edition)
            it.setString(5, input.href); it.setInt(6, input.start); it.setInt(7, input.end); it.setString(8, input.quote.trim())
            it.setString(9, input.body.trim()); if (input.chapter != null) it.setInt(10, input.chapter) else it.setNull(10, java.sql.Types.INTEGER)
            it.setLong(11, now); it.setLong(12, now)
            it.executeUpdate()
        }
        if (emit) wordperch.server.automation.Automations.emit(db, principal,
            if (input.body.isBlank()) wordperch.plugin.api.ReaderEvents.HIGHLIGHT_CREATED else wordperch.plugin.api.ReaderEvents.NOTE_CREATED,
            id, book, kotlinx.serialization.json.buildJsonObject { put("note", kotlinx.serialization.json.JsonPrimitive(id)) }, now)
        return ReaderNote(id, book, input.href, input.start, input.end, input.quote.trim(), input.body.trim(), input.chapter, now, now)
    }

    private const val DRAFT_COLUMNS = "id, book_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at"
    private fun ResultSet.draft() = NoteDraft(
        getString(1), getString(2), getString(3), getInt(4), getInt(5), getString(6), getString(7),
        getInt(8).takeIf { !wasNull() }, getString(9), getLong(10),
    )

    /** Keeps a note to finish elsewhere. Its id is the note's to be, so sending it again keeps one draft, and a note saved already ends it. */
    fun saveDraft(db: Connection, principal: String, book: String, edition: String, input: ReaderNoteInput, device: String?, now: Long): NoteDraft {
        val id = input.id ?: throw ReaderFailure("invalid_note")
        val note = db.prepareStatement("SELECT principal_id FROM reader_note WHERE id=?").use {
            it.setString(1, id); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
        if (note != null && note != principal) throw ReaderFailure("invalid_note")
        val owner = db.prepareStatement("SELECT principal_id FROM note_draft WHERE id=?").use {
            it.setString(1, id); it.executeQuery().use { r -> if (r.next()) r.getString(1) else null }
        }
        if (owner != null && owner != principal) throw ReaderFailure("invalid_note")
        if (note == null && owner == null) db.prepareStatement("""
            INSERT INTO note_draft(id, principal_id, book_id, edition_id, href, start_offset, end_offset, quote, body, chapter, from_device, created_at)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, book); it.setString(4, edition)
            it.setString(5, input.href); it.setInt(6, input.start); it.setInt(7, input.end); it.setString(8, input.quote.trim())
            it.setString(9, input.body.trim()); if (input.chapter != null) it.setInt(10, input.chapter) else it.setNull(10, java.sql.Types.INTEGER)
            it.setString(11, device); it.setLong(12, now)
            it.executeUpdate()
        }
        return draft(db, principal, id)
            ?: NoteDraft(id, book, input.href, input.start, input.end, input.quote.trim(), input.body.trim(), input.chapter, device, now)
    }

    fun draft(db: Connection, principal: String, id: String): NoteDraft? =
        db.prepareStatement("SELECT $DRAFT_COLUMNS FROM note_draft WHERE id=? AND principal_id=?").use {
            it.setString(1, id); it.setString(2, principal); it.executeQuery().use { r -> if (r.next()) r.draft() else null }
        }

    fun drafts(db: Connection, principal: String): List<NoteDraft> =
        db.prepareStatement("SELECT $DRAFT_COLUMNS FROM note_draft WHERE principal_id=? ORDER BY created_at DESC LIMIT 50").use {
            it.setString(1, principal); it.executeQuery().use { r -> buildList { while (r.next()) add(r.draft()) } }
        }

    fun discardDraft(db: Connection, principal: String, id: String) {
        db.prepareStatement("DELETE FROM note_draft WHERE id=? AND principal_id=?").use { it.setString(1, id); it.setString(2, principal); it.executeUpdate() }
    }

    /**
     * The reader's new words for a note, as its next revision. With [expected], a note another device changed since
     * is refused (note_changed) so the reader can compare; the same words again make no new revision.
     */
    fun change(db: Connection, principal: String, id: String, body: String, now: Long, expected: Int? = null): ReaderNote {
        if (body.length > 8000 || '\u0000' in body) throw ReaderFailure("invalid_note")
        val (note, edition) = one(db, principal, id) ?: throw ReaderFailure("note_not_found")
        if (note.body == body.trim()) return note
        if (expected != null && expected != note.revision) throw ReaderFailure("note_changed")
        return commit(db, principal, note, edition, note.copy(body = body.trim()), "edit", now)
    }

    fun delete(db: Connection, principal: String, id: String) {
        val gone = db.prepareStatement("DELETE FROM reader_note WHERE id=? AND principal_id=?").use {
            it.setString(1, id); it.setString(2, principal); it.executeUpdate()
        }
        // A deleted note takes its history, and the notes merged into it, with it.
        for (table in listOf("reader_note_revision" to "note_id", "reader_note_absorbed" to "into_id", "note_suggestion" to "note_id"))
            db.prepareStatement("DELETE FROM ${table.first} WHERE ${table.second}=? AND principal_id=?").use { it.setString(1, id); it.setString(2, principal); it.executeUpdate() }
        if (gone == 0) throw ReaderFailure("note_not_found")
    }
}
