package wordperch.server.library

import java.sql.Connection
import java.util.UUID
import wordperch.server.display.loadEditionSummaries
import wordperch.server.display.readingPosition
import wordperch.server.intelligence.staleStudy
import wordperch.server.providers.Intelligence
import wordperch.intelligence.Qualification
import wordperch.study.VoiceBookmarkGrant

/** Local qualification only. A turn can affect one position in the disposable EPUB.
 * The client never supplies an operation name, an excerpt or a destination to a model. */
internal class VoiceBookmarks(private val boot: String) {
    private val place = ReaderBookmarkInput("a.xhtml", 0, Qualification.fixtureText)
    private val sample = place.excerpt + " Jory promised Mara he would keep the lantern lit until morning."

    private fun scope(db: Connection, reader: String, book: String): Pair<String, Long> {
        val privacy = Intelligence.privacy(db, reader, book)
        if (privacy.private) throw ReaderFailure("remote_provider_consent_required")
        val edition = loadEditionSummaries(db, reader, listOf(book))[book]?.editionId ?: staleStudy()
        val matches = db.prepareStatement("""
            SELECT 1 FROM reading_resource r WHERE r.edition_id=? AND r.href=? AND r.text=?
              AND NOT EXISTS (SELECT 1 FROM reading_resource o WHERE o.edition_id=r.edition_id AND o.href<>r.href)
              AND EXISTS (SELECT 1 FROM confirmed_reading_range c WHERE c.principal_id=?
                  AND c.edition_id=r.edition_id AND c.href=r.href AND c.start_utf16=0 AND c.end_utf16>=?)
        """).use {
            it.setString(1, edition)
            it.setString(2, place.href)
            it.setString(3, sample)
            it.setString(4, reader)
            it.setInt(5, place.excerpt.length)
            it.executeQuery().use { rows -> rows.next() }
        }
        if (!matches) staleStudy()
        return edition to privacy.revision
    }

    fun prepare(db: Connection, reader: String, session: ByteArray, book: String, now: Long): VoiceBookmarkGrant {
        val (edition, revision) = scope(db, reader, book)
        if (ReaderBookmarkStore.forBook(db, reader, book).isNotEmpty()) staleStudy()
        // One outstanding request per session. A later activation supersedes an interrupted one.
        db.prepareStatement("""DELETE FROM voice_bookmark_turn WHERE expires_at<=?
            OR (bookmark_id IS NULL AND (owner_session=? OR boot<>?))""").use {
            it.setLong(1, now)
            it.setBytes(2, session)
            it.setString(3, boot)
            it.executeUpdate()
        }
        val id = UUID.randomUUID().toString()
        db.prepareStatement("""INSERT INTO voice_bookmark_turn
            (id, owner_session, principal_id, book_id, edition_id, policy_revision, boot, expires_at)
            VALUES(?,?,?,?,?,?,?,?)""").use {
            it.setString(1, id)
            it.setBytes(2, session)
            it.setString(3, reader)
            it.setString(4, book)
            it.setString(5, edition)
            it.setLong(6, revision)
            it.setString(7, boot)
            it.setLong(8, now + 90)
            it.executeUpdate()
        }
        return VoiceBookmarkGrant(id)
    }

    fun cancel(db: Connection, reader: String, session: ByteArray, book: String, id: String) {
        db.prepareStatement("""DELETE FROM voice_bookmark_turn
            WHERE id=? AND principal_id=? AND owner_session=? AND book_id=? AND bookmark_id IS NULL""").use {
            it.setString(1, id)
            it.setString(2, reader)
            it.setBytes(3, session)
            it.setString(4, book)
            it.executeUpdate()
        }
    }

    /** Called under the same write transaction as the bookmark. A recovery read
     * cannot consume a pending grant. A restart can recover only a completed turn. */
    fun result(db: Connection, reader: String, session: ByteArray, book: String, id: String,
               now: Long, commit: Boolean): ReaderBookmark {
        val (edition, revision) = scope(db, reader, book)
        val completed = db.prepareStatement("""SELECT bookmark_id, boot FROM voice_bookmark_turn
            WHERE id=? AND owner_session=? AND principal_id=? AND book_id=? AND edition_id=?
              AND policy_revision=? AND expires_at>?""").use {
            it.setString(1, id)
            it.setBytes(2, session)
            it.setString(3, reader)
            it.setString(4, book)
            it.setString(5, edition)
            it.setLong(6, revision)
            it.setLong(7, now)
            it.executeQuery().use { rows ->
                if (!rows.next()) staleStudy()
                (rows.getString(1) == id).also { if (!it && rows.getString(2) != boot) staleStudy() }
            }
        }
        val existing = ReaderBookmarkStore.forBook(db, reader, book)
        if (completed) return existing.singleOrNull { it.id == id && it.href == place.href &&
            it.offset == place.offset && it.excerpt == place.excerpt } ?: staleStudy()
        if (!commit || existing.isNotEmpty()) staleStudy()
        val chapter = readingPosition(db, edition, place.href, place.offset).chapter
        val mark = ReaderBookmarkStore.insert(db, reader, book, edition, place, chapter, now, id)
        if (mark.id != id) staleStudy()
        db.prepareStatement("""UPDATE voice_bookmark_turn SET bookmark_id=id, expires_at=?
            WHERE id=? AND bookmark_id IS NULL""").use {
            it.setLong(1, now + 120)
            it.setString(2, id)
            if (it.executeUpdate() != 1) staleStudy()
        }
        return mark
    }
}
