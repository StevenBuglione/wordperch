package wordperch.server.library

import kotlinx.serialization.Serializable
import java.sql.Connection

/*
 * The owner's list of libraries (#186): the library readers sign in to, always first, then the others in the owner's
 * order. Another library's connection is `member-<key>`, so its key, which every one of its IDs carries, outlives its
 * removal: adding the same place again finds that connection, and readers' notes, places, permissions and links to its
 * books still lead to them.
 */

/**
 * A library as the owner sees it. [state] is "connected", "disabled" or "unavailable". [books] is null before a first
 * sync. [accounts]: its kind has accounts of its own; [readerAccounts]: readers link theirs, and [linkedReaders] have.
 */
@Serializable internal data class AdminLibrary(
    val id: String, val name: String, val kind: String, val location: String, val first: Boolean, val state: String, val books: Int?,
    val accounts: Boolean = false, val readerAccounts: Boolean = false, val linkedReaders: Int = 0,
)

/** Every library in the owner's order, and the kinds that can be added. */
@Serializable internal data class AdminLibraries(val libraries: List<AdminLibrary>, val kinds: List<LibraryKind>)

/** A library to add: one of [AdminLibraries.kinds] by [provider], what to call it, where it is and, if its kind asks, a credential. */
@Serializable internal data class NewLibrary(
    val provider: String, val name: String, val location: String, val credential: String? = null,
    /** Readers link their own accounts there; only for a kind with [LibraryKind.accounts]. */
    val readerAccounts: Boolean = false,
)

/** Every other library, each once, in the new order. */
@Serializable internal data class LibraryOrder(val ids: List<String>)

/** Turns a library on or off, or whether its readers link their own accounts; at least one of them. */
@Serializable internal data class LibraryChange(val enabled: Boolean? = null, val readerAccounts: Boolean? = null)

/** A library beside the first, enabled or not. */
internal class MemberEntry(
    val connection: String, val key: String, val name: String, val provider: String, val location: String, val enabled: Boolean,
    val readerAccounts: Boolean = false, val linkedReaders: Int = 0,
)

internal fun memberEntries(db: Connection): List<MemberEntry> = db.prepareStatement("""
    SELECT m.connection_id, m.key, m.name, m.provider, c.base_url, m.enabled, m.reader_accounts,
        (SELECT count(*) FROM library_member_account a WHERE a.connection_id=m.connection_id)
    FROM library_member m JOIN library_connection c ON c.id=m.connection_id ORDER BY m.position
""").use {
    it.executeQuery().use { rows ->
        buildList {
            while (rows.next()) add(MemberEntry(rows.getString(1), rows.getString(2), rows.getString(3), rows.getString(4), rows.getString(5),
                rows.getInt(6) == 1, rows.getInt(7) == 1, rows.getInt(8)))
        }
    }
}

/** The library's book count, or null before any reader's sync of it finished. */
internal fun libraryBooks(db: Connection, connection: String): Int? = db.prepareStatement("""
    SELECT EXISTS(SELECT 1 FROM catalog_sync WHERE connection_id=?1 AND finished_at IS NOT NULL),
           (SELECT count(*) FROM catalog_book WHERE connection_id=?1)
""").use {
    it.setString(1, connection)
    it.executeQuery().use { rows -> rows.next(); if (rows.getInt(1) == 1) rows.getInt(2) else null }
}

/** A name the owner gave: trimmed, 1 to 80 characters, no control characters. */
internal fun libraryName(value: String): String = value.trim().also {
    if (it.isEmpty() || it.length > 80 || it.any(Char::isISOControl)) throw ReaderFailure("invalid_library")
}

/**
 * Where a new library goes: its key, and whether that is the key of a removed library at [location], whose
 * connection `member-<key>` it takes back. Otherwise the key is new, made from [name]: `shelf`, `shelf2` and so on.
 */
internal fun memberPlace(db: Connection, name: String, location: String): Pair<String, Boolean> {
    db.prepareStatement("""
        SELECT c.id FROM library_connection c WHERE c.generation IS NULL AND c.base_url=? AND c.id LIKE 'member-%'
          AND NOT EXISTS(SELECT 1 FROM library_member m WHERE m.connection_id=c.id)
    """).use {
        it.setString(1, location)
        it.executeQuery().use { rows -> if (rows.next()) return rows.getString(1).removePrefix("member-") to true }
    }
    val stem = name.lowercase().filter { it in 'a'..'z' || it in '0'..'9' }.take(12).ifEmpty { "library" }
    fun taken(key: String) = db.prepareStatement("SELECT 1 FROM library_connection WHERE id=? UNION SELECT 1 FROM library_member WHERE key=?").use {
        it.setString(1, "member-$key")
        it.setString(2, key)
        it.executeQuery().use { rows -> rows.next() }
    }
    val key = generateSequence(1) { it + 1 }.map { if (it == 1) stem else "$stem$it" }.first { !taken(it) }
    return key to false
}

