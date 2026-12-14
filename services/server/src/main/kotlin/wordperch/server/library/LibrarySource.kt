package wordperch.server.library

import wordperch.server.install.*

import kotlinx.serialization.Serializable
import java.security.MessageDigest
import java.sql.Connection
import java.util.UUID

internal data class LibrarySource(val id: String, val generation: Int, val origin: String, val installId: String?)

internal fun activeSource(db: Connection): LibrarySource? = db.createStatement().use { query ->
    query.executeQuery("""
        SELECT c.id,c.generation,c.base_url,c.kavita_install_id
        FROM library_connection c JOIN library_active_source a ON a.connection_id=c.id WHERE a.singleton=1
    """).use { rows ->
        if (rows.next()) LibrarySource(rows.getString(1), rows.getInt(2), rows.getString(3), rows.getString(4)) else null
    }
}

internal fun sourceIsActive(db: Connection, source: String): Boolean = db.prepareStatement(
    "SELECT 1 FROM library_active_source WHERE singleton=1 AND connection_id=?",
).use {
    it.setString(1, source)
    it.executeQuery().use { rows -> rows.next() }
}

internal fun installSource(db: Connection, generation: Int, origin: String, installId: String?): LibrarySource {
    val source = LibrarySource(UUID.randomUUID().toString(), generation, origin, installId)
    db.prepareStatement("INSERT INTO library_connection(id,generation,base_url,kavita_install_id) VALUES(?,?,?,?)").use {
        it.setString(1, source.id)
        it.setInt(2, generation)
        it.setString(3, origin)
        it.setString(4, installId)
        it.executeUpdate()
    }
    db.prepareStatement("""
        INSERT INTO library_active_source VALUES(1,?) ON CONFLICT(singleton) DO UPDATE SET connection_id=excluded.connection_id
    """).use {
        it.setString(1, source.id)
        it.executeUpdate()
    }
    return source
}

/** A library beside the first, as the owner added it: its key, name, provider, where it is and its sealed owner link. */
internal class MemberRow(
    val connection: String, val key: String, val name: String, val provider: String, val origin: String, val sealedLink: ByteArray,
    val readerAccounts: Boolean = false,
) {
    val context: ByteArray get() = memberLinkContext(connection)
}

/** What the owner's link to a library is sealed with, so a link can't be moved to another library's row. */
internal fun memberLinkContext(connection: String): ByteArray = "wordperch.library-member/v1/$connection".encodeToByteArray()

/** The enabled libraries beside the first, in the owner's order. */
internal fun memberRows(db: Connection): List<MemberRow> = db.prepareStatement("""
    SELECT m.connection_id, m.key, m.name, m.provider, c.base_url, m.owner_link, m.reader_accounts
    FROM library_member m JOIN library_connection c ON c.id=m.connection_id WHERE m.enabled=1 ORDER BY m.position
""").use {
    it.executeQuery().use { rows ->
        buildList {
            while (rows.next()) add(MemberRow(rows.getString(1), rows.getString(2), rows.getString(3), rows.getString(4), rows.getString(5),
                rows.getBytes(6), rows.getInt(7) == 1))
        }
    }
}

@Serializable internal data class SourceArchiveCounts(val readers: Int, val titles: Int, val checkpoints: Int)

internal fun archiveCounts(db: Connection, source: String): SourceArchiveCounts = db.prepareStatement("""
    SELECT (SELECT count(*) FROM library_reader WHERE connection_id=?1),
           (SELECT count(DISTINCT work_id) FROM library_copy WHERE connection_id=?1),
           (SELECT count(*) FROM reading_checkpoint c JOIN reading_edition e ON e.id=c.edition_id
               WHERE e.series_id IN (SELECT work_id FROM library_copy WHERE connection_id=?1))
""").use {
    it.setString(1, source)
    it.executeQuery().use { rows ->
        check(rows.next())
        SourceArchiveCounts(rows.getInt(1), rows.getInt(2), rows.getInt(3))
    }
}

internal fun retireSourceCredentials(db: Connection, source: String) {
    db.prepareStatement("DELETE FROM reader_session WHERE reader_id IN (SELECT id FROM library_reader WHERE connection_id=?)").use {
        it.setString(1, source)
        it.executeUpdate()
    }
    db.prepareStatement("DELETE FROM reader_invitation WHERE connection_id=?").use {
        it.setString(1, source)
        it.executeUpdate()
    }
    for (table in listOf("display_device", "display_pairing")) {
        db.prepareStatement("DELETE FROM $table WHERE principal_id IN (SELECT id FROM library_reader WHERE connection_id=?)").use {
            it.setString(1, source)
            it.executeUpdate()
        }
    }
    db.prepareStatement("UPDATE library_reader SET active=0 WHERE connection_id=?").use {
        it.setString(1, source)
        it.executeUpdate()
    }
}

internal data class ReplacementReview(
    val id: String, val previousSource: String, val origin: String, val installId: String,
    val expires: Long, val activated: String?,
)

internal fun recordReplacement(
    db: Connection, ownerToken: String, current: LibrarySource, origin: String, installId: String, expires: Long,
): ReplacementReview {
    val review = ReplacementReview(UUID.randomUUID().toString(), current.id, origin, installId, expires, null)
    db.prepareStatement("""
        INSERT INTO library_replacement_review VALUES(1,?,?,?,?,?,?,NULL)
        ON CONFLICT(singleton) DO UPDATE SET id=excluded.id,owner_session=excluded.owner_session,
            previous_source=excluded.previous_source,origin=excluded.origin,kavita_install_id=excluded.kavita_install_id,
            expires_at=excluded.expires_at,activated_source=NULL
    """).use {
        it.setString(1, review.id)
        it.setBytes(2, verifier(ownerToken))
        it.setString(3, review.previousSource)
        it.setString(4, review.origin)
        it.setString(5, review.installId)
        it.setLong(6, review.expires)
        it.executeUpdate()
    }
    return review
}

internal fun replacementReview(db: Connection, ownerToken: String, id: String, now: Long): ReplacementReview =
    db.prepareStatement("""
        SELECT owner_session,previous_source,origin,kavita_install_id,expires_at,activated_source
        FROM library_replacement_review WHERE singleton=1 AND id=?
    """).use {
        it.setString(1, id)
        it.executeQuery().use { rows ->
            if (!rows.next() || !MessageDigest.isEqual(rows.getBytes(1), verifier(ownerToken)) || rows.getLong(5) <= now)
                throw ReaderFailure("source_review_expired")
            ReplacementReview(id, rows.getString(2), rows.getString(3), rows.getString(4), rows.getLong(5), rows.getString(6))
        }
    }

internal fun finishReplacement(
    db: Connection, current: LibrarySource, review: ReplacementReview, now: Long,
): LibrarySource {
    if (review.previousSource != current.id) throw ReaderFailure("source_changed")
    val next = installSource(db, current.generation + 1, review.origin, review.installId)
    retireSourceCredentials(db, current.id)
    db.prepareStatement("UPDATE library_replacement_review SET activated_source=? WHERE singleton=1").use {
        it.setString(1, next.id)
        it.executeUpdate()
    }
    db.prepareStatement("INSERT INTO installation_audit(action,occurred_at) VALUES('library-source-replaced',?)").use {
        it.setLong(1, now)
        it.executeUpdate()
    }
    return next
}
