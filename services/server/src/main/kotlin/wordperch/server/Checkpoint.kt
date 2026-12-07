package wordperch.server

import kotlinx.serialization.Serializable
import java.sql.Connection
import wordperch.reader.validOffsets

@Serializable internal data class Checkpoint(val href: String, val offset: Int, val revision: Int)
@Serializable internal data class CheckpointRequest(val href: String, val offset: Int)

internal sealed interface CheckpointWrite {
    data class Saved(val checkpoint: Checkpoint) : CheckpointWrite
    data class Stale(val current: Checkpoint?) : CheckpointWrite
    data object Conflict : CheckpointWrite
}

internal fun checkpoint(db: Connection, user: String, edition: String): Checkpoint? = db.prepareStatement("""
    SELECT href,utf16_offset,revision FROM reading_checkpoint WHERE principal_id=? AND edition_id=?
""").use {
    it.setString(1, user)
    it.setString(2, edition)
    it.executeQuery().use { rows ->
        if (rows.next()) Checkpoint(rows.getString(1), rows.getInt(2), rows.getInt(3)) else null
    }
}

internal fun saveCheckpoint(
    db: Connection, user: String, edition: String, operation: String, expected: Int, request: CheckpointRequest,
): CheckpointWrite {
    db.prepareStatement("""
        SELECT edition_id,href,utf16_offset,expected_revision,revision FROM reading_checkpoint_receipt
        WHERE principal_id=? AND operation_id=?
    """).use {
        it.setString(1, user)
        it.setString(2, operation)
        it.executeQuery().use { rows ->
            if (rows.next()) {
                return if (rows.getString(1) == edition && rows.getString(2) == request.href &&
                    rows.getInt(3) == request.offset && rows.getInt(4) == expected) {
                    CheckpointWrite.Saved(Checkpoint(request.href, request.offset, rows.getInt(5)))
                } else CheckpointWrite.Conflict
            }
        }
    }
    val current = checkpoint(db, user, edition)
    if ((current?.revision ?: 0) != expected) return CheckpointWrite.Stale(current)
    val text = db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
        it.setString(1, edition)
        it.setString(2, request.href)
        it.executeQuery().use { rows -> if (rows.next()) rows.getString(1) else null }
    } ?: throw ReaderFailure("invalid_anchor")
    if (!validOffsets(text, request.offset, request.offset)) throw ReaderFailure("invalid_anchor")
    if (expected == Int.MAX_VALUE) return CheckpointWrite.Conflict
    val revision = expected + 1
    db.prepareStatement("""
        INSERT INTO reading_checkpoint VALUES(?,?,?,?,?)
        ON CONFLICT(principal_id,edition_id) DO UPDATE SET href=excluded.href,
            utf16_offset=excluded.utf16_offset,revision=excluded.revision
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, request.href)
        it.setInt(4, request.offset)
        it.setInt(5, revision)
        it.executeUpdate()
    }
    db.prepareStatement("INSERT INTO reading_checkpoint_receipt VALUES(?,?,?,?,?,?,?)").use {
        it.setString(1, user)
        it.setString(2, operation)
        it.setString(3, edition)
        it.setString(4, request.href)
        it.setInt(5, request.offset)
        it.setInt(6, expected)
        it.setInt(7, revision)
        it.executeUpdate()
    }
    return CheckpointWrite.Saved(Checkpoint(request.href, request.offset, revision))
}
