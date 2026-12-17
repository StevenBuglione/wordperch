package wordperch.server.library

import java.nio.file.Files
import java.nio.file.LinkOption.NOFOLLOW_LINKS
import java.nio.file.Path
import java.sql.Connection
import wordperch.plugin.api.library.LibraryFailure

/**
 * Reading while the library is down (#93): which books each reader may still open, and the prepared originals the
 * server keeps for them under the owner's size cap. See docs/v2.0/platform/offline.md.
 */
internal object OfflineCopies {
    /** How long a book stays readable without the library confirming the reader may still read it. */
    const val GRACE_SECONDS = 30L * 24 * 3600

    /** The library didn't answer at all; anything else it says is an answer. */
    val DOWN = setOf(LibraryFailure.UNAVAILABLE, LibraryFailure.DNS_ERROR)

    /** Refusals the library gave for one reader and one book: that reader's offline access to it ends. */
    val REFUSALS = setOf("book_not_found", "download_denied")

    data class Candidate(val sha256: String, val bytes: Long, val lastReadAt: Long)

    fun confirm(db: Connection, principal: String, work: String, title: String, now: Long) {
        db.prepareStatement("""
            INSERT INTO offline_access(principal_id,work_id,title,confirmed_at) VALUES(?,?,?,?)
            ON CONFLICT(principal_id,work_id) DO UPDATE SET title=excluded.title, confirmed_at=excluded.confirmed_at
        """).use {
            it.setString(1, principal)
            it.setString(2, work)
            it.setString(3, title)
            it.setLong(4, now)
            it.executeUpdate()
        }
    }

    fun revoke(db: Connection, principal: String, work: String) {
        db.prepareStatement("DELETE FROM offline_access WHERE principal_id=? AND work_id=?").use {
            it.setString(1, principal)
            it.setString(2, work)
            it.executeUpdate()
        }
    }

    /** The book's title when [principal] may still read it offline. */
    fun title(db: Connection, principal: String, work: String, now: Long): String? =
        db.prepareStatement("SELECT title FROM offline_access WHERE principal_id=? AND work_id=? AND confirmed_at>=?").use {
            it.setString(1, principal)
            it.setString(2, work)
            it.setLong(3, now - GRACE_SECONDS)
            it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
        }

    /** Every book [principal] may still read offline, most recently confirmed first, as (work, title). */
    fun books(db: Connection, principal: String, now: Long): List<Pair<String, String>> =
        db.prepareStatement("SELECT work_id,title FROM offline_access WHERE principal_id=? AND confirmed_at>=? ORDER BY confirmed_at DESC").use {
            it.setString(1, principal)
            it.setLong(2, now - GRACE_SECONDS)
            it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1) to rows.getString(2)) } }
        }

    /**
     * The newest prepared copy of [work] whose original is still on disk, as (edition, digest, text version); one whose
     * pages this server reads before one the Rust server prepared (#266).
     */
    fun copy(db: Connection, work: String, originals: Path): Triple<String, String, String>? =
        db.prepareStatement("""
            SELECT e.id,e.source_sha256,e.text_version FROM reading_edition e
            LEFT JOIN offline_original o ON o.sha256=e.source_sha256
            WHERE e.series_id=? AND o.evicted_at IS NULL ORDER BY $FOREIGN_PAGES_SQL, e.rowid DESC
        """).use {
            it.setString(1, work)
            it.executeQuery().use { rows ->
                while (rows.next()) {
                    val sha = rows.getString(2)
                    if (sha.matches(DIGEST) && Files.isRegularFile(originals.resolve("$sha.epub"), NOFOLLOW_LINKS)) {
                        return Triple(rows.getString(1), sha, rows.getString(3))
                    }
                }
                null
            }
        }

    /** An original was just put in place, or read: it counts toward the cap and is the last to go. */
    fun kept(db: Connection, sha: String, bytes: Long, now: Long) {
        db.prepareStatement("""
            INSERT INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,?,?,NULL)
            ON CONFLICT(sha256) DO UPDATE SET bytes=excluded.bytes, last_read_at=excluded.last_read_at, evicted_at=NULL
        """).use {
            it.setString(1, sha)
            it.setLong(2, bytes)
            it.setLong(3, now)
            it.executeUpdate()
        }
    }

    /** A kept original was read again; written at most once a minute per original. */
    fun read(db: Connection, sha: String, now: Long) {
        db.prepareStatement("UPDATE offline_original SET last_read_at=? WHERE sha256=? AND evicted_at IS NULL AND last_read_at<?").use {
            it.setLong(1, now)
            it.setString(2, sha)
            it.setLong(3, now - 60)
            it.executeUpdate()
        }
    }

    /**
     * Gives every original on disk that has no row yet (prepared before #93) a row, as the least recently read. Rows
     * whose file went missing are marked evicted, so the cap and backups agree with the disk.
     */
    fun reconcile(db: Connection, originals: Path, now: Long) {
        val known = db.prepareStatement("SELECT sha256 FROM offline_original WHERE evicted_at IS NULL").use {
            it.executeQuery().use { rows -> buildSet { while (rows.next()) add(rows.getString(1)) } }
        }
        val digests = db.prepareStatement("SELECT DISTINCT source_sha256 FROM reading_edition").use {
            it.executeQuery().use { rows -> buildList { while (rows.next()) add(rows.getString(1)) } }
        }
        for (sha in digests) {
            if (!sha.matches(DIGEST)) continue
            val file = originals.resolve("$sha.epub")
            val present = Files.isRegularFile(file, NOFOLLOW_LINKS)
            if (present && sha !in known) db.prepareStatement("INSERT OR IGNORE INTO offline_original(sha256,bytes,last_read_at,evicted_at) VALUES(?,?,0,NULL)").use {
                it.setString(1, sha)
                it.setLong(2, Files.size(file))
                it.executeUpdate()
            }
            if (!present && sha in known) db.prepareStatement("UPDATE offline_original SET evicted_at=? WHERE sha256=?").use {
                it.setLong(1, now)
                it.setString(2, sha)
                it.executeUpdate()
            }
        }
    }

    /** Bytes of the originals kept on disk. */
    fun used(db: Connection): Long = db.prepareStatement("SELECT COALESCE(SUM(bytes),0) FROM offline_original WHERE evicted_at IS NULL").use {
        it.executeQuery().use { rows -> rows.next(); rows.getLong(1) }
    }

    /** Originals that may go, least recently read first; none in [protected]. */
    fun candidates(db: Connection, protected: Set<String>): List<Candidate> =
        db.prepareStatement("SELECT sha256,bytes,last_read_at FROM offline_original WHERE evicted_at IS NULL ORDER BY last_read_at, sha256").use {
            it.executeQuery().use { rows ->
                buildList { while (rows.next()) if (rows.getString(1) !in protected) add(Candidate(rows.getString(1), rows.getLong(2), rows.getLong(3))) }
            }
        }

    /** Marks [candidate] evicted unless it was read again since it was chosen; true when it was marked. */
    fun evict(db: Connection, candidate: Candidate, now: Long): Boolean =
        db.prepareStatement("UPDATE offline_original SET evicted_at=? WHERE sha256=? AND evicted_at IS NULL AND last_read_at=?").use {
            it.setLong(1, now)
            it.setString(2, candidate.sha256)
            it.setLong(3, candidate.lastReadAt)
            it.executeUpdate() == 1
        }

    private val DIGEST = Regex("[a-f0-9]{64}")
}
