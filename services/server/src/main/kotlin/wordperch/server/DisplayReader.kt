package wordperch.server

import java.sql.Connection
import kotlinx.serialization.Serializable
import wordperch.reader.validOffsets

@Serializable internal data class DisplayReadingInput(val deviceId: String, val href: String, val offset: Int)
@Serializable internal data class DisplayReading(val title: String, val word: String)

internal data class DisplayAttachment(
    val edition: String, val href: String, val offset: Int, val title: String, val readerSession: ByteArray,
)

internal fun shareReading(
    db: Connection, reader: String, edition: String, title: String, session: ByteArray, position: DisplayReadingInput, now: Long,
) {
    val owned = db.prepareStatement("SELECT 1 FROM display_device WHERE id=? AND principal_id=? AND expires_at>?").use {
        it.setString(1, position.deviceId)
        it.setString(2, reader)
        it.setLong(3, now)
        it.executeQuery().use { results -> results.next() }
    }
    if (!owned) throw ReaderFailure("display_not_found")
    displayWord(db, edition, position.href, position.offset)
    db.prepareStatement("INSERT OR REPLACE INTO display_reader_session VALUES(?,?,?,?,?,?,?)").use {
        it.setString(1, position.deviceId)
        it.setString(2, edition)
        it.setString(3, position.href)
        it.setInt(4, position.offset)
        it.setString(5, title)
        it.setBytes(6, session)
        it.setLong(7, now + 15 * 60)
        it.executeUpdate()
    }
}

internal fun displayAttachment(db: Connection, token: String, now: Long): DisplayAttachment? {
    val device = displaySelf(db, token, now)
    return db.prepareStatement("""
        SELECT d.edition_id,d.href,d.utf16_offset,d.title,d.owner_session FROM display_reader_session d
        JOIN reader_session s ON s.verifier=d.owner_session
        JOIN display_device device ON device.id=d.device_id AND device.principal_id=s.reader_id
        WHERE d.device_id=? AND d.expires_at>? AND s.expiry>?
    """).use {
        it.setString(1, device.id)
        it.setLong(2, now)
        it.setLong(3, now)
        it.executeQuery().use { rows ->
            if (rows.next()) DisplayAttachment(rows.getString(1), rows.getString(2), rows.getInt(3),
                rows.getString(4), rows.getBytes(5)) else null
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
