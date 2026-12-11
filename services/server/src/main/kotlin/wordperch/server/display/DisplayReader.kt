package wordperch.server.display

import wordperch.server.library.*

import java.sql.Connection
import java.util.UUID
import kotlinx.serialization.Serializable
import wordperch.reader.validOffsets

@Serializable internal data class DisplayReadingInput(val deviceId: String, val href: String, val offset: Int)
@Serializable internal data class DisplayReading(val title: String, val word: String, val revision: Int)
@Serializable internal data class DisplayRevision(val epoch: String, val revision: Int)
@Serializable internal data class DisplayCommand(val deviceId: String, val epoch: String, val revision: Int, val operationId: String,
    val href: String, val offset: Int)

internal data class DisplayAttachment(
    val edition: String, val href: String, val offset: Int, val title: String, val readerSession: ByteArray, val revision: Int,
)

internal fun shareReading(
    db: Connection, reader: String, edition: String, title: String, session: ByteArray, position: DisplayReadingInput, now: Long,
): DisplayRevision {
    val owned = db.prepareStatement("SELECT 1 FROM display_device WHERE id=? AND principal_id=? AND expires_at>?").use {
        it.setString(1, position.deviceId)
        it.setString(2, reader)
        it.setLong(3, now)
        it.executeQuery().use { results -> results.next() }
    }
    if (!owned) throw ReaderFailure("display_not_found")
    if (db.prepareStatement("SELECT 1 FROM shared_reading WHERE display_id=?").use {
        it.setString(1, position.deviceId)
        it.executeQuery().use { rows -> rows.next() }
    }) throw ReaderFailure("shared_writer_busy")
    displayWord(db, edition, position.href, position.offset)
    val epoch = UUID.randomUUID().toString()
    db.prepareStatement("""
        INSERT OR REPLACE INTO display_reader_session
        (device_id,edition_id,href,utf16_offset,title,owner_session,expires_at,epoch,lease_until) VALUES(?,?,?,?,?,?,?,?,?)
    """).use {
        it.setString(1, position.deviceId)
        it.setString(2, edition)
        it.setString(3, position.href)
        it.setInt(4, position.offset)
        it.setString(5, title)
        it.setBytes(6, session)
        it.setLong(7, now + 15 * 60)
        it.setString(8, epoch)
        it.setLong(9, now + 30)
        it.executeUpdate()
    }
    return DisplayRevision(epoch, 1)
}

internal fun applyDisplayCommand(
    db: Connection, reader: String, edition: String, session: ByteArray, command: DisplayCommand, now: Long,
): DisplayRevision {
    val revision = db.prepareStatement("""
        SELECT s.revision FROM display_reader_session s JOIN display_device d ON d.id=s.device_id
        WHERE s.device_id=? AND d.principal_id=? AND d.expires_at>? AND s.edition_id=?
            AND s.owner_session=? AND s.epoch=? AND s.lease_until>?
    """).use {
        it.setString(1, command.deviceId)
        it.setString(2, reader)
        it.setLong(3, now)
        it.setString(4, edition)
        it.setBytes(5, session)
        it.setString(6, command.epoch)
        it.setLong(7, now)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("display_command_expired")
            rows.getInt(1)
        }
    }
    db.prepareStatement("""
        SELECT epoch,expected_revision,href,utf16_offset FROM display_command_receipt WHERE device_id=? AND operation_id=?
    """).use {
        it.setString(1, command.deviceId)
        it.setString(2, command.operationId)
        it.executeQuery().use { rows ->
            if (rows.next()) {
                if (rows.getString(1) != command.epoch || rows.getInt(2) != command.revision ||
                    rows.getString(3) != command.href || rows.getInt(4) != command.offset) throw ReaderFailure("display_command_conflict")
                return DisplayRevision(command.epoch, command.revision + 1)
            }
        }
    }
    if (revision != command.revision || revision >= 1_000) throw ReaderFailure("display_command_conflict")
    displayWord(db, edition, command.href, command.offset)
    db.prepareStatement("""
        UPDATE display_reader_session SET href=?,utf16_offset=?,revision=?,expires_at=?,lease_until=? WHERE device_id=?
    """).use {
        it.setString(1, command.href)
        it.setInt(2, command.offset)
        it.setInt(3, revision + 1)
        it.setLong(4, now + 15 * 60)
        it.setLong(5, now + 30)
        it.setString(6, command.deviceId)
        it.executeUpdate()
    }
    db.prepareStatement("INSERT INTO display_command_receipt VALUES(?,?,?,?,?,?)").use {
        it.setString(1, command.deviceId)
        it.setString(2, command.operationId)
        it.setString(3, command.epoch)
        it.setInt(4, command.revision)
        it.setString(5, command.href)
        it.setInt(6, command.offset)
        it.executeUpdate()
    }
    return DisplayRevision(command.epoch, revision + 1)
}

internal fun displayAttachment(db: Connection, token: String, now: Long): DisplayAttachment? {
    val device = displaySelf(db, token, now)
    return db.prepareStatement("""
        SELECT d.edition_id,d.href,d.utf16_offset,d.title,d.owner_session,d.revision FROM display_reader_session d
        JOIN reader_session s ON s.verifier=d.owner_session
        JOIN display_device device ON device.id=d.device_id AND device.principal_id=s.reader_id
        WHERE d.device_id=? AND d.expires_at>? AND s.expiry>?
    """).use {
        it.setString(1, device.id)
        it.setLong(2, now)
        it.setLong(3, now)
        it.executeQuery().use { rows ->
            if (rows.next()) DisplayAttachment(rows.getString(1), rows.getString(2), rows.getInt(3),
                rows.getString(4), rows.getBytes(5), rows.getInt(6)) else null
        }
    }
}

internal fun displayWord(db: Connection, edition: String, href: String, offset: Int): String =
    db.prepareStatement("SELECT text FROM reading_resource WHERE edition_id=? AND href=?").use {
        it.setString(1, edition)
        it.setString(2, href)
        it.executeQuery().use { rows ->
            if (!rows.next()) throw ReaderFailure("invalid_anchor")
            val text = rows.getString(1)
            if (!validOffsets(text, offset, offset) || offset >= text.length) throw ReaderFailure("invalid_anchor")
            val end = minOf(text.length, offset + 512)
            val limit = if (validOffsets(text, offset, end)) end else end - 1
            text.substring(offset, limit).trimStart().takeWhile { !it.isWhitespace() }
        }
    }