internal fun insertMember(
    db: Connection, key: String, reused: Boolean, name: String, provider: String, location: String, sealedLink: ByteArray, now: Long,
    readerAccounts: Boolean = false,
) {
    val connection = "member-$key"
    if (!reused) db.prepareStatement("INSERT INTO library_connection(id, generation, base_url) VALUES(?, NULL, ?)").use {
        it.setString(1, connection)
        it.setString(2, location)
        it.executeUpdate()
    }
    db.prepareStatement("""
        INSERT INTO library_member(connection_id, key, name, provider, position, enabled, owner_link, added_at, reader_accounts)
        VALUES(?, ?, ?, ?, (SELECT coalesce(max(position), 0) + 1 FROM library_member), 1, ?, ?, ?)
    """).use {
        it.setString(1, connection)
        it.setString(2, key)
        it.setString(3, name)
        it.setString(4, provider)
        it.setBytes(5, sealedLink)
        it.setLong(6, now)
        it.setInt(7, if (readerAccounts) 1 else 0)
        it.executeUpdate()
    }
    audit(db, "library-added", now)
}

/** Puts the other libraries in [ids]' order; [ids] must name each of them once. */
internal fun orderMembers(db: Connection, ids: List<String>, now: Long) {
    val current = memberEntries(db).map { it.connection }
    if (ids.size != current.size || ids.toSet() != current.toSet()) throw ReaderFailure("library_order_changed")
    renumber(db, ids)
    audit(db, "library-order-changed", now)
}

private fun renumber(db: Connection, ids: List<String>) {
    db.createStatement().use { it.executeUpdate("UPDATE library_member SET position = position + 1000000") }
    db.prepareStatement("UPDATE library_member SET position=? WHERE connection_id=?").use { q ->
        ids.forEachIndexed { i, id ->
            q.setInt(1, i + 1)
            q.setString(2, id)
            q.executeUpdate()
        }
    }
}

internal fun enableMember(db: Connection, id: String, enabled: Boolean, now: Long) {
    val changed = db.prepareStatement("UPDATE library_member SET enabled=? WHERE connection_id=?").use {
        it.setInt(1, if (enabled) 1 else 0)
        it.setString(2, id)
        it.executeUpdate()
    }
    if (changed == 0) throw ReaderFailure("library_not_found")
    audit(db, if (enabled) "library-enabled" else "library-disabled", now)
}

/**
 * Whether readers link their own accounts on the library. Turning it off keeps the links readers made, so turning it
 * on again needs none of them to link again; meanwhile the owner's link and permissions serve the library to everyone.
 */
internal fun memberReaderAccounts(db: Connection, id: String, on: Boolean, now: Long) {
    val changed = db.prepareStatement("UPDATE library_member SET reader_accounts=? WHERE connection_id=?").use {
        it.setInt(1, if (on) 1 else 0)
        it.setString(2, id)
        it.executeUpdate()
    }
    if (changed == 0) throw ReaderFailure("library_not_found")
    audit(db, if (on) "library-reader-accounts-on" else "library-reader-accounts-off", now)
}

/** Takes the library off the list. Its connection, catalog and everything readers made with its books stay. */
internal fun removeMember(db: Connection, id: String, now: Long) {
    val removed = db.prepareStatement("DELETE FROM library_member WHERE connection_id=?").use {
        it.setString(1, id)
        it.executeUpdate()
    }
    if (removed == 0) throw ReaderFailure("library_not_found")
    // Close the gap, so the next library added goes last and positions stay 1 to n.
    renumber(db, memberEntries(db).map { it.connection })
    audit(db, "library-removed", now)
}

private fun audit(db: Connection, action: String, now: Long) =
    db.prepareStatement("INSERT INTO installation_audit(action, occurred_at) VALUES(?, ?)").use {
        it.setString(1, action)
        it.setLong(2, now)
        it.executeUpdate()
    }
