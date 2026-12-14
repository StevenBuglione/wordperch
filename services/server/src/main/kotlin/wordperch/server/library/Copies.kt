package wordperch.server.library

import java.sql.Connection
import java.time.Clock
import java.util.UUID

/*
 * Works and copies (#90, docs/v2.0/platform/library-identity.md). A book ID names a work: the row in `library_series`
 * that notes, places and editions hang off. Each library's item for it is a copy in `library_copy`, keyed by the
 * library's own series and book IDs as text. A book that first appears in a library becomes a new work whose only copy
 * has the same ID.
 */

/**
 * One library's item for a work: [series] and [chapter] as the provider names them, "0" for a series' only book, in the
 * library [connection].
 */
internal data class LibraryCopy(val id: String, val work: String, val series: String, val chapter: String, val connection: String = "")

internal object Copies {
    private const val COLUMNS = "id, work_id, upstream_series, upstream_chapter, connection_id"

    private fun Connection.one(sql: String, vararg args: String): LibraryCopy? = prepareStatement(sql).use {
        args.forEachIndexed { i, a -> it.setString(i + 1, a) }
        it.executeQuery().use { r -> if (r.next()) LibraryCopy(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getString(5)) else null }
    }

    /** The copy at this place in a library. */
    fun at(db: Connection, connection: String, series: String, chapter: String): LibraryCopy? =
        db.one("SELECT $COLUMNS FROM library_copy WHERE connection_id=? AND upstream_series=? AND upstream_chapter=?", connection, series, chapter)

    /** A work's copy in a library, preferring one the library still lists, then the longest-held. */
    fun of(db: Connection, connection: String, work: String): LibraryCopy? = db.one(
        "SELECT $COLUMNS FROM library_copy WHERE connection_id=? AND work_id=? ORDER BY missing_since IS NOT NULL, linked_at, id LIMIT 1",
        connection, work,
    )

    /** The first book of a series in a library: its only book, or the lowest-numbered when there are several. */
    fun firstOf(db: Connection, connection: String, series: String): LibraryCopy? = db.one(
        "SELECT $COLUMNS FROM library_copy WHERE connection_id=? AND upstream_series=? ORDER BY length(upstream_chapter), upstream_chapter LIMIT 1",
        connection, series,
    )

    /** Every copy in a library. */
    fun all(db: Connection, connection: String): List<LibraryCopy> =
        db.prepareStatement("SELECT $COLUMNS FROM library_copy WHERE connection_id=?").use {
            it.setString(1, connection)
            it.executeQuery().use { r -> buildList { while (r.next()) add(LibraryCopy(r.getString(1), r.getString(2), r.getString(3), r.getString(4), r.getString(5))) } }
        }

    /**
     * The copy at this place. When the library has none there, it is created: a copy of the work [identified] names,
     * linked as `identifier` (#187), or else a new work's only copy under one ID.
     */
    fun findOrCreate(db: Connection, connection: String, series: String, chapter: String, clock: Clock, identified: () -> String? = { null }): LibraryCopy {
        at(db, connection, series, chapter)?.let { return it }
        val id = UUID.randomUUID().toString()
        val joined = identified()
        if (joined == null) db.prepareStatement("INSERT INTO library_series(id) VALUES(?)").use { it.setString(1, id); it.executeUpdate() }
        db.prepareStatement("""
            INSERT OR IGNORE INTO library_copy(id, work_id, connection_id, upstream_series, upstream_chapter, link, linked_at)
            VALUES(?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, joined ?: id); it.setString(3, connection); it.setString(4, series); it.setString(5, chapter)
            it.setString(6, if (joined == null) "origin" else "identifier")
            it.setLong(7, clock.instant().epochSecond)
            it.executeUpdate()
        }
        // Another writer may have placed a copy here first; the new work is then unused.
        val copy = checkNotNull(at(db, connection, series, chapter))
        if (copy.id != id && joined == null) db.prepareStatement("DELETE FROM library_series WHERE id=?").use { it.setString(1, id); it.executeUpdate() }
        return copy
    }

    /** Moves a copy to another book of its series, when a series' only book turns out to be one of several. */
    /**
     * Moves [copy], its work's only copy, to work [joined] as `identifier`, when nothing at all refers to its own work:
     * no edition, mark, note, list or any other row names it. The unused work is then removed. False when it stays.
     */
    fun join(db: Connection, copy: LibraryCopy, joined: String, clock: Clock): Boolean {
        val own = setOf("library_copy", "library_series", "catalog_book")
        val tables = db.prepareStatement("SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'").use { st ->
            st.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }
        val names = setOf("book_id", "work_id", "series_id", "work_a", "work_b", "alias")
        for (table in tables) {
            val columns = db.prepareStatement("SELECT name FROM pragma_table_info(?)").use { st ->
                st.setString(1, table); st.executeQuery().use { r -> buildList { while (r.next()) r.getString(1).takeIf { it in names }?.let(::add) } }
            }
            for (column in columns) {
                if (table in own && column != "work_id" && column != "book_id") continue
                val where = if (table == "library_copy") "$column=? AND id<>?" else "$column=?"
                val used = db.prepareStatement("SELECT 1 FROM \"$table\" WHERE $where LIMIT 1").use {
                    it.setString(1, copy.work); if (table == "library_copy") it.setString(2, copy.id); it.executeQuery().use { r -> r.next() }
                }
                if (used && !(table == "catalog_book")) return false
            }
        }
        db.prepareStatement("UPDATE library_copy SET work_id=?, link='identifier', linked_at=? WHERE id=?").use {
            it.setString(1, joined); it.setLong(2, clock.instant().epochSecond); it.setString(3, copy.id); it.executeUpdate()
        }
        db.prepareStatement("DELETE FROM library_series WHERE id=?").use { it.setString(1, copy.work); it.executeUpdate() }
        return true
    }

    fun moveTo(db: Connection, copy: String, chapter: String) {
        db.prepareStatement("UPDATE library_copy SET upstream_chapter=? WHERE id=?").use { it.setString(1, chapter); it.setString(2, copy); it.executeUpdate() }
    }
}
