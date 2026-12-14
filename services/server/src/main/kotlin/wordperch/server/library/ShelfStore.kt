package wordperch.server.library

import kotlinx.serialization.json.Json
import wordperch.reader.ReaderShelf
import wordperch.reader.ReaderShelves
import wordperch.reader.ShelfBooksChange
import wordperch.reader.ShelfInput
import wordperch.reader.ShelfOrder
import wordperch.reader.ShelfRules
import java.security.SecureRandom
import java.sql.Connection
import java.sql.ResultSet
import java.util.Base64

/**
 * Collections and smart shelves (#135). Every change names the reader, so only they can change theirs. Another reader of
 * the same library sees a collection only once it's shared, and only to read.
 */
internal object ShelfStore {
    private val random = SecureRandom()
    private val json = Json { ignoreUnknownKeys = true; encodeDefaults = false }
    private const val COLUMNS = "s.id, s.kind, s.name, s.description, s.rules, s.sort, s.shared, s.home, s.updated_at, s.principal_id, " +
        "(SELECT count(*) FROM reader_shelf_book b WHERE b.shelf_id = s.id)"

    /**
     * The reader's own shelves in their order, then the collections other readers of [connection] share. With [book],
     * each collection says whether it holds that book.
     */
    fun list(db: Connection, principal: String, connection: String, book: String? = null): ReaderShelves {
        val holding = book?.let { holders(db, principal, it) }.orEmpty()
        val mine = db.prepareStatement("SELECT $COLUMNS FROM reader_shelf s WHERE s.principal_id=? ORDER BY s.position, s.created_at").use {
            it.setString(1, principal)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.shelf(principal, null, holding, book != null)) } }
        }
        val shared = db.prepareStatement("""
            SELECT $COLUMNS, r.name FROM reader_shelf s JOIN library_reader r ON r.id = s.principal_id
            WHERE s.shared = 1 AND s.principal_id <> ? AND r.connection_id = ? AND r.active = 1
            ORDER BY r.name COLLATE NOCASE, s.name COLLATE NOCASE, s.id
        """).use {
            it.setString(1, principal); it.setString(2, connection)
            it.executeQuery().use { r -> buildList { while (r.next()) add(r.shelf(principal, r.getString(12), holding, false)) } }
        }
        return ReaderShelves(mine, shared)
    }

    /** One shelf the reader may open: their own, or a collection shared with their library. */
    fun get(db: Connection, principal: String, connection: String, id: String): ReaderShelf =
        db.prepareStatement("""
            SELECT $COLUMNS, r.name FROM reader_shelf s JOIN library_reader r ON r.id = s.principal_id
            WHERE s.id = ? AND (s.principal_id = ? OR (s.shared = 1 AND r.connection_id = ? AND r.active = 1))
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, connection)
            it.executeQuery().use { r -> if (r.next()) r.shelf(principal, r.getString(12).takeIf { _ -> r.getString(10) != principal }, emptySet(), false) else null }
        } ?: throw ReaderFailure("shelf_not_found")

    fun create(db: Connection, principal: String, input: ShelfInput, now: Long): ReaderShelf {
        if (!input.valid) throw ReaderFailure("invalid_shelf")
        val (count, last) = db.prepareStatement("SELECT count(*), coalesce(max(position), -1) FROM reader_shelf WHERE principal_id=?").use {
            it.setString(1, principal); it.executeQuery().use { r -> r.next(); r.getInt(1) to r.getInt(2) }
        }
        if (count >= ReaderShelves.MAX_SHELVES) throw ReaderFailure("shelf_limit")
        val id = "shelf-" + Base64.getUrlEncoder().withoutPadding().encodeToString(ByteArray(12).also(random::nextBytes))
        db.prepareStatement("""
            INSERT INTO reader_shelf(id, principal_id, kind, name, description, rules, sort, shared, home, position, created_at, updated_at)
            VALUES(?,?,?,?,?,?,?,?,?,?,?,?)
        """).use {
            it.setString(1, id); it.setString(2, principal); it.setString(3, input.kind); it.setString(4, input.name.trim())
            it.setString(5, input.description?.trim()?.takeIf { d -> d.isNotEmpty() }); it.setString(6, input.rules?.let { r -> json.encodeToString(ShelfRules.serializer(), r) })
            it.setString(7, sortOf(input)); it.setInt(8, if (input.shared) 1 else 0); it.setInt(9, if (input.home) 1 else 0)
            it.setInt(10, last + 1); it.setLong(11, now); it.setLong(12, now)
            it.executeUpdate()
        }
        return own(db, principal, id)
    }

    /** Changes a shelf of the reader's own; a collection stays a collection and a smart shelf a smart shelf. */
    fun update(db: Connection, principal: String, id: String, input: ShelfInput, now: Long): ReaderShelf {
        if (!input.valid) throw ReaderFailure("invalid_shelf")
        val current = own(db, principal, id)
        if (current.kind != input.kind) throw ReaderFailure("invalid_shelf")
        db.prepareStatement("UPDATE reader_shelf SET name=?, description=?, rules=?, sort=?, shared=?, home=?, updated_at=? WHERE id=? AND principal_id=?").use {
            it.setString(1, input.name.trim()); it.setString(2, input.description?.trim()?.takeIf { d -> d.isNotEmpty() })
            it.setString(3, input.rules?.let { r -> json.encodeToString(ShelfRules.serializer(), r) }); it.setString(4, sortOf(input))
            it.setInt(5, if (input.shared) 1 else 0); it.setInt(6, if (input.home) 1 else 0); it.setLong(7, now)
            it.setString(8, id); it.setString(9, principal)
            it.executeUpdate()
        }
        return own(db, principal, id)
    }

    fun remove(db: Connection, principal: String, id: String) {
        own(db, principal, id)
        for (sql in listOf("DELETE FROM reader_shelf_book WHERE shelf_id=? AND principal_id=?", "DELETE FROM reader_shelf WHERE id=? AND principal_id=?")) {
            db.prepareStatement(sql).use { it.setString(1, id); it.setString(2, principal); it.executeUpdate() }
        }
    }

    /** Puts the reader's shelves in [order], which names every one of them. */
    fun order(db: Connection, principal: String, order: ShelfOrder) {
        val ids = db.prepareStatement("SELECT id FROM reader_shelf WHERE principal_id=?").use {
            it.setString(1, principal); it.executeQuery().use { r -> buildSet { while (r.next()) add(r.getString(1)) } }
        }
        if (!order.valid || order.ids.toSet() != ids) throw ReaderFailure("invalid_shelf_order")
        db.prepareStatement("UPDATE reader_shelf SET position=? WHERE id=? AND principal_id=?").use { st ->
            order.ids.forEachIndexed { i, id -> st.setInt(1, i); st.setString(2, id); st.setString(3, principal); st.addBatch() }
            st.executeBatch()
        }
    }

    /** Adds books to the end of a collection of the reader's own and takes others out. */
    fun changeBooks(db: Connection, principal: String, id: String, change: ShelfBooksChange, now: Long): ReaderShelf {
        if (!change.valid) throw ReaderFailure("invalid_shelf")
        val shelf = own(db, principal, id)
        if (shelf.smart) throw ReaderFailure("invalid_shelf")
        if (change.remove.isNotEmpty()) db.prepareStatement("DELETE FROM reader_shelf_book WHERE shelf_id=? AND principal_id=? AND book_id=?").use { st ->
            for (book in change.remove) { st.setString(1, id); st.setString(2, principal); st.setString(3, book); st.addBatch() }
            st.executeBatch()
        }
        val held = books(db, id).toSet()
        val added = change.add.distinct().filter { it !in held && it !in change.remove }
        if (held.size - change.remove.count { it in held } + added.size > ReaderShelves.MAX_BOOKS) throw ReaderFailure("shelf_full")
        if (added.isNotEmpty()) {
            val last = db.prepareStatement("SELECT coalesce(max(position), -1) FROM reader_shelf_book WHERE shelf_id=?").use {
                it.setString(1, id); it.executeQuery().use { r -> r.next(); r.getInt(1) }
            }
            db.prepareStatement("INSERT INTO reader_shelf_book(principal_id, shelf_id, book_id, position, added_at) VALUES(?,?,?,?,?)").use { st ->
                added.forEachIndexed { i, book -> st.setString(1, principal); st.setString(2, id); st.setString(3, book); st.setInt(4, last + 1 + i); st.setLong(5, now); st.addBatch() }
                st.executeBatch()
            }
        }
        touch(db, principal, id, now)
        return own(db, principal, id)
    }

    /** Puts a collection's books in [order], which names every book it holds. */
    fun orderBooks(db: Connection, principal: String, id: String, order: ShelfOrder, now: Long) {
        val shelf = own(db, principal, id)
        if (shelf.smart || !order.valid || order.ids.toSet() != books(db, id).toSet()) throw ReaderFailure("invalid_shelf_order")
        db.prepareStatement("UPDATE reader_shelf_book SET position=? WHERE shelf_id=? AND book_id=?").use { st ->
            order.ids.forEachIndexed { i, book -> st.setInt(1, i); st.setString(2, id); st.setString(3, book); st.addBatch() }
            st.executeBatch()
        }
        touch(db, principal, id, now)
    }

    /** A collection's books, in its order. */
    fun books(db: Connection, id: String): List<String> =
        db.prepareStatement("SELECT book_id FROM reader_shelf_book WHERE shelf_id=? ORDER BY position, book_id").use {
            it.setString(1, id); it.executeQuery().use { r -> buildList { while (r.next()) add(r.getString(1)) } }
        }

    /** The reader's collections that hold [book]. */
    private fun holders(db: Connection, principal: String, book: String): Set<String> =
        db.prepareStatement("SELECT shelf_id FROM reader_shelf_book WHERE principal_id=? AND book_id=?").use {
            it.setString(1, principal); it.setString(2, book); it.executeQuery().use { r -> buildSet { while (r.next()) add(r.getString(1)) } }
        }

    private fun own(db: Connection, principal: String, id: String): ReaderShelf =
        db.prepareStatement("SELECT $COLUMNS FROM reader_shelf s WHERE s.id=? AND s.principal_id=?").use {
            it.setString(1, id); it.setString(2, principal)
            it.executeQuery().use { r -> if (r.next()) r.shelf(principal, null, emptySet(), false) else null }
        } ?: throw ReaderFailure("shelf_not_found")

    private fun touch(db: Connection, principal: String, id: String, now: Long) =
        db.prepareStatement("UPDATE reader_shelf SET updated_at=? WHERE id=? AND principal_id=?").use {
            it.setLong(1, now); it.setString(2, id); it.setString(3, principal); it.executeUpdate()
        }

    private fun sortOf(input: ShelfInput) = input.sort ?: if (input.kind == ReaderShelf.SMART) "added" else "manual"

    private fun ResultSet.shelf(viewer: String, owner: String?, holding: Set<String>, ask: Boolean): ReaderShelf {
        val id = getString(1)
        val kind = getString(2)
        val mine = getString(10) == viewer
        return ReaderShelf(
            id = id, kind = kind, name = getString(3), description = getString(4),
            rules = getString(5)?.let { runCatching { json.decodeFromString(ShelfRules.serializer(), it) }.getOrNull() ?: ShelfRules() },
            sort = getString(6), shared = getInt(7) == 1, home = mine && getInt(8) == 1,
            books = if (kind == ReaderShelf.COLLECTION) getInt(11) else null,
            mine = mine, owner = owner, holds = if (ask && kind == ReaderShelf.COLLECTION) id in holding else null, updatedAt = getLong(9),
        )
    }
}
