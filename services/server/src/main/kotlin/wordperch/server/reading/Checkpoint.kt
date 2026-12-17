package wordperch.server.reading

import wordperch.server.assistant.*
import wordperch.server.library.*

import kotlinx.serialization.Serializable
import java.sql.Connection
import wordperch.reader.validOffsets

/** A reader's place in an edition. [savedBy] names the device that saved it, as that device called itself. */
@Serializable internal data class Checkpoint(val href: String, val offset: Int, val revision: Int, val savedBy: String? = null, val savedAt: Long? = null)
/** [device] is the saving device's own name ("Pixel 9", "Living room TV"), shown to the reader's other devices. */
@Serializable internal data class CheckpointRequest(val href: String, val offset: Int, val device: String? = null)

/** A device name fit to show: trimmed, one line, at most 60 characters; anything else is dropped. */
internal fun deviceLabel(name: String?): String? =
    name?.trim()?.takeIf { it.isNotEmpty() && it.length <= 60 && it.none { c -> c.isISOControl() } }

/**
 * The place a reader's device opens at: [ours] when [place], the place saved most recently here or in Kavita's reader,
 * is ours or there is none; otherwise that place, with this device's revision, so the next save still checks it.
 */
internal fun openedCheckpoint(ours: Checkpoint?, place: ReadPlace?): Checkpoint? = when {
    place == null -> ours
    ours != null && ours.href == place.href && ours.offset == place.offset -> ours
    else -> Checkpoint(place.href, place.offset, ours?.revision ?: 0)
}

internal sealed interface CheckpointWrite {
    data class Saved(val checkpoint: Checkpoint) : CheckpointWrite
    data class Stale(val current: Checkpoint?) : CheckpointWrite
    data object Conflict : CheckpointWrite
}

internal fun checkpoint(db: Connection, user: String, edition: String): Checkpoint? = db.prepareStatement("""
    SELECT href,utf16_offset,revision,saved_by,saved_at FROM reading_checkpoint WHERE principal_id=? AND edition_id=?
""").use {
    it.setString(1, user)
    it.setString(2, edition)
    it.executeQuery().use { rows ->
        if (rows.next()) Checkpoint(rows.getString(1), rows.getInt(2), rows.getInt(3), rows.getString(4), rows.getLong(5).takeIf { !rows.wasNull() }) else null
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
        INSERT INTO reading_checkpoint(principal_id,edition_id,href,utf16_offset,revision,saved_at,saved_by)
        VALUES(?,?,?,?,?,CAST(strftime('%s','now') AS INTEGER),?)
        ON CONFLICT(principal_id,edition_id) DO UPDATE SET href=excluded.href,
            utf16_offset=excluded.utf16_offset,revision=excluded.revision,saved_at=excluded.saved_at,saved_by=excluded.saved_by
    """).use {
        it.setString(1, user)
        it.setString(2, edition)
        it.setString(3, request.href)
        it.setInt(4, request.offset)
        it.setInt(5, revision)
        it.setString(6, deviceLabel(request.device))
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
    return CheckpointWrite.Saved(Checkpoint(request.href, request.offset, revision, deviceLabel(request.device)))
}
